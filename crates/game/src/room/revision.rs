//! Changing how a room is set up while people are in it.

use super::{Client, IdleRules, Rights, Room, Understanding, VisitId, WiredPass};
use crate::furniture::Owner;

/// What may change about a room with people in it, as it is from now on.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are that many switches in the room settings"
)]
pub struct Revision {
    /// Whose it is, which only the hotel's staff change.
    pub owner: Owner,
    /// What the room is called.
    pub name: String,
    /// Whether people may walk through each other.
    pub allows_walkthrough: bool,
    /// Whether people may walk under whatever is high enough.
    pub allows_underpass: bool,
    /// Whether stepping onto the door leaves the room.
    pub leave_by_door: bool,
    /// How long people may do nothing, or `None` to let them.
    pub idling: Option<IdleRules>,
    /// How far somebody is heard.
    pub hearing_distance: i32,
    /// Whether others may bring pets. If not, those that are there go home.
    pub welcomes_pets: bool,
    /// Whether no pet says anything.
    pub silences_pets: bool,
}

impl<C: Client> Room<C> {
    /// Somebody's client understands more or less from now on.
    pub(super) fn understand(&mut self, visit: VisitId, what: Understanding) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.understands = what;
            // One that has just understood it hears of it even if there is nothing.
            if what.veils {
                self.show_veils(visit);
            }
        }
    }

    /// Has somebody hold other rights. Everybody sees it, by what they carry.
    pub(super) fn entitle(&mut self, visit: VisitId, rights: Rights, wired: WiredPass) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            let could_look = std::mem::replace(&mut visitor.wired, wired).may_look;
            visitor.entitle(rights);
            if could_look != wired.may_look {
                self.describe_labels(visit);
            }
        }
    }

    /// Notes until when somebody may say nothing.
    pub(super) fn mute(&mut self, visit: VisitId, until: i64) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.muted_until = until;
        }
    }

    /// Notes until when somebody may say nothing anywhere.
    pub(super) fn silence(&mut self, visit: VisitId, until: i64) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.silenced_until = until;
        }
    }

    /// Sets the room up otherwise.
    pub(super) fn revise(&mut self, revision: Revision) {
        self.ground
            .revise(revision.allows_walkthrough, revision.allows_underpass);
        let settings = &mut self.settings;
        settings.owner = revision.owner;
        settings.name = revision.name;
        settings.leave_by_door = revision.leave_by_door;
        settings.idling = revision.idling;
        settings.chat.distance = revision.hearing_distance;
        settings.pets.welcomes_all = revision.welcomes_pets;
        settings.pets.are_silent = revision.silences_pets;
        if !revision.welcomes_pets {
            self.turn_out_strays();
        }
        self.settle_with_owner();
    }
}
