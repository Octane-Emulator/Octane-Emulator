//! The badges that people have, and which of them they wear.
//!
//! What they are drawn like is the crate `badge`; how they are earned is with achievements, the shop and whatever else
//! gives them.

pub mod packet;
pub mod records;
mod table;

use std::collections::{BTreeMap, HashSet};

use crate::achievement::Worn;

/// At how many places somebody can wear a badge.
pub const PLACES: i32 = 5;

/// A badge that somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insignia {
    /// The number it has as theirs.
    pub id: i32,
    /// Its code.
    pub code: String,
    /// Where they wear it, from 1 up, or 0.
    pub slot: i32,
    /// How many people have it.
    pub owners: i32,
}

/// What comes of somebody choosing which badges they wear.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// What they wear now, in the order they have chosen it.
    pub worn: Vec<Worn>,
    /// Whether they did not wear one of these before.
    pub is_new: bool,
}

/// Has somebody wear these of their badges at these places, and none of the others.
pub fn wear(badges: &mut [Insignia], choice: &[(i32, String)]) -> Outcome {
    let worn = badges.iter().filter(|badge| badge.slot != 0);
    let before: HashSet<String> = worn.map(|badge| badge.code.clone()).collect();
    let mut outcome = Outcome::default();
    let mut places: BTreeMap<usize, i32> = BTreeMap::new();
    for (slot, code) in choice {
        let code = code.to_lowercase();
        let mut own = badges.iter().enumerate();
        let Some((at, badge)) = own.find(|(_, badge)| badge.code.to_lowercase() == code) else {
            continue;
        };
        if places.contains_key(&at) || places.values().any(|other| other == slot) {
            continue;
        }
        places.insert(at, *slot);
        outcome.is_new |= !before.contains(&badge.code);
        outcome.worn.push(Worn {
            slot: *slot,
            code: badge.code.clone(),
            owners: badge.owners,
        });
    }
    for (at, badge) in badges.iter_mut().enumerate() {
        badge.slot = places.get(&at).copied().unwrap_or(0);
    }
    outcome
}
