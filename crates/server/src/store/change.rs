//! What only its last state is worth writing down of.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use polaris_game::furniture::Record;
use polaris_game::{ItemId, Keeper, VariableEntry};

/// Something in a room that is another way than it was. Whatever is noted of the same thing before it is of no use any more.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Where a piece of furniture is, and its state, by the room it is in.
    Furniture(i32, Record),
    /// What something has for a variable, or that it has it no more, by the room.
    Variable(i32, VariableEntry),
}

/// What a change is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum About {
    Piece(ItemId),
    Value(i32, Keeper, ItemId),
}

impl Change {
    /// Whether it says all there is to say of what it is about.
    pub(super) const fn is_whole(&self) -> bool {
        self.about().is_some()
    }

    /// What it is about, unless it goes by what was there before it.
    const fn about(&self) -> Option<About> {
        match self {
            Self::Furniture(_, record) => Some(About::Piece(record.id)),
            Self::Variable(
                room,
                VariableEntry::Kept(keeper, variable, _) | VariableEntry::Lost(keeper, variable),
            ) => Some(About::Value(*room, *keeper, *variable)),
            Self::Variable(..) => None,
        }
    }
}

/// The changes that wait for a clerk, one for each thing they are about.
#[derive(Debug, Clone, Default)]
pub(super) struct Sheet(Arc<Mutex<Lines>>);

#[derive(Debug, Default)]
struct Lines {
    changes: BTreeMap<About, Change>,
    /// Whether a clerk has it by now.
    is_taken: bool,
}

impl Sheet {
    fn lines(&self) -> MutexGuard<'_, Lines> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds a change in place of what there is about the same thing. It is given back if that cannot be, as a clerk has the
    /// sheet or it is not one that replaces what was before it.
    pub(super) fn add(&self, change: Change) -> Result<(), Change> {
        let mut lines = self.lines();
        match change.about() {
            Some(about) if !lines.is_taken => {
                lines.changes.insert(about, change);
                Ok(())
            }
            _ => Err(change),
        }
    }

    /// Everything on it. Nothing can be added from now on.
    pub(super) fn take(&self) -> Vec<Change> {
        let mut lines = self.lines();
        lines.is_taken = true;
        std::mem::take(&mut lines.changes).into_values().collect()
    }
}
