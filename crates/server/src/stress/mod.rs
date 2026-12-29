//! Filling a room with more than people would ever put in it, to see how it does.
//!
//! A program asks for it over [RCON](crate::rcon), where the hotel's settings allow it. It says how much of what, or
//! names a [profile](Profile), and is told how the room does as often as it asks. The room fills and empties itself; see
//! [`polaris_game::Stress`].

use polaris_game::{LoadFigures, LoadPhase, Scenario};
use serde::Serialize;

use crate::house::Settings;

/// How much a room may be filled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StressLimits {
    /// How many bots.
    pub bots: u32,
    /// How much furniture that does nothing.
    pub items: u32,
    /// How many rollers.
    pub rollers: u32,
    /// How many triggers of wired.
    pub stacks: u32,
    /// How often wired is set off in a second.
    pub events: u32,
    /// How much of all of it.
    pub all: u32,
    /// How many things bots say in a second.
    pub lines: u32,
    /// For how many seconds.
    pub seconds: u32,
}

impl StressLimits {
    /// What these say, or nothing where no program may have rooms filled.
    #[must_use]
    pub fn read(settings: &Settings) -> Option<Self> {
        let most = |name: &str, otherwise: u32| {
            let most: i32 = settings.number(name, 0);
            u32::try_from(most)
                .ok()
                .filter(|&most| most > 0)
                .unwrap_or(otherwise)
        };
        settings.flag("stress.enabled", false).then(|| Self {
            bots: most("stress.max_bots", 5000),
            items: most("stress.max_items", 100_000),
            rollers: most("stress.max_rollers", 50_000),
            stacks: most("stress.max_wired_stacks", 50_000),
            events: most("stress.max_wired_events_per_second", 100),
            all: most("stress.max_total_entities", 200_000),
            lines: most("stress.max_chat_per_second", 10_000),
            seconds: most("stress.max_duration_seconds", 3600),
        })
    }

    /// Whether a room may be filled like this, and if not why.
    ///
    /// # Errors
    ///
    /// What to say to whoever has asked for it.
    pub fn admit(&self, scenario: &Scenario) -> Result<(), String> {
        let ranges = [
            ("bots", scenario.bots, self.bots),
            ("items", scenario.items, self.items),
            ("rollers", scenario.rollers, self.rollers),
            ("wired stacks", scenario.stacks, self.stacks),
            ("wired event rate", scenario.events, self.events),
            ("chat rate", scenario.lines, self.lines),
            ("duration", scenario.seconds, self.seconds),
        ];
        if let Some((name, _, most)) = ranges.iter().find(|(_, asked, most)| asked > most) {
            return Err(format!("{name} must be between 0 and {most}"));
        }
        let all = [
            scenario.bots,
            scenario.items,
            scenario.rollers,
            scenario.stacks,
        ];
        let all: u64 = all.into_iter().map(u64::from).sum();
        let why = if all > u64::from(self.all) {
            let most = self.all;
            return Err(format!(
                "total primary entities must be between 0 and {most}"
            ));
        } else if scenario.lines > 0 && scenario.bots == 0 {
            "chat requires at least one bot"
        } else if scenario.events > 0 && scenario.stacks == 0 {
            "wired events require at least one wired stack"
        } else if all == 0 {
            "scenario must contain at least one workload"
        } else {
            return Ok(());
        };
        Err(why.to_owned())
    }
}

/// How much there is of everything, by a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// As much as in a room that is well visited.
    Small,
    /// More than that.
    Medium,
    /// More than there ever is.
    Large,
}

impl Profile {
    /// The one with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match crate::navigator::trim(name).to_uppercase().as_str() {
            "SMALL" => Some(Self::Small),
            "MEDIUM" => Some(Self::Medium),
            "LARGE" => Some(Self::Large),
            _ => None,
        }
    }

    /// The same with as much as belongs to it.
    #[must_use]
    pub const fn fill(self, scenario: Scenario) -> Scenario {
        let [bots, items, rollers, stacks, events, lines, seconds] = match self {
            Self::Small => [25, 500, 25, 25, 5, 20, 60],
            Self::Medium => [100, 2500, 100, 100, 20, 100, 120],
            Self::Large => [300, 10_000, 500, 500, 50, 300, 180],
        };
        Scenario {
            bots,
            items,
            rollers,
            stacks,
            events,
            lines,
            seconds,
            ..scenario
        }
    }
}

/// How a room does, as a program is told.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report<'a> {
    run_id: &'a str,
    state: &'static str,
    room_id: i32,
    room_name: &'a str,
    requested_bots: u32,
    requested_items: u32,
    requested_rollers: u32,
    requested_wired_stacks: u32,
    active_bots: u32,
    active_items: u32,
    active_rollers: u32,
    active_wired_stacks: u32,
    chat_per_second: u32,
    messages_sent: u64,
    wired_events_per_second: u32,
    wired_events_fired: u64,
    wired_effects_executed: u64,
    started_at_epoch_ms: i64,
    elapsed_seconds: u64,
    duration_seconds: u32,
    room_cycle_ms: f64,
    memory_used_mb: u64,
    memory_usage_percent: f64,
    error: &'a str,
}

/// What a program knows a room by that it has filled.
#[derive(Debug)]
pub struct Told<'a> {
    /// What this goes by.
    pub id: &'a str,
    /// What the room is called.
    pub room: &'a str,
    /// When it was asked for, in thousandths of a second since 1970.
    pub began: i64,
    /// How many bytes of memory the hotel takes, and how many there are.
    pub memory: (u64, u64),
}

impl<'a> Report<'a> {
    /// All there is to say.
    #[must_use]
    pub fn new(told: &Told<'a>, asked: &Scenario, figures: &'a LoadFigures) -> Self {
        let (used, there_is) = told.memory;
        Self {
            run_id: told.id,
            state: match figures.phase {
                LoadPhase::Starting => "STARTING",
                LoadPhase::Active => "ACTIVE",
                LoadPhase::Stopping => "STOPPING",
                LoadPhase::Completed => "COMPLETED",
                LoadPhase::Failed => "FAILED",
            },
            room_id: asked.room,
            room_name: told.room,
            requested_bots: asked.bots,
            requested_items: asked.items,
            requested_rollers: asked.rollers,
            requested_wired_stacks: asked.stacks,
            active_bots: figures.bots,
            active_items: figures.items,
            active_rollers: figures.rollers,
            active_wired_stacks: figures.stacks,
            chat_per_second: asked.lines,
            messages_sent: figures.lines,
            wired_events_per_second: asked.events,
            wired_events_fired: figures.events,
            wired_effects_executed: figures.effects,
            started_at_epoch_ms: told.began,
            elapsed_seconds: figures.lasts.div_euclid(1000),
            duration_seconds: asked.seconds,
            room_cycle_ms: figures.cycle,
            memory_used_mb: used.div_euclid(1024 * 1024),
            memory_usage_percent: crate::gauges::percent(used, there_is),
            error: &figures.error,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use polaris_game::Scenario;

    use super::{Profile, StressLimits};
    use crate::house::Settings;

    fn limits(more: &[(&str, &str)]) -> Option<StressLimits> {
        let settings = more
            .iter()
            .map(|&(name, text)| (name.to_owned(), text.to_owned()));
        let settings = Settings::new(settings.collect());
        StressLimits::read(&settings)
    }

    #[test]
    fn no_room_is_filled_unless_a_hotel_says_so() {
        assert_eq!(limits(&[]), None);
        let on = limits(&[("stress.enabled", "1"), ("stress.max_bots", "-1")]).unwrap();
        assert_eq!((on.bots, on.all), (5000, 200_000));
    }

    #[test]
    fn what_does_not_go_together_is_refused_in_the_emulator_s_words() {
        let limits = limits(&[("stress.enabled", "1"), ("stress.max_total_entities", "50")]);
        let limits = limits.unwrap();
        let some = Scenario {
            room: 1,
            bots: 1,
            ..Scenario::default()
        };
        let said = |scenario: Scenario| limits.admit(&scenario).err().unwrap_or_default();
        assert_eq!(said(some), "");
        for (scenario, why) in [
            (
                Scenario { bots: 5001, ..some },
                "bots must be between 0 and 5000",
            ),
            (
                Scenario {
                    stacks: 50_001,
                    ..some
                },
                "wired stacks must be between 0 and 50000",
            ),
            (
                Scenario {
                    events: 101,
                    ..some
                },
                "wired event rate must be between 0 and 100",
            ),
            (
                Scenario {
                    seconds: 3601,
                    ..some
                },
                "duration must be between 0 and 3600",
            ),
            (
                Scenario { items: 50, ..some },
                "total primary entities must be between 0 and 50",
            ),
            (
                Scenario {
                    bots: 0,
                    lines: 1,
                    ..some
                },
                "chat requires at least one bot",
            ),
            (
                Scenario { events: 1, ..some },
                "wired events require at least one wired stack",
            ),
            (
                Scenario { bots: 0, ..some },
                "scenario must contain at least one workload",
            ),
        ] {
            assert_eq!(said(scenario), why);
        }
    }

    #[test]
    fn a_profile_has_a_name_however_it_is_written() {
        assert_eq!(Profile::named(" Large "), Some(Profile::Large));
        assert_eq!(Profile::named("huge"), None);
        let small = Profile::Small.fill(Scenario::default());
        assert_eq!((small.bots, small.items, small.seconds), (25, 500, 60));
    }
}
