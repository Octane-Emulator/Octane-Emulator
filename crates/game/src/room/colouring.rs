//! Giving furniture another colour that comes in any of several.

use super::Room;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use crate::furniture::details::Details;
use crate::furniture::{Item, ItemId, Shown, distance, packet};

/// How many things somebody gives another colour at once, at most.
const AT_ONCE: usize = 500;

/// How many pulses go by after somebody has given more than one another colour, until they may again: two seconds.
const PAUSE: u64 = 40;

/// What somebody gives another colour, besides what they have clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Nothing.
    One,
    /// What is of the same colour.
    SameColour,
    /// Every other of its kind.
    SameKind,
    /// Every other of its kind that is of the same colour.
    SameOfBoth,
}

impl Reach {
    /// What a client means by a number. One nobody knows is nothing else.
    #[must_use]
    pub const fn from_wire(number: i32) -> Self {
        match number {
            1 => Self::SameColour,
            2 => Self::SameKind,
            3 => Self::SameOfBoth,
            _ => Self::One,
        }
    }

    fn holds(self, clicked: &Item, other: &Item) -> bool {
        let is_same_colour = clicked.colour == other.colour;
        let is_same_kind = clicked.definition.id == other.definition.id;
        match self {
            Self::One => false,
            Self::SameColour => is_same_colour,
            Self::SameKind => is_same_kind,
            Self::SameOfBoth => is_same_colour && is_same_kind,
        }
    }
}

/// How many things wired gives another colour in a second, at most.
const BY_WIRED: u32 = 100;

/// How many pulses that is.
const SECOND: u64 = 20;

/// The colour of what comes in several and has been given none.
const WHITE: [u8; 3] = [255; 3];

/// Whether something comes in colours.
fn is_colourable(item: &Item) -> bool {
    item.definition.kind.shown == Shown::Details(Details::Colour)
}

/// How much wired has given another colour in the second that began with a pulse.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Paint {
    began: Option<u64>,
    used: u32,
}

impl Paint {
    /// Whether there is any left now, and uses some of it if there is.
    fn is_left(&mut self, now: u64) -> bool {
        if self
            .began
            .is_none_or(|began| now.saturating_sub(began) >= SECOND)
        {
            *self = Self {
                began: Some(now),
                used: 0,
            };
        }
        let is_left = self.used < BY_WIRED;
        self.used += u32::from(is_left);
        is_left
    }
}

impl<C: Client> Room<C> {
    /// The colour something is seen in that comes in several.
    pub(super) fn colour_of(&self, item: &Item) -> Option<[u8; 3]> {
        if is_colourable(item) {
            return Some(item.colour.unwrap_or(WHITE));
        }
        self.settings.wired.hues.of(&item.definition)
    }

    /// Wired gives something on the floor the colour it comes in that is nearest to one, and says whether that is another.
    pub(super) fn paint(&mut self, id: ItemId, wanted: [u8; 3]) -> bool {
        let Some(item) = self
            .ground
            .arrangement
            .floor_item(id)
            .map(|piece| &piece.item)
        else {
            return false;
        };
        if !is_colourable(item) {
            return self.exchange(id, wanted);
        }
        let colours = item.definition.service.colours.iter();
        let nearest = colours.min_by_key(|&&colour| distance(colour, wanted));
        let Some(&colour) = nearest.filter(|&&nearest| item.colour != Some(nearest)) else {
            return false;
        };
        let now = self.wired.now();
        if !self.wired.paint.is_left(now) {
            return false;
        }
        self.show_colour(&[id], colour);
        true
    }

    /// Wired has something on loan become the piece like it whose colour is nearest to one, and says whether that is
    /// another.
    fn exchange(&mut self, id: ItemId, wanted: [u8; 3]) -> bool {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return false;
        };
        let to = self
            .settings
            .wired
            .hues
            .nearest(&item.item.definition, wanted);
        // A box may name it by the hotel's number alone.
        let id = item.item.id;
        let Some(to) = to.filter(|_| id.is_on_loan()) else {
            return false;
        };
        let gone = packet::box_removed(item);
        let now = self.wired.now();
        if !self.wired.paint.is_left(now) {
            return false;
        }
        let article = to.id;
        self.ground.arrangement.become_another(id, to);
        self.tell(gone);
        if let Some(item) = self.ground.arrangement.floor_item(id) {
            self.tell(packet::floor_item_added(item));
        }
        self.ledger.enter(Entry::Exchanged(id, article));
        true
    }

    /// Things have another colour from now on, which everybody sees.
    fn show_colour(&mut self, items: &[ItemId], colour: [u8; 3]) {
        for &item in items {
            self.ground.arrangement.set_colour(item, colour);
            self.save(item);
        }
        self.tell(packet::recoloured(items, colour));
    }

    /// Somebody gives something another colour, and maybe others like it.
    pub(super) fn recolour(&mut self, visit: VisitId, id: ItemId, reach: Reach, colour: [i32; 3]) {
        if let Err(why) = self.try_recolour(visit, id, reach, colour) {
            self.tell_one(visit, packet::not_recoloured(why));
        }
    }

    fn try_recolour(
        &mut self,
        visit: VisitId,
        id: ItemId,
        reach: Reach,
        colour: [i32; 3],
    ) -> Result<(), &'static str> {
        self.check_rights(visit).map_err(|_| "no_rights")?;
        let now = self.wired.now();
        let is_early = |until: u64| now < until;
        if self.visitor(visit).is_some_and(|v| is_early(v.colours_at)) {
            return Ok(());
        }
        let clicked = self.ground.arrangement.item(id).ok_or("not_found")?;
        if !is_colourable(clicked) {
            return Err("not_recolorable");
        }
        let [red, green, blue] = colour.map(|part| u8::try_from(part).ok());
        let (Some(red), Some(green), Some(blue)) = (red, green, blue) else {
            return Err("no_such_color");
        };
        let colour = [red, green, blue];
        let comes_in_it = |item: &Item| item.definition.service.colours.contains(&colour);
        if !comes_in_it(clicked) {
            return Err("no_such_color");
        }

        let floor = self.ground.arrangement.floor_items().map(|item| &item.item);
        let others = floor.filter(|item| {
            item.id != id && is_colourable(item) && reach.holds(clicked, item) && comes_in_it(item)
        });
        let all = std::iter::once(clicked).chain(others).take(AT_ONCE);
        let changed = all.filter(|item| item.colour != Some(colour));
        let changed: Vec<ItemId> = changed.map(|item| item.id).collect();
        if changed.is_empty() {
            return Ok(());
        }
        self.show_colour(&changed, colour);
        if changed.len() > 1
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.colours_at = now.saturating_add(PAUSE);
        }
        Ok(())
    }
}
