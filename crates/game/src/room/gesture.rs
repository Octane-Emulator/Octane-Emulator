//! What people do with themselves for the others to see: dancing, waving, holding up a sign, and respecting somebody.

use std::collections::BTreeSet;

use super::Room;
use super::adorning::details_of;
use super::goal::Goal;
use super::ledger::Entry;
use super::order::Order;
use super::packet::{self, Unworthy};
use super::visitor::{Client, VisitId};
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

/// The highest number that a sign counts for.
const HIGHEST_VOTE: u8 = 10;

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
            _ => self.has_stirred(visit),
        }
        match gesture {
            Gesture::Dance(dance) => self.dance(visit, dance, is_own),
            Gesture::Act(action) => self.act_out(visit, action, is_own),
            Gesture::Sign(sign) => self.hold_up(visit, sign),
            Gesture::HoldUp(icon) => {
                let visitor = self.visitors.iter().find(|v| v.visit == visit);
                if let Some(unit) = visitor.map(|visitor| visitor.unit.id()) {
                    self.tell(packet::habbicon(unit, icon));
                }
            }
            Gesture::Settle(sits) => {
                self.order(visit, if sits { Order::SitDown } else { Order::GetUp });
                self.has_stirred(visit);
            }
        }
    }

    /// Somebody has done something, and is awake.
    fn has_stirred(&mut self, visit: VisitId) {
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
        if let Some(visitor) = visitor
            && visitor.idleness.stir()
        {
            let unit = visitor.unit.id();
            self.tell_idle(unit, false);
        }
    }

    fn dance(&mut self, visit: VisitId, dance: i32, is_own: bool) {
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
        let Some(visitor) = visitor.filter(|visitor| visitor.bearing.dancing() != dance) else {
            return;
        };
        let packet = visitor.bearing.dance(visitor.unit.id(), dance);
        let user = visitor.profile.id;
        self.tell(packet);
        if dance > 0 && is_own {
            self.ledger.enter(Entry::Strove(user, Goal::Dance));
        }
    }

    fn act_out(&mut self, visit: VisitId, action: i32, is_own: bool) {
        let now = self.wired.now();
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let (unit, user) = (visitor.unit.id(), visitor.profile.id);
        let mut told = Vec::new();
        if action == DOZE {
            visitor.idleness.doze();
            told.extend(visitor.bearing.stop_dancing(unit));
            told.push(packet::user_idle(unit, true));
        }
        told.push(packet::action(unit, action));
        if action == WAVE {
            told.extend(visitor.bearing.stop_dancing(unit));
        }
        // Of these the selector does not know afterwards.
        let is_kept = !matches!(action, KISS | LAUGH);
        if let Some(action) = remembered(action).filter(|_| is_kept) {
            visitor.lately = Some((action, now));
        }
        for packet in told {
            self.tell(packet);
        }
        if action == WAVE && is_own {
            self.ledger.enter(Entry::Strove(user, Goal::Wave));
        }
    }

    /// Somebody holds up a sign. The clients see it at the next cycle, and how long it stays is up to them.
    fn hold_up(&mut self, visit: VisitId, sign: u8) {
        let now = self.wired.now();
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.unit.hold_up(sign);
        visitor.lately = Some((Action::Sign(Some(sign)), now));
        let user = visitor.profile.id;
        if sign <= HIGHEST_VOTE {
            self.count_sign(user, sign);
        }
    }

    /// Adds the number on a sign to everything that counts those.
    fn count_sign(&mut self, user: i32, sign: u8) {
        let items = self.ground.arrangement.floor_items();
        let counters: Vec<(ItemId, Votes)> = items
            .filter(|item| details_of(&item.item) == Some(Details::Votes))
            .map(|item| (item.item.id, Votes::read(&item.item.state)))
            .filter(|(_, votes)| !votes.is_over())
            .collect();
        for (id, votes) in counters {
            if self.voted.entry(id).or_default().insert(user) {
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
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let unit = visitor.unit.id();
        let still = visitor.bearing.stop_dancing(unit);
        self.tell(packet::action(unit, THUMB));
        self.has_stirred(visit);
        if let Some(packet) = still {
            self.tell(packet);
        }
    }

    /// Says who goes by a number, for whoever wants to know what they say of themselves.
    pub(super) fn ask_tags(&self, visit: VisitId, unit: i32) {
        let them = self.visitors.iter().find(|v| v.unit.id() == unit);
        if let Some(them) = them {
            self.ledger
                .enter(Entry::TagsAsked(visit, unit, them.profile.id));
        }
    }
}
