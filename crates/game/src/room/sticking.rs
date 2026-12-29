//! Sticking notes on the walls, and writing and reading them.
//!
//! A note never goes back to whoever has stuck it there: it is only torn off, and gone then. Who has no rights in a
//! room sticks one there if it has a pole for that, writes on it once, and it belongs to the owner of the room.

use super::Room;
use super::feat::Step;
use super::ledger::Entry;
use super::packet as room_packet;
use super::rights::Rights;
use super::visitor::{Client, VisitId};
use crate::furniture::placing::Refusal;
use crate::furniture::{Item, ItemId, Nature, Owner, Stage, WallItem, WallPlace, note, packet};

/// What somebody writes on a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writing {
    /// The [colour](note::COLOURS) it gets, or `None` for any but yellow.
    pub colour: Option<&'static str>,
    /// What it says.
    pub text: String,
    /// Whose it is from now on, for one that is left for the owner of the room.
    pub left_to: Option<Owner>,
}

impl<C: Client> Room<C> {
    /// Somebody sticks a note of theirs on a wall. Whatever was on it is gone.
    pub(super) fn stick(&mut self, visit: VisitId, item: &Item, place: WallPlace) {
        let has_rights = self.check_rights(visit).is_ok();
        let may_stick = has_rights || self.has_any(Nature::StickyPole);
        let notes = self.ground.arrangement.wall_items();
        let notes = notes.filter(|note| note.item.definition.kind.nature == Nature::Note);
        let is_full = notes.count() >= self.settings.furniture.notes;
        if self.visitor(visit).is_none() || !may_stick || is_full {
            self.ledger.enter(Entry::Refused(visit, item.id));
            if may_stick {
                self.refuse(visit, Refusal::NotesFull);
            }
            return;
        }
        let mut item = item.clone();
        item.stage = Stage::Untouched;
        note::YELLOW.clone_into(&mut item.state);
        let note = WallItem { item, place };
        self.tell(packet::wall_item_added(&note));
        self.restoring.note((&note).into());
        self.ledger.enter(Entry::Placed(visit, (&note).into()));
        if !has_rights {
            self.tell_one(visit, room_packet::leave_a_note(Some(note.item.id)));
        }
        self.ground.arrangement.hang(note);
        let owner = self.settings.owner.id;
        let by = self.visitor(visit).map(|visitor| visitor.profile.id);
        if let Some(by) = by.filter(|&by| by != owner) {
            self.feat(owner, "NotesReceived", Step::By(1));
            self.feat(by, "NotesLeft", Step::By(1));
        }
    }

    /// Whether there is anything like this in the room.
    fn has_any(&self, nature: Nature) -> bool {
        let arrangement = &self.ground.arrangement;
        let floor = arrangement.floor_items().map(|item| &item.item);
        let mut all = floor.chain(arrangement.wall_items().map(|item| &item.item));
        all.any(|item| item.definition.kind.nature == nature)
    }

    fn note_of(&self, id: ItemId) -> Option<&WallItem> {
        let note = self.ground.arrangement.wall_item(id);
        note.filter(|note| note.item.definition.kind.nature == Nature::Note)
    }

    /// Somebody writes on a note: on any if they have rights, and on their own.
    pub(super) fn write_note(&mut self, visit: VisitId, id: ItemId, writing: Writing) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let has_rights = self.check_rights(visit).is_ok();
        let Some(mut note) = self.note_of(id).cloned() else {
            return;
        };
        let may_write = note.item.owner.id == user || (has_rights && writing.left_to.is_none());
        if !may_write {
            return;
        }
        let colour = writing.colour.unwrap_or_else(|| {
            let others = note::COLOURS.len().saturating_sub(1);
            let any = note::COLOURS.get(self.chance.below(others));
            any.copied().unwrap_or(note::YELLOW)
        });
        note.item.state = note::write(colour, &writing.text);
        if let Some(owner) = writing.left_to {
            note.item.owner = owner;
        }
        self.tell(packet::wall_item_changed(&note));
        self.ledger.enter(Entry::Changed((&note).into()));
        self.ground.arrangement.hang(note);
    }

    /// Somebody reads a note.
    pub(super) fn read_note(&mut self, visit: VisitId, id: ItemId) {
        let Some(mut note) = self.note_of(id).cloned() else {
            return;
        };
        if note::is_blank(&note.item.state) {
            note::YELLOW.clone_into(&mut note.item.state);
            self.ground.arrangement.hang(note.clone());
        }
        self.tell_one(visit, packet::note(&note.item));
    }

    /// Somebody tears off a note or a photo, which is gone then. It has to be theirs, or the room.
    pub(super) fn tear_off(&mut self, visit: VisitId, id: ItemId) {
        let hanging = self.ground.arrangement.wall_item(id);
        let Some(owner) = hanging
            .filter(|item| {
                let nature = item.item.definition.kind.nature;
                matches!(nature, Nature::Note | Nature::Photo)
            })
            .map(|item| item.item.owner.id)
        else {
            return;
        };
        let may_tear = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.rights == Rights::Owner || visitor.profile.id == owner);
        if may_tear && self.take_out(id).is_some() {
            self.ledger.enter(Entry::Discarded(id));
        }
    }
}
