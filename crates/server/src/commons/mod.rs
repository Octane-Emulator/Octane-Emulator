//! What the rooms of one owner let each other go by, as the database has it.
//!
//! A room that is open says by itself what it offers. This is for whoever wants to know of all the others: what somebody
//! can choose from on the form of a box, and what a room is to know that opens.

use std::collections::BTreeSet;
use std::sync::Arc;

use polaris_game::furniture::wired::{Held, Neighbour, Offer};
use polaris_game::{Arrangement, Keeper, Loan, Needs};

use crate::furniture::{Catalogue, StoredItem};
use crate::store::{Store, StoreError};
use crate::wired;

pub(crate) mod table;

/// A room of somebody that has something in it which others may go by.
#[derive(Debug, Clone, PartialEq)]
pub struct NeighbourRoom {
    /// The room.
    pub room: i32,
    /// What it is called.
    pub title: String,
    /// The boxes in it that others may go by and that somebody has set.
    pub items: Vec<StoredItem>,
}

/// What some furniture of a room offers.
fn offer(
    (room, owner): (i32, i32),
    catalogue: &Catalogue,
    items: Vec<StoredItem>,
    now: i64,
) -> Offer {
    let texts = wired::texts(&items);
    let arrangement: Arrangement = catalogue.arrange(items, now);
    let setups = wired::setups(&texts, &arrangement);
    let boxes: BTreeSet<_> = setups.keys().copied().collect();
    Offer::of((room, owner), boxes, &arrangement, |id| setups.get(&id))
}

/// What the rooms of somebody offer, but for one, in the order of what they are called.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn neighbours(
    store: &dyn Store,
    catalogue: &Catalogue,
    (owner, but): (i32, i32),
    now: i64,
) -> Result<Vec<Neighbour>, StoreError> {
    // Those that are nobody's do not belong together.
    if owner <= 0 {
        return Ok(Vec::new());
    }
    let rooms = store.neighbour_rooms(owner, but)?.into_iter();
    let neighbours = rooms.map(|room| {
        let offer = offer((room.room, owner), catalogue, room.items, now);
        Neighbour::new(&room.title, offer)
    });
    Ok(neighbours.collect())
}

/// What a room is to know of the others it goes by.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn loan(
    store: &dyn Store,
    catalogue: &Catalogue,
    needs: &Needs,
    now: i64,
) -> Result<Loan, StoreError> {
    let mut loan = Loan {
        variables: needs.variables.clone(),
        ..Loan::default()
    };
    let mut there = BTreeSet::new();
    for &room in &needs.rooms {
        if let Some(owner) = store.owner_of(room)? {
            there.insert(room);
            let items = store.boxes_in(room)?;
            loan.offers
                .push(Arc::new(offer((room, owner), catalogue, items, now)));
        }
    }
    for &of in needs.variables.iter().filter(|of| there.contains(&of.room)) {
        let held = store.shared(of)?.into_iter();
        let held = held.map(|(keeper, held)| (of, keeper, wired::dated(keeper, held, now)));
        loan.held.extend(held);
        let tables = store.tables_in(of.room, Some(of.item))?.into_iter();
        let theirs = tables.filter(|(keeper, ..)| !matches!(keeper, Keeper::Somebody(..=0)));
        let theirs = theirs.map(|(keeper, _, rows)| (of, keeper, rows));
        loan.tables.extend(theirs);
    }
    Ok(loan)
}

/// What somebody or a room has of a variable, of which other rooms go by it.
pub type SharedValue = (Keeper, Held);
