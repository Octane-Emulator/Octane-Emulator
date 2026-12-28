//! How often people may respect others and scratch pets in a day, and what they say of themselves.

pub mod packet;
pub mod records;
mod table;

use std::collections::BTreeSet;

use polaris_game::Stage;

use crate::house::Settings;
use crate::purse::Booked;

/// What furniture is a stage, unless the hotel says otherwise.
const STAGES: &str = "hs_circstage;hs_stage_black;hs_stage_blue;hs_stage_pink;hs_stage_long_black;\
                      hs_stage_long_blue;hs_stage_long_pink";

/// What people have again every day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Allowance {
    /// How often they may respect somebody.
    pub for_people: i32,
    /// How often they may scratch a pet.
    pub for_pets: i32,
    /// How often they may buy that back.
    pub replenishes: i32,
}

/// What is settled about respect.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RespectCare {
    /// What people have again every day.
    pub daily: Allowance,
    /// How many seconds a day lasts, as far as that goes.
    pub every: i64,
    /// How many duckets it takes to buy respects back.
    pub costs: i32,
    /// What makes a room one for shows, if any does.
    pub stage: Option<Stage>,
}

impl RespectCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let stage = settings
            .flag("hotel.talent.show.enabled", false)
            .then(|| Stage {
                names: stages(&settings.text("hotel.talent.show.stage.furni", STAGES)),
                audience: settings.number("hotel.talent.show.min.audience", 5),
            });
        Self {
            daily: Allowance {
                for_people: settings.number("hotel.daily.respect", 0),
                for_pets: settings.number("hotel.daily.respect.pets", 0),
                replenishes: settings.number("hotel.daily.respect.replenishes", 1),
            },
            every: settings.number("hotel.refill.daily", 0),
            costs: settings.number("respect.replenish_cost_duckets", 50),
            stage,
        }
    }
}

/// The names in a list of what is a stage.
#[must_use]
pub fn stages(list: &str) -> BTreeSet<String> {
    list.split([';', ','])
        .map(|name| crate::navigator::trim(name).to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Whether people do this, by the client's number for it.
#[must_use]
pub const fn is_action(action: i32) -> bool {
    matches!(action, 0..=7 | 67)
}

/// Whether only the club does.
#[must_use]
pub const fn is_action_of_club(action: i32) -> bool {
    matches!(action, 2 | 3 | 4 | 6 | 67)
}

/// Whether people dance this, by the client's number for it. Zero is to stop.
#[must_use]
pub const fn is_dance(dance: i32) -> bool {
    matches!(dance, 0..=4)
}

/// Whether only the club does.
#[must_use]
pub const fn is_dance_of_club(dance: i32) -> bool {
    matches!(dance, 2..=4)
}

/// The highest number there is of a sign.
pub const LAST_SIGN: u8 = 17;

/// When everybody last had their day's worth again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refilled {
    /// In seconds since 1970.
    pub at: i64,
    /// It was just now.
    pub is_new: bool,
}

/// What somebody paid to have their respects back. They paid nothing if it costs nothing.
pub type Replenished = Option<Booked>;

/// Splits what somebody says of themselves as the reference implementation does.
pub(crate) fn tags_of(tags: &str) -> Vec<String> {
    if tags.is_empty() {
        return vec![String::new()];
    }
    crate::room::table::tags_of(tags)
}
