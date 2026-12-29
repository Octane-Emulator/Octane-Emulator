//! What boxes are set to that have to do with the [windows](crate::furniture::window) of a room.

use super::setup::Quantifier;
use super::source::{FurniSource, Picks, UserSource};
use crate::furniture::{Arrangement, ItemId};

/// An effect that opens windows for people, or closes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowDeed {
    /// Whether it opens them.
    pub opens: bool,
    /// The furniture that has them.
    pub picks: Picks,
    /// The people. Bots and pets have no windows.
    pub users: UserSource,
    /// Whether one that opens one closes what is in its place first, or one that closes one closes all of its group.
    pub reaches_group: bool,
}

impl WindowDeed {
    pub(super) const fn fresh(opens: bool) -> Self {
        Self {
            opens,
            picks: windows_of(Vec::new()),
            users: UserSource::Trigger,
            reaches_group: false,
        }
    }
}

/// A condition that asks whether people have windows open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowCheck {
    /// The furniture that has them.
    pub picks: Picks,
    /// The people.
    pub users: UserSource,
    /// Whether another of the same group will do.
    pub by_group: bool,
    /// Whether all of them have to.
    pub quantifier: Quantifier,
}

/// What a trigger waits for that somebody does in windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answers {
    /// The furniture that has them.
    pub picks: Picks,
    /// What they do, by the names of that.
    pub inputs: Vec<String>,
}

/// Why a box about windows could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFault {
    /// Nothing was picked for it, or something that has no window.
    NoWindow,
    /// There is nothing like that to be done in any window here.
    Inputs,
    /// It cannot wait for less than half a second.
    Delay,
}

impl WindowFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NoWindow => "wiredfurni.error.require_ui_furniture",
            Self::Inputs => "wiredfurni.error.ui.inputs_invalid",
            Self::Delay => "Delay too long",
        }
    }
}

/// The furniture whose windows a box is about, which is always what was picked for it.
#[must_use]
pub const fn windows_of(items: Vec<ItemId>) -> Picks {
    Picks {
        source: FurniSource::Picked,
        items,
    }
}

impl Answers {
    /// How many there can be on one trigger.
    pub const MOST: usize = 10;
}

/// Everything that can be done in the windows of a room, by the numbers of the furniture that has them, each once.
pub(super) fn offered(arrangement: &Arrangement) -> Vec<String> {
    let windows = arrangement.floor_items();
    let mut windows: Vec<_> = windows
        .filter_map(|item| Some((item.item.id, item.item.window()?)))
        .collect();
    windows.sort_by_key(|&(id, _)| id);
    let mut offered = Vec::new();
    for input in windows.iter().flat_map(|(_, window)| window.inputs()) {
        if !offered.contains(&input) {
            offered.push(input);
        }
    }
    offered
}
