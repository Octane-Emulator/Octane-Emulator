//! What conditions ask about furniture: how far away it is, how high, how much one sees of it, and which state it is in.

use super::moves::is_as_high;
use super::stack::Scene;
use crate::floor::{Direction, Position};
use crate::furniture::wired::{
    Comparison, Order, Picks, PlaceCheck, Quantifier, Radius, UserSource, hundredths,
};
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::visitor::Client;

/// How far two squares are from each other, from the middle of one to that of the other.
fn distance(one: Position, other: Position) -> f64 {
    let (x, y) = (one.x.abs_diff(other.x), one.y.abs_diff(other.y));
    let (x, y) = (f64::from(x), f64::from(y));
    (x * x + y * y).sqrt()
}

/// Whether something is that near, or that far away. "The same" is said on the form of what is no further away.
fn is_within(distance: f64, comparison: Comparison, radius: Radius) -> bool {
    match comparison {
        Comparison::Less => distance < radius.squares(),
        Comparison::Equal => distance <= radius.squares(),
        Comparison::Greater => distance > radius.squares(),
    }
}

impl<C: Client> Room<C> {
    /// Whether something is so of furniture, or the opposite if that is wanted. The opposite of some of it is asked of each
    /// piece, and that of none comes out as it does either way.
    pub(super) fn is_so_of_furniture(
        &self,
        check: &PlaceCheck,
        scene: &Scene,
        wants: bool,
    ) -> bool {
        match check {
            PlaceCheck::Near {
                picks,
                comparison,
                radius,
                quantifier,
            } => {
                let Some(origin) = self.square_of(scene.trigger) else {
                    return !wants;
                };
                let furniture = self.furniture_for(picks, scene);
                quantifier.holds(furniture, |id| {
                    // What hangs on a wall is on the first square there is, as far as this is concerned.
                    let at = self.square_of(id).unwrap_or(Position::new(0, 0));
                    is_within(distance(origin, at), *comparison, *radius) == wants
                })
            }
            PlaceCheck::Level { picks, quantifier } => {
                self.is_level(picks, *quantifier, scene, wants)
            }
            PlaceCheck::High {
                picks,
                comparison,
                hundredths: height,
                quantifier,
            } => {
                let furniture = self.furniture_for(picks, scene);
                let is_so = |id| comparison.is_met(hundredths(self.height_of(id)).cmp(height));
                quantifier.holds(furniture, is_so) == wants
            }
            PlaceCheck::Seen {
                picks,
                order,
                opacity,
            } => self.is_so_visible(picks, *order, *opacity, scene, wants),
            PlaceCheck::Beside { items, state } => {
                self.is_beside(scene.trigger, items, state) == wants
            }
            PlaceCheck::Under {
                picks,
                users,
                quantifier,
                state,
            } => self.are_on_some_in_state(picks, (*users, *quantifier), state, scene) == wants,
        }
    }

    /// The square something stands on.
    fn square_of(&self, id: ItemId) -> Option<Position> {
        let piece = self.ground.arrangement.floor_item(id);
        piece.map(|piece| piece.position)
    }

    /// How high something is. What hangs on a wall is on the floor for all this knows.
    fn height_of(&self, id: ItemId) -> f64 {
        let piece = self.ground.arrangement.floor_item(id);
        piece.map_or(0.0, |piece| piece.z)
    }

    /// Whether all pieces are as high as each other, or any two of them. One by itself is as high as all there is, but not as
    /// any other, and there have to be two for the opposite.
    fn is_level(&self, picks: &Picks, of: Quantifier, scene: &Scene, wants: bool) -> bool {
        let furniture = self.furniture_for(picks, scene);
        if furniture.is_empty() || (!wants && furniture.len() < 2) {
            return false;
        }
        let mut heights: Vec<f64> = furniture.iter().map(|&id| self.height_of(id)).collect();
        heights.sort_by(f64::total_cmp);
        let mut pairs = heights
            .windows(2)
            .map(|pair| matches!(pair, &[one, other] if is_as_high(one, other)));
        let is_so = match of {
            Quantifier::All => pairs.all(|is_same| is_same),
            Quantifier::Any => pairs.any(|is_same| is_same),
        };
        is_so == wants
    }

    /// Whether whoever set the trigger off sees so much of furniture. It has to be so of all of it, and of some at least.
    fn is_so_visible(
        &self,
        picks: &Picks,
        order: Order,
        opacity: u8,
        scene: &Scene,
        wants: bool,
    ) -> bool {
        let viewer = self.visitors_for(UserSource::Trigger, scene).pop();
        let furniture = self.furniture_for(picks, scene);
        let is_so = |&id: &ItemId| {
            let seen = self.wired.opacity(viewer, id);
            order.holds(seen.into(), opacity.into()) == wants
        };
        !furniture.is_empty() && furniture.iter().all(is_so)
    }

    /// Whether anything on the squares around a trigger is in a state, or anything like some of these pieces if any of them
    /// is there.
    fn is_beside(&self, trigger: ItemId, items: &[ItemId], state: &str) -> bool {
        let Some(at) = self.square_of(trigger) else {
            return false;
        };
        let arrangement = &self.ground.arrangement;
        let sorts = items.iter().filter_map(|&id| arrangement.item(id));
        let sorts: Vec<i32> = sorts.map(|item| item.definition.id).collect();
        let is_one = |piece: &FloorItem| {
            let item = &piece.item;
            item.id != trigger
                && item.state == state
                && (sorts.is_empty() || sorts.contains(&item.definition.id))
        };
        let around = Direction::ALL.into_iter();
        let mut around = around.filter_map(|way| self.ground.layout.step(at, way, 0));
        around.any(|square| arrangement.at(square).any(is_one))
    }

    /// Whether people are on furniture that is in a state.
    fn are_on_some_in_state(
        &self,
        picks: &Picks,
        (users, of): (UserSource, Quantifier),
        state: &str,
        scene: &Scene,
    ) -> bool {
        let people = self.whereabouts(users, scene);
        if people.is_empty() {
            return of == Quantifier::All;
        }
        let arrangement = &self.ground.arrangement;
        let mut furniture = self.furniture_for(picks, scene);
        furniture.retain(|&id| {
            let item = arrangement.item(id);
            state.is_empty() || item.is_some_and(|item| item.state == state)
        });
        !furniture.is_empty() && of.holds(people, |at| self.is_any_at(at, &furniture))
    }
}

#[cfg(test)]
mod tests {
    use super::{distance, is_within};
    use crate::floor::Position;
    use crate::furniture::wired::{Comparison, Radius};

    #[test]
    fn how_far_something_is_goes_by_the_middle_of_its_square() {
        let far = distance(Position::new(4, 1), Position::new(1, 5));
        let is = |comparison, radius| is_within(far, comparison, Radius::typed(radius));
        assert!(is(Comparison::Equal, "5"), "no further than that");
        assert!(is(Comparison::Equal, "9"));
        assert!(!is(Comparison::Equal, "4.99"));
        assert!(!is(Comparison::Less, "5"));
        assert!(is(Comparison::Greater, "4.99"));
    }
}
