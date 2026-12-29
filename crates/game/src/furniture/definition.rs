//! One piece of furniture in the catalogue, of which people own copies.

use super::facing::Drawing;
use super::kind::{Kind, Nature};
use super::service::Service;
use super::wired::{BoxKind, ExtraKind};

/// What the box is called that lets programs in.
const WEB_BOX: &str = "wf_xtra_var_web_api";

/// Where a piece of furniture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mount {
    /// On the floor.
    Floor,
    /// On a wall.
    Wall,
}

/// One piece of furniture in the catalogue.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says one thing the piece allows, and they come in every combination"
)]
pub struct Definition {
    /// Its number in the catalogue.
    pub id: i32,
    /// Its number in the client's own data, by which it finds the drawing.
    pub sprite: i32,
    /// What it is called, which is never shown.
    pub name: String,
    /// What people call it, if there is anything else.
    pub title: String,
    /// Where it goes.
    pub mount: Mount,
    /// How many squares it takes across, unless it is turned.
    pub width: u16,
    /// How many squares it takes down, unless it is turned.
    pub length: u16,
    /// How high it is.
    pub height: f64,
    /// How high it is in each of its states, for a piece whose kind has several heights.
    pub heights: Vec<f64>,
    /// Whether something may be put on top of it.
    pub allows_stacking: bool,
    /// Whether it may be walked on.
    pub allows_walking: bool,
    /// Whether it may be sat on.
    pub allows_sitting: bool,
    /// Whether it may be lain on.
    pub allows_lying: bool,
    /// Whether it is there to be out of sight, which some rooms want to see it be.
    pub is_invisible: bool,
    /// How many states it has.
    pub states: i32,
    /// How it behaves.
    pub kind: Kind,
    /// What it does for whoever uses it or stands on it.
    pub service: Service,
    /// Which ways it is drawn facing.
    pub drawing: Drawing,
}

/// What the box is called that the recycler gives.
pub const RECYCLER_BOX: &str = "ecotron_box";
/// What the newer one is called.
pub const MYSTERY_BOX: &str = "matic_box";

impl Definition {
    /// Whether it is the box that lets programs into the room of whoever has it, which nobody can give away.
    #[must_use]
    pub fn is_web_box(&self) -> bool {
        let is_one = self.kind.nature == Nature::Wired(Some(BoxKind::Extra(ExtraKind::WebApi)));
        is_one || self.name.eq_ignore_ascii_case(WEB_BOX)
    }

    /// Whether it is a box of the recycler, of which something comes when somebody opens it.
    #[must_use]
    pub fn is_recycler_box(&self) -> bool {
        self.name == RECYCLER_BOX || self.name == MYSTERY_BOX
    }

    /// How many emeralds it stands for, or 0 when it is no furniture that does: its name says so.
    #[must_use]
    pub fn emeralds(&self) -> i32 {
        let Some(rest) = self.name.strip_prefix("nft_emerald") else {
            return 0;
        };
        match rest {
            "_emerhand" => 15_000,
            "_eggmerald" => 2000,
            _ => {
                let digits = rest.trim_start_matches(|sign: char| !sign.is_ascii_digit());
                let digits = digits.rsplit(|sign: char| !sign.is_ascii_digit()).next();
                let digits = digits.filter(|digits| digits.len() <= 9);
                digits.and_then(|digits| digits.parse().ok()).unwrap_or(0)
            }
        }
    }

    /// What people read for it.
    #[must_use]
    pub fn title(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.name
        } else {
            &self.title
        }
    }

    /// Whether people can sit or lie on it.
    #[must_use]
    pub const fn is_for_rest(&self) -> bool {
        self.allows_sitting || self.allows_lying
    }

    /// Whether people can be on top of it in some way.
    #[must_use]
    pub const fn holds_people(&self) -> bool {
        self.allows_walking || self.allows_sitting || self.allows_lying
    }
}
