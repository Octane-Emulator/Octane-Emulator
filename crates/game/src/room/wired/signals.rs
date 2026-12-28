//! Signals: one stack having others go off through antennas, wherever they lie.
//!
//! A signal takes people and furniture along, which the boxes that receive it can be about. It arrives when
//! what sent it is done, and all that comes of it comes before the next one arrives. One that time has had
//! somebody send arrives at once.
//!
//! Two stacks can signal each other for ever. Each may receive so many in half a second, and so many that
//! come of the same thing.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::event::{Event, Who};
use super::stack::{self, Scene};
use super::variables::scopes::ScopeId;
use crate::floor::Position;
use crate::furniture::wired::{FurniSource, Listening, Picks, Signal};
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// How many people a signal takes along, and how many pieces of furniture.
const MOST_CARRIED: usize = 100;

/// How many signals an effect sends at once.
const MOST_AT_ONCE: usize = 250;

/// How many antennas selectors can find for an effect that has none picked.
const MOST_FOUND: usize = 20;

/// How many signals a trigger receives in a cycle, and how many that come of the same thing.
const MOST_RECEIVED: u32 = 100;

/// What there is to a signal besides who sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Carried {
    pub(super) furni: Vec<ItemId>,
    pub(super) people: Vec<Who>,
    /// Who set off what sent it, if anybody. Whoever a signal is about may be somebody else.
    origin: Option<Who>,
    /// How many stacks have called one another before it.
    pub(super) depth: u32,
    /// The signals that it belongs with, for they come of the same thing. One that somebody sends by
    /// touching an antenna belongs with no others.
    chain: Option<u64>,
    /// The variables of the stack that sent it.
    pub(super) scope: Option<ScopeId>,
    /// How much furniture and how many people it was sent for, whatever became of them.
    pub(super) sent: (usize, usize),
}

impl Carried {
    /// Nothing goes along with it any more.
    pub(super) fn lose_all(&mut self) {
        self.furni.clear();
        self.people.clear();
    }
}

/// Counts the signals that triggers receive.
#[derive(Debug, Default)]
pub(super) struct Reception {
    cycle: u64,
    in_cycle: BTreeMap<ItemId, u32>,
    in_chain: BTreeMap<(u64, ItemId), u32>,
    last_chain: u64,
}

impl Reception {
    /// Signals belong together from now on that do not belong with any others.
    const fn next_chain(&mut self) -> u64 {
        self.last_chain += 1;
        self.last_chain
    }

    /// Everything has come of a thing that was to, so no signal belongs with those there were.
    pub(super) fn forget_chains(&mut self) {
        self.in_chain.clear();
    }

    /// Whether a trigger may receive one more.
    fn admits(&mut self, trigger: ItemId, chain: Option<u64>, cycle: u64) -> bool {
        if self.cycle != cycle {
            self.cycle = cycle;
            self.in_cycle.clear();
        }
        let in_cycle = self.in_cycle.entry(trigger).or_default();
        if *in_cycle >= MOST_RECEIVED {
            return false;
        }
        if let Some(chain) = chain {
            let in_chain = self.in_chain.entry((chain, trigger)).or_default();
            if *in_chain >= MOST_RECEIVED {
                return false;
            }
            *in_chain += 1;
        }
        *in_cycle += 1;
        true
    }
}

impl<C: Client> Room<C> {
    /// Sends a signal through the antennas of an effect.
    pub(super) fn send_signal(&mut self, scene: &Scene, effect: ItemId, signal: &Signal) {
        let antennas = self.antennas_of(signal, scene);
        if antennas.is_empty() {
            return;
        }
        let carried = scene.event.signal.as_deref();
        let origin = carried.and_then(|carried| carried.origin);
        let origin = origin.or(scene.event.who);
        let mut people = self.people_for(signal.users, scene);
        people.truncate(MOST_CARRIED);
        let mut furni = self.furniture_for(&signal.furni, scene);
        furni.truncate(MOST_CARRIED);
        if (signal.for_each_person && people.is_empty())
            || (signal.for_each_piece && furni.is_empty())
        {
            return;
        }

        let sent = (
            furni.len(),
            match people.len() {
                0 => usize::from(origin.is_some()),
                many => many,
            },
        );

        // What each signal is about, and the people and the furniture that go along with it.
        let about: Vec<(Option<Who>, Vec<Who>)> = if signal.for_each_person {
            self.chance.shuffle(&mut people);
            people.iter().map(|&who| (Some(who), vec![who])).collect()
        } else if people.is_empty() {
            vec![(origin, origin.into_iter().collect())]
        } else {
            vec![(origin, people)]
        };
        let along: Vec<Vec<ItemId>> = if signal.for_each_piece {
            furni.iter().map(|&piece| vec![piece]).collect()
        } else {
            vec![furni]
        };

        // What has waited starts anew: a signal that is sent again and again with a delay goes on for ever.
        let chain = carried.and_then(|carried| carried.chain);
        let chain = chain.filter(|_| !self.is_delayed(effect));
        let chain = chain.unwrap_or_else(|| self.wired.reception.next_chain());
        for &antenna in &antennas {
            self.flip(antenna);
        }
        let glossary = self.glossary(scene);
        let mut left = MOST_AT_ONCE;
        for (who, people) in &about {
            for furni in &along {
                let carried = Arc::new(Carried {
                    furni: furni.clone(),
                    people: people.clone(),
                    origin,
                    depth: scene.depth,
                    chain: Some(chain),
                    scope: scene.scope,
                    sent,
                });
                for &antenna in antennas.iter().take(left) {
                    let event = Event {
                        glossary: Arc::clone(&glossary),
                        ..Event::signal(antenna, *who, Arc::clone(&carried))
                    };
                    self.happen(event.by_wired());
                }
                left = left.saturating_sub(antennas.len());
            }
        }
    }

    /// The antennas an effect sends through. If none were picked for it, selectors can find some.
    fn antennas_of(&self, signal: &Signal, scene: &Scene) -> Vec<ItemId> {
        let is_antenna = |id: &ItemId| self.is_antenna(*id);
        if signal.antennas.source != FurniSource::Picked {
            return scene.event.item.into_iter().filter(is_antenna).collect();
        }
        let picked = signal.antennas.items.iter().copied();
        let picked: Vec<ItemId> = picked.filter(is_antenna).collect();
        if !picked.is_empty() {
            return picked;
        }
        let found = scene.selection.ask_for_furni();
        let found = found.iter().copied().filter(is_antenna);
        found.take(MOST_FOUND).collect()
    }

    fn is_antenna(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.definition.kind.nature == Nature::Antenna)
    }

    fn is_delayed(&self, effect: ItemId) -> bool {
        let effect = self
            .wired
            .setup(effect)
            .and_then(|setup| stack::effect(setup));
        effect.is_some_and(|effect| effect.delay.is_some())
    }

    /// Shows that an antenna or a Link sends something.
    pub(super) fn flip(&mut self, id: ItemId) {
        if let Some(squares) = self.turn_over(id) {
            self.wired.news.state(id);
            self.tell_at_once(true);
            self.tell_heights(&squares);
        }
    }

    /// Puts something in the other of its first two states without telling anybody, and says which squares it is
    /// on. It is nothing if it has no other.
    pub(super) fn turn_over(&mut self, id: ItemId) -> Option<Vec<Position>> {
        let item = self.ground.arrangement.floor_item(id)?;
        if item.item.definition.states <= 1 {
            return None;
        }
        let state = if item.item.state == "1" { "0" } else { "1" };
        let squares = item.footprint().collect();
        self.ground.arrangement.set_state(id, state.to_owned());
        Some(squares)
    }

    /// Somebody with rights touches an antenna, which sends a signal about them.
    pub(in crate::room) fn touch_antenna(&mut self, visit: VisitId, antenna: ItemId) {
        let who = Some(Who::Visitor(visit));
        let carried = Carried {
            furni: Vec::new(),
            people: Vec::new(),
            origin: who,
            depth: 0,
            chain: None,
            scope: None,
            sent: (0, 0),
        };
        self.happen(Event::signal(antenna, who, Arc::new(carried)));
    }

    /// Whether a trigger receives a signal.
    pub(super) fn is_received(&mut self, id: ItemId, by: &Listening, event: &Event) -> bool {
        let (Some(signal), Some(antenna)) = (&event.signal, event.item) else {
            return false;
        };
        let antennas = self.antennas_heard(id, &by.antennas, event);
        let hears = if antennas.is_empty() {
            by.channel == antenna.get()
        } else {
            antennas.contains(&antenna)
        };
        let cycle = self.wired.clock.cycle();
        hears && self.wired.reception.admits(id, signal.chain, cycle)
    }

    fn antennas_heard(&mut self, id: ItemId, antennas: &Picks, event: &Event) -> Vec<ItemId> {
        let mut heard = match antennas.source {
            FurniSource::Picked => antennas.items.clone(),
            FurniSource::Selector => self.found_beside(id, event),
            FurniSource::Trigger | FurniSource::SecondPicks | FurniSource::Signal => {
                event.item.into_iter().collect()
            }
        };
        heard.retain(|&id| self.is_antenna(id));
        heard
    }
}
