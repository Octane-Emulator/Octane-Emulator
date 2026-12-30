//! What the settings say of RCON.

use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::house::Settings;
use crate::reception::care::Secret;
use crate::stress::StressLimits;

/// A secret that is shorter than this is said to be easy to guess.
const SHORT: usize = 24;

/// The most of anything that is given at once, unless the settings say something else.
const MOST_GIVEN: i32 = 1_000_000;

/// How often one address may ask something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// How many times in each stretch of time.
    pub most: u32,
    /// How long such a stretch is.
    pub every: Duration,
    /// How long somebody waits for the next one rather than being refused.
    pub patience: Duration,
}

/// The most of each thing that is given at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Most {
    /// Achievement points.
    pub score: i32,
    /// Points on a reward track.
    pub track_points: i32,
    /// Turns at the wheel of fortune.
    pub spins: i32,
    /// Tokens for the marketplace.
    pub tokens: i32,
    /// How much is done for an achievement.
    pub progress: i32,
    /// The highest rank that is given for a while.
    pub temporary_rank: i32,
    /// How many seconds in a club.
    pub club: i32,
    /// Copies of furniture.
    pub furniture: i32,
}

/// What a website may have people type, by the permissions that takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typing {
    /// How long a line may be.
    pub longest: usize,
    /// What it may not, unless `allowed` has something in it.
    pub denied: Vec<String>,
    /// If there is anything in this, it may do that and nothing else.
    pub allowed: Vec<String>,
}

/// What a website may not have people type, unless the settings say something else.
const DENIED: &str = "cmd_shutdown;cmd_update_config;cmd_update_permissions;cmd_give_rank;cmd_badge;cmd_gift;\
    cmd_credits;cmd_points;cmd_duckets;cmd_massbadge;cmd_masscredits;cmd_massgift;cmd_massduckets;\
    cmd_masspoints;cmd_empty;cmd_empty_bots;cmd_empty_pets;cmd_unload;cmd_ban;cmd_super_ban;cmd_ip_ban;\
    cmd_machine_ban;cmd_disconnect";

impl Typing {
    fn new(settings: &Settings) -> Self {
        let longest = at_least(settings, "rcon.execute_command.max_length", 1, 256);
        let permissions = |name, otherwise| {
            settings
                .text(name, otherwise)
                .split([';', ','])
                .map(|name| name.trim().to_lowercase())
                .filter(|name| !name.is_empty())
                .collect()
        };
        Self {
            longest: usize::try_from(longest).unwrap_or(usize::MAX),
            denied: permissions("rcon.execute_command.denied_permissions", DENIED),
            allowed: permissions("rcon.execute_command.allowed_permissions", ""),
        }
    }

    /// Whether a website may have something typed that takes this permission.
    #[must_use]
    pub fn allows(&self, permission: &str) -> bool {
        let permission = permission.to_lowercase();
        if self.allowed.is_empty() {
            !self.denied.contains(&permission)
        } else {
            self.allowed.contains(&permission)
        }
    }
}

/// What the settings say of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RconCare {
    /// The address and port it listens on.
    pub bind: String,
    /// The addresses it listens to.
    pub allowed: Vec<String>,
    /// What everything asked has to come with, or nothing.
    pub secret: Secret,
    /// What this hotel never does, as [`plain`] names.
    pub disabled: Vec<String>,
    /// How often it may be asked, if that matters.
    pub pace: Option<Pace>,
    /// How many bytes may be sent at most.
    pub longest: usize,
    /// How much may be given to somebody at once.
    pub most_given: i32,
    /// How much of things that are not money.
    pub most: Most,
    /// For how many seconds somebody can be muted.
    pub longest_mute: i32,
    /// The highest rank it gives.
    pub highest_rank: i32,
    /// How many achievement points may be added at once.
    pub most_score: i32,
    /// Where the pictures are that are shown large and are named without an address.
    pub popup_folder: String,
    /// How long the name of a bot may be.
    pub bot_name: usize,
    /// How long the name of a pet may be.
    pub pet_name: RangeInclusive<usize>,
    /// What it may have people type.
    pub typing: Typing,
    /// How much it may have rooms filled with, or nothing if it may not.
    pub stress: Option<StressLimits>,
}

/// The name of something that is asked, as it is told apart from others.
#[must_use]
pub fn plain(key: &str) -> String {
    key.replace('_', "").to_lowercase()
}

/// A number, or this where it is none or below the least it may be.
fn at_least(settings: &Settings, name: &str, least: i32, otherwise: i32) -> i32 {
    let text = settings.text(name, "");
    let number = text.trim().parse().ok();
    number.filter(|&n| n >= least).unwrap_or(otherwise)
}

/// The most of something that is given at once. What makes no sense is what holds for money if nothing is said of it.
fn ceiling(settings: &Settings, name: &str, otherwise: i32) -> i32 {
    let text = settings.text(name, &otherwise.to_string());
    let number = text.trim().parse().ok();
    number.filter(|&n| n > 0).unwrap_or(MOST_GIVEN)
}

/// So many milliseconds, and no fewer than this.
fn millis(number: i32, least: u32) -> Duration {
    Duration::from_millis(u32::try_from(number).unwrap_or(0).max(least).into())
}

impl Most {
    fn new(settings: &Settings) -> Self {
        Self {
            score: ceiling(settings, "rcon.giveachievementscore.max_amount", 10_000),
            track_points: ceiling(
                settings,
                "rcon.giverewardtrackpoints.max_amount",
                MOST_GIVEN,
            ),
            spins: ceiling(settings, "rcon.givewheelspins.max_amount", 1_000),
            tokens: ceiling(settings, "rcon.givemarketplacetokens.max_amount", 1_000),
            progress: at_least(settings, "rcon.achievement.max_progress", 1, 10_000),
            temporary_rank: at_least(settings, "rcon.givetemporaryrank.max_rank", 1, 2),
            club: at_least(
                settings,
                "rcon.subscription.max_duration_seconds",
                1,
                31_536_000,
            ),
            furniture: ceiling(settings, "rcon.givefurni.max_amount", 100),
        }
    }
}

impl RconCare {
    /// What these say.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let host = settings.text("rcon.host", "127.0.0.1");
        let port: u16 = settings.number("rcon.port", 30001);
        let longest = at_least(settings, "rcon.max_payload_bytes", 1, 65_536);
        let pace = settings
            .flag("rcon.rate_limit.enabled", true)
            .then(|| Pace {
                most: settings
                    .number("rcon.rate_limit.limit_for_period", 60_i32)
                    .max(1)
                    .unsigned_abs(),
                every: millis(
                    settings.number("rcon.rate_limit.refresh_period_ms", 1000),
                    100,
                ),
                patience: millis(settings.number("rcon.rate_limit.timeout_ms", 0), 0),
            });
        Self {
            bind: format!("{host}:{port}"),
            allowed: settings
                .text("rcon.allowed", "127.0.0.1")
                .split(';')
                .map(|address| address.trim().to_owned())
                .collect(),
            secret: Secret(settings.text("rcon.secret", "").trim().to_owned()),
            disabled: settings
                .text("rcon.disabled_commands", "")
                .split([';', ','])
                .map(|key| plain(key.trim()))
                .filter(|key| !key.is_empty())
                .collect(),
            pace,
            longest: usize::try_from(longest).unwrap_or(usize::MAX),
            most_given: at_least(settings, "rcon.grant.max_amount", 1, MOST_GIVEN),
            most: Most::new(settings),
            longest_mute: at_least(settings, "rcon.mute.max_duration_seconds", 0, 604_800),
            highest_rank: at_least(settings, "rcon.setrank.max_rank", 1, 12),
            most_score: at_least(
                settings,
                "rcon.updateuser.max_achievement_score_delta",
                0,
                10_000,
            ),
            popup_folder: settings.text("hotel.epic_popup.folder", "notifications/"),
            // There is room for no more where it is kept.
            bot_name: settings.number("hotel.bot.max.namelength", 15).min(25),
            pet_name: settings.number("hotel.pets.name.length.min", 3)
                ..=settings.number("hotel.pets.name.length.max", 15),
            typing: Typing::new(settings),
            stress: StressLimits::read(settings),
        }
    }

    /// Whether it listens to somebody from there.
    #[must_use]
    pub fn listens_to(&self, address: IpAddr) -> bool {
        self.allowed
            .iter()
            .any(|allowed| allowed.parse::<IpAddr>().is_ok_and(|it| it == address))
    }

    /// Says what whoever runs the hotel had better know.
    pub fn warn(&self) {
        if self.secret.0.is_empty() {
            tracing::warn!(
                at = self.bind,
                from = ?self.allowed,
                "RCON has no rcon.secret: any program that reaches it from there can have the hotel do anything. \
                 Set rcon.secret, and the same as RCON_SECRET for the website"
            );
        } else if self.secret.0.encode_utf16().count() < SHORT {
            tracing::warn!(
                "rcon.secret is shorter than {SHORT} signs: a long random one is better"
            );
        }
    }
}

impl Default for RconCare {
    fn default() -> Self {
        Self::new(&Settings::default())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use std::time::Duration;

    use super::{Pace, RconCare};
    use crate::house::Settings;

    fn care(settings: &[(&str, &str)]) -> RconCare {
        let settings = settings.iter();
        let settings: HashMap<String, String> = settings
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        RconCare::new(&Settings::new(settings))
    }

    #[test]
    fn an_address_is_the_same_however_it_is_written() {
        let care = care(&[("rcon.allowed", "10.0.0.1; ::1 ;localhost;;")]);
        let listens = |address: &str| address.parse().is_ok_and(|it| care.listens_to(it));
        assert!(listens("10.0.0.1"));
        assert!(listens("0:0:0:0:0:0:0:1"));
        assert!(!listens("127.0.0.1"));
    }

    #[test]
    fn a_ceiling_that_makes_no_sense_is_the_usual_one() {
        let usual = RconCare::default();
        let odd = care(&[
            ("rcon.grant.max_amount", "0"),
            ("rcon.setrank.max_rank", "all"),
            ("rcon.max_payload_bytes", "-1"),
            ("rcon.mute.max_duration_seconds", "-1"),
        ]);
        assert_eq!(odd, usual);
        let odd = care(&[
            ("rcon.givewheelspins.max_amount", "0"),
            ("rcon.givetemporaryrank.max_rank", "0"),
        ]);
        let usual = (usual.most_given, usual.most.temporary_rank);
        assert_eq!((odd.most.spins, odd.most.temporary_rank), usual);
        assert_eq!(
            care(&[("rcon.mute.max_duration_seconds", "0")]).longest_mute,
            0
        );
    }

    #[test]
    fn a_pace_below_the_least_there_is_is_the_least() {
        let odd = care(&[
            ("rcon.rate_limit.limit_for_period", "-5"),
            ("rcon.rate_limit.refresh_period_ms", "-5"),
            ("rcon.rate_limit.timeout_ms", "-5"),
        ]);
        let least = Pace {
            most: 1,
            every: Duration::from_millis(100),
            patience: Duration::ZERO,
        };
        assert_eq!(odd.pace, Some(least));
    }

    #[test]
    fn what_may_be_typed_is_all_but_some_or_only_some() {
        let usual = RconCare::default().typing;
        assert!(usual.allows("cmd_about") && !usual.allows("CMD_Shutdown"));
        let some = care(&[(
            "rcon.execute_command.allowed_permissions",
            " Cmd_Shutdown ,;",
        )]);
        assert!(some.typing.allows("cmd_shutdown") && !some.typing.allows("cmd_about"));
    }

    #[test]
    fn what_is_switched_off_is_so_under_each_of_its_names() {
        let care = care(&[("rcon.disabled_commands", " Set_Rank ,banuser;")]);
        assert_eq!(care.disabled, ["setrank", "banuser"]);
    }
}
