//! The variables that are there by themselves: what there is to know of people, furniture, the room and the
//! time, and of what set a stack off.
//!
//! They are not kept anywhere. Whoever asks is told what is so [now](Room::fact), and changing one
//! [does](setting) what it says, such as moving a piece of furniture. What they are called and what can be
//! done with them is in `furniture::wired::variable::built_in`.
//!
//! What this hotel has no such thing for yet, such as trades between two people, nobody and nothing has.

mod dealing;
mod furniture;
mod occasion;
mod people;
mod room;
pub(super) mod setting;

use occasion::fact_of_occasion;

use super::Keeper;
use super::reading::Target;
use crate::floor::Position;
use crate::furniture::wired::is_marked;
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;

/// Whether somebody has rights in the room.
pub(super) const RIGHTS: &str = "@has_rights";
/// Whether furniture lets others through.
pub(super) const MOVES_FREELY: &str = "@can_move_freely";

/// A height in hundredths, to the nearest and up from half way.
fn rounded(height: f64) -> i32 {
    let hundredths = (height * 100.0 + 0.5).floor();
    format!("{hundredths:.0}").parse().unwrap_or_default()
}

/// Both numbers of a square in one.
fn packed(square: Position) -> i32 {
    let low = |number: u16| i32::from(number & 0xFF);
    (low(square.x) << 8) | low(square.y)
}

impl<C: Client> Room<C> {
    /// The number of something that is there by itself, if there is any saying.
    ///
    /// There are numbers for some that nothing [has](Self::has_fact): whoever is not in the club is in it zero
    /// times.
    pub(super) fn fact(&self, of: Target, name: &str, scene: &Scene) -> Option<i64> {
        match of {
            Target::Occasion if is_marked(name) => self.marked_number(name, scene),
            Target::Occasion => fact_of_occasion(name, scene),
            Target::Lasting(keeper) => self.lasting_fact(keeper, name).map(i64::from),
        }
    }

    /// The same of what is there for longer than an occasion.
    pub(super) fn lasting_fact(&self, keeper: Keeper, name: &str) -> Option<i32> {
        match keeper {
            Keeper::Room => self.fact_of_room(name),
            Keeper::Piece(id) => self.fact_of_piece(id, name),
            Keeper::Somebody(_) => self.fact_of_somebody(self.who_is(keeper)?, name),
        }
    }

    /// Whether something has a variable that is there by itself.
    pub(super) fn has_fact(&self, of: Target, name: &str, scene: &Scene) -> bool {
        match of {
            Target::Occasion => self.fact(of, name, scene).is_some(),
            Target::Lasting(Keeper::Room) => self.fact_of_room(name).is_some(),
            Target::Lasting(Keeper::Piece(id)) => self.has_piece_fact(id, name),
            Target::Lasting(keeper @ Keeper::Somebody(_)) => {
                let who = self.who_is(keeper);
                who.is_some_and(|who| self.has_somebody_fact(who, name))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{packed, rounded};
    use crate::floor::Position;

    #[test]
    fn heights_are_rounded_up_from_half_way() {
        assert_eq!(rounded(1.0), 100);
        assert_eq!(rounded(0.004), 0);
        assert_eq!(rounded(0.125), 13);
        assert_eq!(rounded(-0.5), -50);
    }

    #[test]
    fn a_square_fits_in_one_number() {
        assert_eq!(packed(Position::new(3, 7)), 775);
    }
}
