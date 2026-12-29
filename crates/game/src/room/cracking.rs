//! Eggs, chests and other things that people strike until they break, and what comes out of them.

use super::Room;
use super::clock::{Countdown, seconds};
use super::feat::Step;
use super::intent::Act;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::{Conduct, Crackable, FloorItem, Item, ItemId};

/// How long something is broken before what is in it comes out: a second and a half.
const BREAKS_FOR: u32 = 3;

/// How long a monster takes to get over a blow.
const HEALS_AFTER: u32 = seconds(31);

/// Something that has been struck since the room was opened.
#[derive(Debug)]
pub(super) struct Cracked {
    pub(super) item: ItemId,
    /// How often, which for a monster becomes less again.
    blows: i32,
    /// When a monster gets over the next blow. The first one it gets over at once.
    heals: Countdown,
    breaking: Option<Breaking>,
}

/// It has had as many blows as it takes.
#[derive(Debug)]
struct Breaking {
    /// Who gave it the last.
    by: i32,
    /// Where it was then, which is where something comes out of it.
    at: Position,
    due: Countdown,
    /// Whether the hotel has been asked for what is in it.
    is_asked: bool,
    /// What is to be written on what is in it, if that is a trophy.
    text: Option<String>,
}

/// Something is broken, and whoever it is for is to have what was in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Broken {
    /// What it was.
    pub item: Box<Item>,
    /// Who broke it.
    pub by: i32,
    /// Who gets what was in it.
    pub finder: i32,
    /// Whether it is whole again afterwards, and does not go.
    pub is_mended: bool,
    /// What was in it, by its number in the catalogue. There may be nothing.
    pub prize: Option<i32>,
    /// Whether that is to appear in the room, by [`Command::BreakUp`](super::Command::BreakUp), and does not go to
    /// whoever gets it.
    pub is_for_the_room: bool,
    /// What is to be written on it, if it is a trophy.
    pub text: Option<String>,
}

impl<C> Room<C> {
    /// Whether something is broken. Nobody picks it up then.
    pub(super) fn is_broken(&self, id: ItemId) -> bool {
        self.cracked
            .iter()
            .any(|cracked| cracked.item == id && cracked.breaking.is_some())
    }

    /// Whether what is in something is on its way already. It stays where it is until that is there.
    pub(super) fn is_being_emptied(&self, id: ItemId) -> bool {
        let is_asked = |breaking: &Breaking| breaking.is_asked;
        let mut cracked = self.cracked.iter();
        cracked.any(|cracked| cracked.item == id && cracked.breaking.as_ref().is_some_and(is_asked))
    }

    /// What people have broken is not lost when the room is taken away before it is empty.
    pub(super) fn empty_the_broken(&mut self) {
        let mut broken = Vec::new();
        for cracked in &mut self.cracked {
            if let Some(breaking) = cracked.breaking.as_mut().filter(|b| !b.is_asked) {
                breaking.is_asked = true;
                broken.push((cracked.item, breaking.by));
            }
        }
        for (id, by) in broken {
            self.empty_crackable(id, by);
        }
    }

    /// Asks the hotel for what is in something.
    fn empty_crackable(&mut self, id: ItemId, by: i32) {
        let broken = self.cracked.iter_mut().find(|c| c.item == id);
        let text = broken.and_then(|c| c.breaking.as_mut()?.text.take());
        let Some(item) = self.ground.arrangement.floor_item(id).map(|i| &i.item) else {
            return;
        };
        let Conduct::Crack(kind) = item.definition.kind.conduct else {
            return;
        };
        let prizes = item.definition.service.cracks.as_ref();
        let prizes = prizes.map_or(&[][..], |cracks| &cracks.prizes);
        let weight = |weight: i32| usize::try_from(weight).unwrap_or(0);
        let all = prizes.iter().map(|&(_, of)| weight(of)).sum();
        let mut left = self.chance.below(all);
        let prize = prizes.iter().find(|&&(_, of)| {
            let is_it = left < weight(of);
            left = left.saturating_sub(weight(of));
            is_it
        });
        let is_public = self.settings.is_public;
        self.ledger.enter(Entry::Broken(Broken {
            item: Box::new(item.clone()),
            by,
            finder: if kind.is_for_anybody(is_public) {
                by
            } else {
                item.owner.id
            },
            is_mended: kind.is_mended(is_public),
            prize: prize.map(|&(prize, _)| prize),
            is_for_the_room: kind.opens_in_the_room(is_public),
            text,
        }));
    }
}

impl<C: Client> Room<C> {
    /// Somebody strikes something. If they are not beside it, they walk there first.
    pub(super) fn crack(&mut self, visit: VisitId, id: ItemId) {
        let Some(struck) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        let (Conduct::Crack(kind), false) =
            (struck.item.definition.kind.conduct, self.is_broken(id))
        else {
            return;
        };
        if kind != Crackable::Membership && !self.is_near(visit, id) {
            self.approach(visit, struck.position, Act::Crack(id));
            return;
        }
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let (user, wears) = (visitor.profile.id, visitor.bearing.effect());
        let service = &struck.item.definition.service;
        let unwelcome = service.effect_on(visitor.profile.gender);
        // It is the other way round from what the catalogue means by it, but so it is.
        if unwelcome > 0 && wears == unwelcome {
            return;
        }
        let is_theirs =
            kind.is_for_anybody(self.settings.is_public) || struck.item.owner.id == user;
        let Some(cracks) = service.cracks.as_ref().filter(|_| is_theirs) else {
            return;
        };
        let is_rented = struck.item.rented_for >= 0;
        if is_rented || (cracks.costume > 0 && wears != cracks.costume) {
            return;
        }

        let place = self.cracked.iter().position(|cracked| cracked.item == id);
        let place = place.unwrap_or_else(|| {
            self.cracked.push(Cracked {
                item: id,
                blows: 0,
                heals: Countdown::of(1),
                breaking: None,
            });
            self.cracked.len().saturating_sub(1)
        });
        let Some(cracked) = self.cracked.get_mut(place) else {
            return;
        };
        if cracked.blows < 1 {
            cracked.blows = struck.item.state.parse().unwrap_or(0);
        }
        cracked.blows = cracked.blows.saturating_add(1);
        let blows = cracked.blows;
        let (each, last) = cracks.counts_for.clone();
        let breaks = blows == cracks.blows;
        if breaks {
            cracked.breaking = Some(Breaking {
                by: user,
                at: struck.position,
                due: Countdown::of(BREAKS_FOR),
                is_asked: false,
                text: None,
            });
        }
        self.ground.arrangement.set_state(id, blows.to_string());
        self.save(id);
        self.show_anew(id);
        for name in [Some(each), breaks.then_some(last)].into_iter().flatten() {
            if !name.is_empty() {
                self.feat(user, name, Step::By(1));
            }
        }
    }

    /// Its owner opens something wrapped at once, with this on what is in it.
    pub(super) fn open_wrapped(&mut self, id: ItemId, by: i32, text: String) {
        let Some(wrapped) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let definition = &wrapped.item.definition;
        let opens = matches!(definition.kind.conduct, Conduct::Crack(_))
            && definition.service.cracks.is_some()
            && wrapped.item.rented_for < 0;
        if !opens || self.is_going(id) {
            return;
        }
        let at = wrapped.position;
        self.cracked.retain(|cracked| cracked.item != id);
        self.cracked.push(Cracked {
            item: id,
            blows: 0,
            heals: Countdown::of(1),
            breaking: Some(Breaking {
                by,
                at,
                due: Countdown::of(BREAKS_FOR),
                is_asked: true,
                text: Some(text),
            }),
        });
        self.empty_crackable(id, by);
    }

    /// Lets time go by for what people strike.
    pub(super) fn run_cracks(&mut self, cycles: u32) {
        let (mut healed, mut broken) = (Vec::new(), Vec::new());
        let arrangement = &self.ground.arrangement;
        for cracked in &mut self.cracked {
            let item = arrangement.floor_item(cracked.item).map(|item| &item.item);
            let kind = item.map(|item| item.definition.kind.conduct);
            let is_monster = kind == Some(Conduct::Crack(Crackable::Monster));
            // It does not count while it is well.
            if is_monster && cracked.heals.pass(cycles) {
                if cracked.blows > 0 {
                    cracked.blows = cracked.blows.saturating_sub(1);
                    healed.push(cracked.item);
                    cracked.heals = Countdown::of(HEALS_AFTER);
                } else {
                    cracked.heals = Countdown::of(1);
                }
            }
            if let Some(breaking) = cracked.breaking.as_mut().filter(|b| !b.is_asked)
                && breaking.due.pass(cycles)
            {
                breaking.is_asked = true;
                broken.push((cracked.item, breaking.by));
            }
        }
        for id in healed {
            self.show_anew(id);
        }
        for (id, by) in broken {
            self.empty_crackable(id, by);
        }
    }

    /// What is in something that is broken is there: this, if it is to appear in the room.
    pub(super) fn break_up(&mut self, id: ItemId, prize: Option<Item>) {
        let Some(place) = self.cracked.iter().position(|cracked| cracked.item == id) else {
            return;
        };
        let at = self
            .cracked
            .remove(place)
            .breaking
            .map(|breaking| breaking.at);
        let conduct = self.ground.arrangement.item(id);
        let conduct = conduct.map(|item| item.definition.kind.conduct);
        match conduct {
            Some(Conduct::Crack(kind)) if kind.is_mended(self.settings.is_public) => {
                self.mend(id, kind);
            }
            _ => drop(self.do_away_with(id)),
        }
        if let Some((item, at)) = prize.zip(at) {
            let tile = self.ground.layout.tile(at);
            let prize = FloorItem {
                item,
                position: at,
                rotation: Direction::North,
                z: tile.map_or(0.0, |tile| tile.stack_height()),
            };
            self.tell(crate::furniture::packet::floor_item_changed(&prize));
            self.put_out(&prize);
        }
    }

    /// Something is whole again. A monster comes back somewhere else.
    fn mend(&mut self, id: ItemId, kind: Crackable) {
        self.ground.arrangement.set_state(id, "0".to_owned());
        if kind == Crackable::Monster
            && let Some(was) = self.ground.arrangement.floor_item(id).cloned()
        {
            let layout = &self.ground.layout;
            let is_free = |state| !matches!(state, TileState::Blocked | TileState::Invalid);
            let free = layout.tiles().filter(|tile| is_free(tile.state()));
            let free: Vec<(Position, f64)> =
                free.map(|t| (t.position(), t.stack_height())).collect();
            if let Some(&(position, z)) = self.chance.pick(&free) {
                self.ground.arrangement.put(FloorItem {
                    position,
                    z,
                    ..was.clone()
                });
                let squares: Vec<Position> = was.footprint().collect();
                self.tell_heights(&squares);
            }
        }
        self.save(id);
        self.show_anew(id);
    }

    /// Puts something in the room that nobody has put there.
    pub(super) fn put_out(&mut self, placed: &FloorItem) {
        let squares: Vec<Position> = placed.footprint().collect();
        self.ground.arrangement.put(placed.clone());
        self.wire(placed.item.id, None);
        self.chest_put_down(placed.item.id);
        self.tell(crate::furniture::packet::floor_item_added(placed));
        self.tell_heights(&squares);
        self.ledger.enter(Entry::Changed(placed.into()));
        self.settle_people(&squares);
        let placed = self.as_it_is(placed.clone());
        self.heed(&placed.item);
    }
}
