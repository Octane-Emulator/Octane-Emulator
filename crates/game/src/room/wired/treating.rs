//! Boxes that do something for people: hand them something, dress them, open windows of theirs and send them to other
//! rooms.

use super::clock::PULSES;
use super::event::Who;
use super::provisions::{Dispatch, Exit, OtherRoom, Provision};
use super::stack::Scene;
use super::{Job, packet};
use crate::furniture::ItemId;
use crate::furniture::wired::{Act, SendOff, Treat};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// How many people a box sends off at a time.
const MOST_SENT: usize = 50;

/// How much furniture it looks at to find out where to.
const MOST_WAYS: usize = 20;

/// The effect of whoever is sent to another room, or has just come from there by that.
const PASSAGE_GLOW: i32 = 234;

/// For how many pulses they have it if they stay.
const GLOWS_FOR: u64 = 6 * PULSES;

/// How many pulses go by until they go.
const UNTIL_GONE: u64 = 2 * PULSES - 1;

impl<C: Client> Room<C> {
    /// Does what a box does for people.
    pub(super) fn treat(&mut self, scene: &Scene, treat: &Treat) {
        match treat {
            Treat::Hold(message) => {
                let Ok(item) = message.text.parse::<i32>() else {
                    return;
                };
                for visit in self.visitors_for(message.users, scene) {
                    self.have_hold(Who::Visitor(visit), item.max(0));
                }
            }
            Treat::Dress { figure, users } => {
                if Act::is_figure(figure) {
                    for visit in self.visitors_for(*users, scene) {
                        self.dress_for_now(visit, figure);
                    }
                }
            }
            Treat::Open { link, users } => {
                if !link.is_empty() {
                    for visit in self.visitors_for(*users, scene) {
                        self.tell_one(visit, packet::open(link));
                    }
                }
            }
            Treat::SendOff(way) => self.dispatch(scene, way),
        }
    }

    /// Asks the hotel to let people go to another room.
    fn dispatch(&self, scene: &Scene, way: &SendOff) {
        let mut visits = self.visitors_for(way.users, scene);
        visits.truncate(MOST_SENT);
        if visits.is_empty() {
            return;
        }
        let mut by = None;
        let mut or_to = None;
        for id in self
            .furniture_for(&way.picks, scene)
            .into_iter()
            .take(MOST_WAYS)
        {
            let Some(item) = self.ground.arrangement.item(id) else {
                continue;
            };
            if let Some(room) = item.definition.room_named(&item.state) {
                or_to = Some(OtherRoom {
                    room,
                    is_by_link: true,
                });
                break;
            }
            // Only the first of them is asked where it leads.
            if by.is_none() && item.definition.kind.nature.leads_to_its_own() {
                by = Some(id);
            }
        }
        let or_to = or_to.or_else(|| {
            let room = SendOff::room(&way.room)?;
            Some(OtherRoom {
                room,
                is_by_link: false,
            })
        });
        if by.is_some() || or_to.is_some() {
            let dispatch = Dispatch { visits, by, or_to };
            let provision = Provision::SendOff(dispatch);
            self.ledger.enter(Entry::Provided(provision));
        }
    }

    /// Somebody may go to another room, or to a teleporter in this one. They glow, and are gone in a moment.
    pub(super) fn begin_to_go(&mut self, visit: VisitId, exit: Exit) {
        if self.visitor(visit).is_none() {
            return;
        }
        let clock = &self.wired.clock;
        let (goes_at, glows_until) = (clock.after(UNTIL_GONE), clock.after(GLOWS_FOR));
        self.glow(Who::Visitor(visit), PASSAGE_GLOW, glows_until);
        self.wired.plan(goes_at, Job::Go(visit, exit));
    }

    /// Somebody comes in whom a box in another room has sent. They glow for a moment longer.
    pub(in crate::room) fn arrive_glowing(&mut self, visit: VisitId) {
        let until = self.wired.clock.next_cycle() + 2 * PULSES;
        self.glow(Who::Visitor(visit), PASSAGE_GLOW, until);
    }

    /// Now they go.
    pub(super) fn go_away(&mut self, visit: VisitId, exit: Exit) {
        match exit {
            Exit::Here(teleporter) => self.come_out_of(visit, teleporter),
            Exit::Away(packet) => self.tell_one(visit, Ok(packet)),
        }
    }

    /// Puts somebody where a teleporter stands, facing the way it does, whoever is there.
    fn come_out_of(&mut self, visit: VisitId, teleporter: ItemId) {
        let there = self.ground.arrangement.floor_item(teleporter);
        let Some((to, way)) = there.map(|item| (item.position, item.rotation)) else {
            return;
        };
        let who = Who::Visitor(visit);
        self.land(who, to, false);
        if let Some(unit) = self.unit_of_mut(who) {
            unit.turn_to(way);
        }
        self.tell_where(who);
    }

    /// Remembers what somebody looks like, unless that is known already: in the kit of a team they do not look like
    /// themselves either.
    fn keep_own_look(&mut self, visit: VisitId, worn: String) {
        let own = self.before_kit(visit).cloned().unwrap_or(worn);
        self.wired.undressed.entry(visit).or_insert(own);
    }

    /// Whether somebody is dressed by a box.
    pub(in crate::room) fn has_look_kept(&self, visit: VisitId) -> bool {
        self.wired.undressed.contains_key(&visit)
    }

    /// What somebody looked like before a box dressed them, if one has. It is not kept any longer.
    pub(in crate::room) fn own_look(&mut self, visit: VisitId) -> Option<String> {
        self.wired.undressed.remove(&visit)
    }

    /// Dresses somebody until they leave the room, or dress themselves.
    fn dress_for_now(&mut self, visit: VisitId, figure: &str) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let worn = visitor.profile.figure.clone();
        self.keep_own_look(visit, worn);
        self.wear_kit(visit, figure.to_owned(), false);
    }
}
