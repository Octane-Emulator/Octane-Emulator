//! Putting a room back to how it was when it opened.
//!
//! The room remembers where everything was then and in which state, and of what has come since where it was first put. Whoever
//! owns it can have all of that put back in the creator tools. What is not there any more does not come back, and nothing but
//! furniture changes.

use std::collections::HashMap;

use super::Room;
use super::ledger::Entry;
use super::visitor::Client;
use crate::furniture::details::Details;
use crate::furniture::{Arrangement, Conduct, Item, ItemId, Nature, Record, Shown};

/// How each piece was that has been in the room since it opened.
#[derive(Debug, Default)]
pub(super) struct Restoring(HashMap<ItemId, Record>);

/// All furniture, as it would be written down now.
fn records(arrangement: &Arrangement) -> impl Iterator<Item = (Record, &Item)> {
    let floor = arrangement.floor_items();
    let floor = floor.map(|item| (Record::from(item), &item.item));
    let walls = arrangement.wall_items();
    floor.chain(walls.map(|item| (Record::from(item), &item.item)))
}

/// Whether the state of something stays as it is by now, for there is more to it than how it looks: what is written on it,
/// how much has been put in it or how far it has come.
fn keeps_state(item: &Item) -> bool {
    let kind = item.definition.kind;
    let is_worth_something = matches!(
        kind.nature,
        Nature::HighScores
            | Nature::Note
            | Nature::Trophy
            | Nature::Jukebox
            | Nature::Space
            | Nature::Promise
            | Nature::Wired(_)
    );
    is_worth_something
        || matches!(
            kind.conduct,
            Conduct::Crack(_) | Conduct::Feed | Conduct::Fill
        )
        || matches!(
            kind.shown,
            Shown::Details(Details::Plant | Details::Lock | Details::Votes)
        )
}

impl Restoring {
    /// How everything is in a room that opens.
    pub(super) fn of(arrangement: &Arrangement) -> Self {
        let records = records(arrangement).map(|(record, _)| (record.id, record));
        Self(records.collect())
    }

    /// Something has been put in the room. If it has been there before, it is where that was that counts.
    pub(super) fn note(&mut self, record: Record) {
        self.0.entry(record.id).or_insert(record);
    }
}

impl<C: Client> Room<C> {
    /// Has everything written down as it was when the room opened. The room has to be closed after that and opened again.
    pub(super) fn roll_back(&self) {
        for (now, item) in records(&self.ground.arrangement) {
            let Some(then) = self.restoring.0.get(&now.id) else {
                continue;
            };
            let mut state = then.state.clone();
            if keeps_state(item) {
                state.clone_from(&now.state);
            }
            let restored = Record {
                spot: then.spot.clone(),
                state,
                ..now.clone()
            };
            if restored != now {
                self.ledger.enter(Entry::Changed(restored));
            }
        }
    }
}
