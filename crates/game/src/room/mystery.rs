//! Boxes that two people open together, one with the box and one with the key, and trophies that somebody writes on.

use super::Room;
use super::adorning::Objection;
use super::clock::{Countdown, seconds};
use super::ledger::Entry;
use super::packet as room_packet;
use super::visitor::{Client, VisitId};
use crate::furniture::{ItemId, Nature, packet};

/// How long a box waits for whoever has to open it as well.
const WAITS_FOR: u32 = seconds(61);

/// The colours of boxes and keys that clients know.
const COLOURS: [&str; 8] = [
    "purple",
    "blue",
    "green",
    "yellow",
    "lilac",
    "orange",
    "turquoise",
    "red",
];

/// The colour of a box or a key by the name of the piece: its last word, if it is a colour that clients know.
#[must_use]
pub fn mystery_colour(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    let last = name.rsplit('_').next()?;
    COLOURS.into_iter().find(|&colour| colour == last)
}

/// A box that waits for its key.
#[derive(Debug)]
pub(super) struct Waiting {
    pair: Pair,
    /// Who has asked. It is for the other one to answer.
    opener: i32,
    left: Countdown,
}

/// A box and a key that fit each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    /// The box.
    pub casket: ItemId,
    /// Whose that is.
    pub owner: i32,
    /// The key.
    pub key: ItemId,
    /// Whose that is, which is somebody else.
    pub keeper: i32,
    /// The colour of both. `None` is none that clients know.
    pub colour: Option<&'static str>,
}

impl<C: Client> Room<C> {
    /// Somebody clicks a box: whoever's it is, or whoever has a key to it here. The first of them asks for the other,
    /// and the other opens it.
    pub(super) fn try_casket(&mut self, visit: VisitId, id: ItemId) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let waiting = self.waiting.iter();
        if let Some(waiting) = waiting.map(|w| w.pair).find(|pair| pair.casket == id) {
            if user == waiting.owner || user == waiting.keeper {
                self.answer_mystery(user, waiting);
            }
            return;
        }
        let Some(casket) = self.ground.arrangement.item(id) else {
            return;
        };
        let owner = casket.owner.id;
        let is_theirs = owner == user;
        let colour = mystery_colour(&casket.definition.name);
        let mut floor = self.ground.arrangement.floor_items().map(|i| &i.item);
        let key = floor.find(|key| {
            key.definition.kind.nature == Nature::MysteryKey
                && key.owner.id != owner
                && key.rented_for < 0
                && (is_theirs || key.owner.id == user)
                && mystery_colour(&key.definition.name) == colour
        });
        let Some(key) = key.filter(|_| casket.rented_for < 0) else {
            self.ledger
                .enter(Entry::Objected(visit, Objection::NoKeyFits { is_theirs }));
            return;
        };
        let pair = Pair {
            casket: id,
            owner,
            key: key.id,
            keeper: key.owner.id,
            colour,
        };
        let both = self.visit_by(owner).zip(self.visit_by(pair.keeper));
        let Some((owner, keeper)) = both else {
            self.ledger
                .enter(Entry::Objected(visit, Objection::OtherIsMissing));
            return;
        };
        self.waiting.push(Waiting {
            pair,
            opener: user,
            left: Countdown::of(WAITS_FOR),
        });
        for visit in [owner, keeper] {
            self.tell_one(visit, room_packet::mystery_waits());
        }
    }

    /// Somebody clicks a key of theirs, which opens the box that waits for it.
    pub(super) fn try_key(&mut self, visit: VisitId, id: ItemId) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let owner = self.ground.arrangement.item(id).map(|key| key.owner.id);
        let Some(user) = user.filter(|_| user == owner) else {
            return;
        };
        let mut waiting = self.waiting.iter().map(|waiting| waiting.pair);
        match waiting.find(|pair| pair.key == id) {
            Some(pair) => self.answer_mystery(user, pair),
            None => self
                .ledger
                .enter(Entry::Objected(visit, Objection::NoBoxWaits)),
        }
    }

    /// Somebody answers whoever has asked them. The hotel then sees to what is in the box.
    fn answer_mystery(&mut self, user: i32, pair: Pair) {
        let is_it = |waiting: &Waiting| waiting.pair == pair;
        let place = self.waiting.iter().position(is_it);
        let Some(place) = place.filter(|&place| {
            let waiting = self.waiting.get(place);
            waiting.is_some_and(|waiting| waiting.opener != user)
        }) else {
            return;
        };
        self.waiting.remove(place);
        let is_here = |id: ItemId| self.ground.arrangement.item(id).is_some() && !self.is_going(id);
        let are_here = is_here(pair.casket)
            && is_here(pair.key)
            && self.visit_by(pair.owner).is_some()
            && self.visit_by(pair.keeper).is_some();
        if are_here {
            self.spending.extend([pair.casket, pair.key]);
            self.ledger.enter(Entry::Unlocked(pair));
        } else {
            self.stop_waiting(pair);
        }
    }

    /// The hotel has seen to a box. If this is so it and its key are used up, and otherwise they stay as they are.
    pub(super) fn unlocked(&mut self, pair: Pair, is_done: bool) {
        for id in [pair.casket, pair.key] {
            self.spending.retain(|&other| other != id);
            if is_done {
                self.remove(id, packet::floor_item_removed);
            }
        }
        if !is_done {
            self.stop_waiting(pair);
        }
    }

    /// Somebody does not wait any longer, and the other one neither.
    pub(super) fn cancel_mystery(&mut self, visit: VisitId) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let is_theirs =
            |waiting: &Waiting| [waiting.pair.owner, waiting.pair.keeper].contains(&user);
        if let Some(place) = self.waiting.iter().position(is_theirs) {
            let waiting = self.waiting.remove(place);
            self.stop_waiting(waiting.pair);
        }
    }

    /// Lets time go by for boxes that wait.
    pub(super) fn run_mysteries(&mut self, cycles: u32) {
        let mut over = Vec::new();
        self.waiting.retain_mut(|waiting| {
            let is_over = waiting.left.pass(cycles);
            if is_over {
                over.push(waiting.pair);
            }
            !is_over
        });
        for pair in over {
            self.stop_waiting(pair);
        }
    }

    fn stop_waiting(&self, pair: Pair) {
        for user in [pair.owner, pair.keeper] {
            if let Some(visit) = self.visit_by(user) {
                self.tell_one(visit, room_packet::mystery_is_over());
            }
        }
    }

    /// Somebody writes on a trophy of theirs that nothing is on yet, or opens one that is still wrapped, with this on
    /// it. It is there for good.
    pub(super) fn engrave(&mut self, visit: VisitId, id: ItemId, text: String) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let item = self.ground.arrangement.item(id);
        let Some(item) = item.filter(|item| Some(item.owner.id) == user) else {
            return;
        };
        if item.definition.kind.nature == Nature::Trophy && item.state.is_empty() {
            self.ground.arrangement.set_state(id, text);
            self.show_anew(id);
            self.save(id);
        } else if item.definition.name.contains("mysterytrophy") {
            self.open_wrapped(id, item.owner.id, text);
        }
    }
}
