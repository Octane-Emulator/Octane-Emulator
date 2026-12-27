//! Giving furniture another colour that comes in any of several.

use super::Room;
use super::visitor::{Client, VisitId};
use crate::furniture::details::Details;
use crate::furniture::{Item, ItemId, Shown, packet};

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

/// Whether something comes in colours.
fn is_colourable(item: &Item) -> bool {
    item.definition.kind.shown == Shown::Details(Details::Colour)
}

impl<C: Client> Room<C> {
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
        for &item in &changed {
            self.ground.arrangement.set_colour(item, colour);
            self.save(item);
        }
        self.tell(packet::recoloured(&changed, colour));
        if changed.len() > 1
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.colours_at = now.saturating_add(PAUSE);
        }
        Ok(())
    }
}
