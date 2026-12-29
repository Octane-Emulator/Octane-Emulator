//! The one form in which many boxes of the newer sort are written down. It has a place for whatever any of them could have.

use polaris_game::furniture::wired::{FurniSource, UserSource};
use serde::{Deserialize, Serialize};

use super::link::those_there;

/// The text of such a box.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct OfficialText {
    #[serde(deserialize_with = "those_there")]
    pub(super) item_ids: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    pub(super) item_ids2: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    pub(super) int_params: Vec<i32>,
    pub(super) text: String,
    #[serde(deserialize_with = "those_there")]
    pub(super) furni_sources: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    pub(super) user_sources: Vec<i32>,
    pub(super) variable_id: String,
    pub(super) quantifier: i32,
    pub(super) delay: i32,
}

impl OfficialText {
    /// One of its numbers, or what it is where it is not there.
    pub(super) fn number(&self, index: usize, otherwise: i32) -> i32 {
        self.int_params.get(index).copied().unwrap_or(otherwise)
    }

    /// Where the furniture of one lot comes from.
    pub(super) fn furni(&self, lot: usize, otherwise: FurniSource) -> FurniSource {
        let source = self.furni_sources.get(lot);
        source.map_or(otherwise, |&source| {
            FurniSource::of(source).unwrap_or_default()
        })
    }

    /// Where the people of one lot come from, which is whoever set the box off unless it says otherwise.
    pub(super) fn users(&self, lot: usize) -> UserSource {
        let source = self.user_sources.get(lot).copied();
        source.and_then(UserSource::of).unwrap_or_default()
    }
}
