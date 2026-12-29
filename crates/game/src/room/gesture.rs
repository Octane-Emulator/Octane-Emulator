//! What people do with themselves for the others to see: dancing, waving, holding up a sign, and respecting somebody.

use std::collections::BTreeSet;

use super::Room;
use super::adorning::details_of;
use super::goal::Goal;
use super::ledger::Entry;
use super::order::Order;
use super::packet::{self, Unworthy};
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::furniture::details::{Details, Votes};
use crate::furniture::wired::Action;
use crate::furniture::{Item, ItemId};

/// Waving, by the client's number.
const WAVE: i32 = 1;
const KISS: i32 = 2;
const LAUGH: i32 = 3;
/// Going to sleep.
const DOZE: i32 = 5;
/// A thumb that goes up, which is also what somebody does who respects somebody.
const THUMB: i32 = 7;

/// Something somebody does. Whether they may is settled before it gets here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// They dance this, by the client's number. Zero is to stop.
    Dance(i32),
    /// They do this once.
    Act(i32),
    /// They hold up this sign.
    Sign(u8),
    /// They stop where they are, and sit down, or get up.
    Settle(bool),
    /// They hold up this habbicon, which is a picture that everybody sees for a moment.
    HoldUp(i32),
}

/// What makes a room one for shows, where only who is on the stage is respected, and only before an audience.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stage {
    /// The furniture that is a stage, by name and in small letters.
    pub names: BTreeSet<String>,
    /// How many people have to be there, whoever is on the stage included.
    pub audience: usize,
}

impl Stage {
    fn is_made_of(&self, item: &Item) -> bool {
        self.names.contains(&item.definition.name.to_lowercase())
    }
}

/// What wired remembers of something that somebody does once.
const fn remembered(action: i32) -> Option<Action> {
    match action {
        WAVE => Some(Action::Wave),
        KISS => Some(Action::Kiss),
        LAUGH => Some(Action::Laugh),
        DOZE => Some(Action::Asleep),
        THUMB => Some(Action::Respect),
        _ => None,
    }
}

impl<C: Client> Room<C> {
    /// Somebody does something.
    pub(super) fn gesture(&mut self, visit: VisitId, gesture: Gesture) {
        let by = visit;
        let visit = match gesture {
            Gesture::Dance(_) | Gesture::Act(_) => self.led_by(visit),
            _ => visit,
        };
        // Whoever is led does not get on by it.
        let is_own = visit == by;
        match gesture {
            Gesture::Act(DOZE) | Gesture::Settle(_) | Gesture::HoldUp(_) => {}
            _ => self.wake(Who::Visitor(visit)),
        }
        match gesture {
            Gesture::Dance(dance) => self.dance(visit, dance, is_own),
            Gesture::Act(action) => self.do_once(visit, action, is_own),
            Gesture::Sign(sign) => self.hold_up(visit, sign),
            Gesture::HoldUp(icon) => {
                let visitor = self.visitors.iter().find(|v| v.visit == visit);
                if let Some(unit) = visitor.map(|visitor| visitor.unit.id()) {
                    self.tell(packet::habbicon(unit, icon));
                }
            }
            Gesture::Settle(sits) => {
                self.order(visit, if sits { Order::SitDown } else { Order::GetUp });
                self.wake(Who::Visitor(visit));
            }
        }
    }

    /// Somebody dances, or stops. Whoever dances that already does no more than before, but wired hears of it once more.
    fn dance(&mut self, visit: VisitId, dance: i32, is_own: bool) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if visitor.bearing.dancing() != dance {
            let danced = visitor.bearing.is_dancing();
            let packet = visitor.bearing.dance(visitor.unit.id(), dance);
            let user = visitor.profile.id;
            self.tell(packet);
            self.notice_dancing(visit, danced, dance > 0);
            if dance > 0 && is_own {
                self.strive_for(user, Goal::Dance);
            }
        }
        if let Some(dance) = u8::try_from(dance).ok().filter(|&dance| dance > 0) {
            self.has_acted(visit, Action::Dance(Some(dance)));
        }
    }

    fn do_once(&mut self, visit: VisitId, action: i32, is_own: bool) {
        if action == DOZE {
            self.fall_asleep(visit);
        }
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let (unit, user) = (visitor.unit.id(), visitor.profile.id);
        self.tell(packet::action(unit, action));
        if action == WAVE {
            self.stop_dancing(Who::Visitor(visit));
            if is_own {
                self.strive_for(user, Goal::Wave);
            }
        }
        if let Some(action) = remembered(action) {
            self.has_acted(visit, action);
        }
    }

    /// Somebody holds up a sign. The clients see it at the next cycle, and how long it stays is up to them.
    fn hold_up(&mut self, visit: VisitId, sign: u8) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.unit.hold_up(sign);
        let user = visitor.profile.id;
        self.has_acted(visit, Action::Sign(Some(sign)));
        if Votes::is_vote(sign) {
            self.count_sign(user, sign);
        }
    }

    /// Adds the number on a sign to everything that counts those.
    fn count_sign(&mut self, user: i32, sign: u8) {
        let items = self.ground.arrangement.floor_items();
        let counters: Vec<(ItemId, Votes)> = items
            .filter(|item| details_of(&item.item) == Some(Details::Votes))
            .map(|item| (item.item.id, Votes::read(&item.item.state)))
            .filter(|(_, votes)| votes.is_open())
            .collect();
        for (id, votes) in counters {
            if self.voters.entry(id).or_default().insert(user) {
                self.adorn_with(id, votes.with(sign).state());
            }
        }
    }

    /// Somebody wants to respect a user who may be here. The hotel hears of it if they are, and knows whether they may.
    pub(super) fn want_to_respect(&mut self, visit: VisitId, user: i32) {
        let Some(whom) = self.visitors.iter().find(|v| v.profile.id == user) else {
            return;
        };
        match self.unworthy(whom.unit.position()) {
            Some(why) => self.tell_one(visit, packet::unworthy(why)),
            None => self.ledger.enter(Entry::Respects(visit, whom.visit)),
        }
    }

    /// Why nobody on a square can be respected in a room for shows.
    fn unworthy(&self, at: crate::floor::Position) -> Option<Unworthy> {
        let stage = self.settings.gear.stage.as_ref()?;
        let arrangement = &self.ground.arrangement;
        let mut items = arrangement.floor_items();
        if !items.any(|item| stage.is_made_of(&item.item)) {
            return None;
        }
        if !arrangement.at(at).any(|item| stage.is_made_of(&item.item)) {
            return Some(Unworthy::NotOnStage);
        }
        let is_seen = self.visitors.len() >= stage.audience.max(1);
        (!is_seen).then_some(Unworthy::NoAudience)
    }

    /// Somebody has respected somebody, who has been respected so often now.
    pub(super) fn respected(&mut self, visit: VisitId, user: i32, received: i32) {
        self.tell(packet::respected(user, received));
        let Some(unit) = self.visitor(visit).map(|visitor| visitor.unit.id()) else {
            return;
        };
        self.tell(packet::action(unit, THUMB));
        self.wake(Who::Visitor(visit));
        self.stop_dancing(Who::Visitor(visit));
    }
}
