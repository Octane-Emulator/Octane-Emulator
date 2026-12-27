//! Telling clients which variables there are in a room.

use std::collections::BTreeMap;

use crate::furniture::wired::{Holder, Listed, Setup, packet};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::event::Who;

/// How many variables go in one packet.
const AT_ONCE: usize = 100;

impl<C: Client> Room<C> {
    /// The variables there are in the room, in the order clients list them in.
    fn listed(&self) -> Vec<Listed<'_>> {
        let boxes = self.wired.boxes.iter();
        let makers = boxes.filter_map(|(&id, placed)| match &*placed.setup {
            Setup::Maker(maker) => Some((id, maker)),
            _ => None,
        });
        Listed::all(makers, |holder, name| self.is_had_by_any(holder, name))
    }

    /// Whether any furniture on the floor has something that is there by itself, or any pet. Nobody else is
    /// asked about, for the client only wants to know of what is only so of them.
    fn is_had_by_any(&self, holder: Holder, name: &str) -> bool {
        if holder == Holder::Furni {
            let mut pieces = self.ground.arrangement.floor_items();
            return pieces.any(|piece| self.has_piece_fact(piece.item.id, name));
        }
        let mut pets = self.companions.iter();
        pets.any(|companion| self.has_somebody_fact(Who::Pet(companion.pet.id), name))
    }

    fn may_look(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.wired.may_look)
    }

    /// Somebody's client wants to know whether the list of variables it has is still right.
    pub(in crate::room) fn sum_up_variables(&self, visit: VisitId) {
        if self.may_look(visit) {
            let digest = Listed::digest_of_all(&self.listed());
            self.tell_one(visit, packet::variables_digest(digest));
        }
    }

    /// Somebody's client has this list of variables, each by its name and its number, and wants to know what
    /// is not right about it.
    pub(in crate::room) fn compare_variables(&self, visit: VisitId, known: &[(String, i32)]) {
        if !self.may_look(visit) {
            return;
        }
        let all = self.listed();
        let digest = Listed::digest_of_all(&all);
        // If one is there more than once, the last is meant.
        let mut gone: BTreeMap<&str, i32> = known
            .iter()
            .map(|(name, digest)| (name.as_str(), *digest))
            .collect();
        let mut changed = all;
        changed.retain(|listed| gone.remove(listed.id()) != Some(listed.digest()));
        let mut gone: Vec<&str> = gone.into_keys().collect();

        let mut rest = changed.as_slice();
        loop {
            let (now, later) = rest.split_at(rest.len().min(AT_ONCE));
            let is_last = later.is_empty();
            let packet = packet::variables_changed(digest, is_last, &gone, now);
            self.tell_one(visit, packet);
            if is_last {
                break;
            }
            gone.clear();
            rest = later;
        }
    }
}
