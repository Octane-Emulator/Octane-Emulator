//! How a room lets its units walk.

use crate::floor::{Position, Tile, TileState};

/// How a room lets a unit walk.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, from the hotel's configuration or the room's; folding \
              them into one value would hide which is which"
)]
pub struct Rules {
    /// How far a unit may climb in one step, and how far it may fall when falling is not allowed.
    pub max_step_height: f64,
    /// Whether a unit may step down further than it may climb.
    pub allow_falling: bool,
    /// Whether a unit may step diagonally at all.
    pub diagonals: bool,
    /// Whether a diagonal may pass between two squares that are both unwalkable.
    pub retro_diagonals: bool,
    /// Where the door is; see [`DOOR_THRESHOLD`](super::search::DOOR_THRESHOLD).
    pub door: Option<Position>,
    /// Whether units pass through each other in this room, and may share a square.
    pub allow_walkthrough: bool,
    /// Whether a unit sent to a square somebody stands on walks to the square beside it, rather
    /// than nowhere.
    pub approach_occupied: bool,
}

impl Default for Rules {
    /// The reference implementation's own defaults, for a room with no door to speak of.
    fn default() -> Self {
        Self {
            max_step_height: 1.5,
            allow_falling: true,
            diagonals: true,
            retro_diagonals: false,
            door: None,
            allow_walkthrough: false,
            approach_occupied: true,
        }
    }
}

impl Rules {
    /// Whether the difference in height between two squares can be taken in one step.
    ///
    /// Only a climb onto open floor is limited; a seat has a limit of its own.
    pub(crate) fn allow_rise(&self, from: &Tile, to: &Tile) -> bool {
        let rise = to.stack_height() - from.stack_height();
        let too_far_down = !self.allow_falling && rise < -self.max_step_height;
        let too_far_up = to.state() == TileState::Open && rise > self.max_step_height;

        !too_far_down && !too_far_up
    }
}
