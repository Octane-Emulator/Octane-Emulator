//! The notes over furniture, and who is told of them.

use std::sync::Arc;

use polaris_protocol::Packet;

use super::{Sway, packet};
use crate::furniture::ItemId;
use crate::furniture::wired::{Extra, Label, Setup};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

impl<C: Client> Room<C> {
    /// The note a box is, if it is one.
    pub(super) fn label_on(&self, id: ItemId) -> Option<&Label> {
        match &**self.wired.setup(id)? {
            Setup::Extra(Extra::Label(label)) => Some(label),
            _ => None,
        }
    }

    /// Tells somebody of every note in the room that they may read. Their client forgets all it had.
    pub(in crate::room) fn describe_labels(&self, visit: VisitId) {
        let may_look = self.visitor(visit).is_some_and(|v| v.wired.may_look);
        let ids = self.wired.boxes.keys();
        let labels = ids.filter_map(|&id| Some((id, self.label_on(id)?)));
        let labels = labels.filter(|(_, label)| label.is_for_all || may_look);
        let labels: Vec<(ItemId, &Label)> = labels.collect();
        self.tell_one(visit, packet::labels(&labels));
    }

    /// A note has come into the room, or is another now. Whoever may not read it does not have it any more.
    pub(super) fn show_label(&self, id: ItemId) {
        let Some(label) = self.label_on(id) else {
            return;
        };
        let send = |packet: Option<Packet>, may: bool| {
            let Some(packet) = packet else { return };
            let readers = self.visitors.iter();
            for visitor in readers.filter(|v| (label.is_for_all || v.wired.may_look) == may) {
                visitor.client.send(&packet);
            }
        };
        send(
            self.sound(packet::labels_changed(&[(id, label)], &[])),
            true,
        );
        send(self.sound(packet::labels_changed(&[], &[id])), false);
    }

    /// Something has left the room. If it was a note, nobody has it any more.
    pub(super) fn take_label_away(&self, id: ItemId) {
        if self.label_on(id).is_some() {
            self.tell(packet::labels_changed(&[], &[id]));
        }
    }

    /// Somebody writes a note.
    pub(super) fn write_label(&mut self, visit: VisitId, id: ItemId, text: &str) {
        let text = Label::typed(text);
        self.change_label(visit, id, |label| Label { text, ..label });
    }

    /// Somebody says what a note looks like and who reads it, by the client's numbers.
    pub(super) fn set_label(
        &mut self,
        visit: VisitId,
        id: ItemId,
        (colour, readers): (i32, i32),
        stays_open: bool,
    ) {
        self.change_label(visit, id, |label| label.set(colour, readers, stays_open));
    }

    fn change_label(&mut self, visit: VisitId, id: ItemId, change: impl FnOnce(Label) -> Label) {
        let sway = self.visitor(visit).map(|visitor| visitor.wired.may_set);
        if sway.unwrap_or_default() == Sway::Nothing {
            return;
        }
        let Some(label) = self.label_on(id).cloned() else {
            return;
        };
        let setup = Setup::Extra(Extra::Label(change(label)));
        if let Some(placed) = self.wired.boxes.get_mut(&id) {
            placed.setup = Arc::new(setup.clone());
            placed.is_fresh = false;
        }
        self.ledger.enter(Entry::Wired(id, Box::new(setup)));
        self.show_label(id);
    }
}
