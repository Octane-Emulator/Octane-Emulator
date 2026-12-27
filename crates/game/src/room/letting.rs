//! Spaces that people rent for some days, to build in what is under them.
//!
//! Whoever rents one has no rights in the room, but may put things of theirs in it, and move and use them there. When
//! the rent is over they have those back. A space knows by its state who rents it, and until when.

use std::time::{SystemTime, UNIX_EPOCH};

use super::Room;
use super::ledger::Entry;
use super::rights::Rights;
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::floor::Position;
use crate::furniture::{FloorItem, Item, ItemId, Nature};

/// The state of a space that nobody rents.
pub(super) const VACANT: &str = "0:0";

/// What the names of the spaces begin with that are priced by their size, which follows.
const PRICED_BY_SIZE: &str = "hblooza_spacerent";

/// What any other costs.
const PRICE: i32 = 1337;

/// A space that somebody asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    /// Which.
    pub item: ItemId,
    /// What it costs, in credits.
    pub price: i32,
    /// Who rents it.
    pub lease: Lease,
}

/// Who rents a space, and until when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lease {
    /// Who, or 0 for nobody.
    pub tenant: i32,
    /// Until when, in seconds since 1970, or 0.
    pub until: i32,
}

impl Lease {
    /// The lease in the state of a space. What is none is that of nobody.
    #[must_use]
    pub fn read(state: &str) -> Self {
        let lease = state.split_once(':').and_then(|(tenant, until)| {
            Some(Self {
                tenant: tenant.parse().ok()?,
                until: until.parse().ok()?,
            })
        });
        lease.unwrap_or_default()
    }

    /// The state of a space that is rented like this.
    #[must_use]
    pub fn state(self) -> String {
        format!("{}:{}", self.tenant, self.until)
    }

    /// Whether it still holds then, in seconds since 1970.
    #[must_use]
    pub fn holds(self, now: i64) -> bool {
        i64::from(self.until) > now
    }
}

/// What a space of this name costs.
fn price(name: &str) -> i32 {
    let size = name.replace(PRICED_BY_SIZE, "");
    let size = size.split_once('x').and_then(|(width, length)| {
        let (width, length): (i32, i32) = (width.parse().ok()?, length.parse().ok()?);
        Some(width.wrapping_mul(length).wrapping_mul(10))
    });
    size.unwrap_or(PRICE)
}

/// How many seconds it is since 1970.
pub(super) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// Who rents something, if it is a space.
fn lease_of(item: &Item) -> Option<Lease> {
    (item.definition.kind.nature == Nature::Space).then(|| Lease::read(&item.state))
}

/// Whether all of something would be in a space on these squares.
fn is_within(space: &FloorItem, squares: impl IntoIterator<Item = Position>) -> bool {
    let within: Vec<Position> = space.footprint().collect();
    squares.into_iter().all(|square| within.contains(&square))
}

impl<C: Client> Room<C> {
    /// The space in here that somebody rents.
    pub(super) fn space_of(&self, visit: VisitId) -> Option<&FloorItem> {
        let user = self.visitor(visit)?.profile.id;
        let now = now();
        self.ground.arrangement.floor_items().find(|item| {
            lease_of(&item.item).is_some_and(|lease| lease.tenant == user && lease.holds(now))
        })
    }

    /// Whether somebody who rents a space may put something there, that comes from there if it is in the room.
    pub(super) fn may_furnish(
        &self,
        visit: VisitId,
        space: &FloorItem,
        moving: &FloorItem,
        from: Option<&FloorItem>,
    ) -> bool {
        let is_theirs = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.profile.id == moving.item.owner.id);
        is_theirs
            && !moving.item.definition.kind.needs_rights
            && is_within(space, moving.footprint())
            && from.is_none_or(|from| is_within(space, from.footprint()))
    }

    /// Whether something is in a space that somebody rents, and so theirs to use.
    pub(super) fn is_in_space_of(&self, visit: VisitId, id: ItemId) -> bool {
        self.space_of(visit).is_some_and(|space| {
            let item = self.ground.arrangement.floor_item(id);
            item.is_some_and(|item| is_within(space, item.footprint()))
        })
    }

    /// Whether a space is not for somebody who steps onto it. They are not kept off it, but nothing comes of it.
    pub(super) fn is_let_to_others(&self, who: Who, item: &Item) -> bool {
        let Who::Visitor(visit) = who else {
            return false;
        };
        let Some(visitor) = self.visitor(visit) else {
            return false;
        };
        lease_of(item).is_some_and(|lease| {
            visitor.rights != Rights::Owner
                && !(lease.tenant == visitor.profile.id && lease.holds(now()))
        })
    }

    fn space(&self, id: ItemId) -> Option<Space> {
        let item = self.ground.arrangement.item(id)?;
        Some(Space {
            item: id,
            price: price(&item.definition.name),
            lease: lease_of(item)?,
        })
    }

    /// Somebody wants to know who rents a space, and what it costs.
    pub(super) fn ask_space(&self, visit: VisitId, id: ItemId) {
        if let (Some(_), Some(space)) = (self.visitor(visit), self.space(id)) {
            self.ledger.enter(Entry::SpaceAsked(visit, space));
        }
    }

    /// Somebody wants to rent a space.
    pub(super) fn want_space(&self, visit: VisitId, id: ItemId) {
        if let (Some(_), Some(space)) = (self.visitor(visit), self.space(id)) {
            self.ledger.enter(Entry::SpaceWanted(visit, space));
        }
    }

    /// Somebody has paid for a space, and rents it from now on.
    pub(super) fn let_space(&mut self, id: ItemId, lease: Lease) {
        if self.space(id).is_none() {
            // It was taken away meanwhile, which ends the rent.
            self.ledger.enter(Entry::Vacated(id, lease.tenant));
            return;
        }
        self.ground.arrangement.set_state(id, lease.state());
        self.save(id);
        self.show_anew(id);
    }

    /// Whoever has a space, or the room, ends its rent.
    pub(super) fn cancel_space(&mut self, visit: VisitId, id: ItemId) {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let may = self.visitor(visit).is_some_and(|visitor| {
            visitor.rights == Rights::Owner || visitor.profile.id == item.item.owner.id
        });
        if may && lease_of(&item.item).is_some() {
            self.vacate(id);
            self.ask_space(visit, id);
        }
    }

    /// Ends every rent whose time is over.
    pub(super) fn end_leases(&mut self) {
        let now = now();
        let spaces = self.ground.arrangement.floor_items();
        let over = spaces.filter(|item| {
            lease_of(&item.item).is_some_and(|lease| lease.tenant > 0 && !lease.holds(now))
        });
        let over: Vec<ItemId> = over.map(|item| item.item.id).collect();
        for id in over {
            self.vacate(id);
        }
    }

    /// Ends the rent of a space that stays where it is.
    fn vacate(&mut self, id: ItemId) {
        let Some(space) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        self.ground.arrangement.set_state(id, VACANT.to_owned());
        self.clear_space(&space);
        self.save(id);
        self.show_anew(id);
    }

    /// Whoever rented a space, by the state it was in, has back what they have in it.
    pub(super) fn clear_space(&mut self, space: &FloorItem) {
        let Some(tenant) = lease_of(&space.item).map(|lease| lease.tenant) else {
            return;
        };
        if tenant <= 0 {
            return;
        }
        let squares: Vec<Position> = space.footprint().collect();
        let items = self.ground.arrangement.floor_items();
        let theirs = items.filter(|item| {
            item.item.id != space.item.id
                && item.item.owner.id == tenant
                && item.z >= space.z
                && item.footprint().any(|square| squares.contains(&square))
        });
        let theirs: Vec<ItemId> = theirs.map(|item| item.item.id).collect();
        if !theirs.is_empty() {
            self.clear(|item| theirs.contains(&item.id));
        }
        self.ledger.enter(Entry::Vacated(space.item.id, tenant));
    }
}

#[cfg(test)]
mod tests {
    use super::{Lease, price};

    #[test]
    fn a_space_costs_what_its_name_says_it_measures() {
        assert_eq!(price("hblooza_spacerent6x5"), 300);
        for name in ["hblooza_spacerent", "space", "hblooza_spacerent6x5x4", "x"] {
            assert_eq!(price(name), 1337, "{name}");
        }
    }

    #[test]
    fn what_is_no_lease_is_that_of_nobody() {
        let lease = Lease::read("7:1000");
        assert_eq!((lease.tenant, lease.until), (7, 1000));
        assert!(lease.holds(999) && !lease.holds(1000));
        assert_eq!(lease.state(), "7:1000");
        for state in ["", "0", "7:", "7:1:2"] {
            assert_eq!(Lease::read(state), Lease::default(), "{state}");
        }
    }
}
