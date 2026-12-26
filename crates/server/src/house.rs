//! The house rules: what the hotel's settings say.
//!
//! They are the reference implementation's, in the same table under the same names and with the same
//! defaults, so a hotel keeps the ones it has.

use std::collections::HashMap;
use std::str::FromStr;
use std::time::Duration;

use polaris_game::IdleRules;
use polaris_game::furniture::placing::Limits as FurnitureLimits;
use polaris_net::{Origins, Proxies};
use polaris_session::{Limits, release};

use crate::chat::{Etiquette, FloodRules, OnFlood};

/// The settings, by their names. One that is missing or cannot be read has its default.
#[derive(Debug, Clone, Default)]
pub struct Settings(HashMap<String, String>);

impl Settings {
    /// These settings.
    #[must_use]
    pub const fn new(settings: HashMap<String, String>) -> Self {
        Self(settings)
    }

    /// The address to listen on.
    #[must_use]
    pub fn bind(&self) -> String {
        let host = self.text("ws.host", "0.0.0.0");
        format!("{host}:{}", self.number::<u16>("ws.port", 2096))
    }

    fn text(&self, name: &str, default: &str) -> String {
        self.0.get(name).map_or(default, String::as_str).to_owned()
    }

    fn number<T: FromStr>(&self, name: &str, default: T) -> T {
        self.read(name, default, |text| text.parse().ok())
    }

    fn flag(&self, name: &str, default: bool) -> bool {
        self.read(name, default, |text| {
            match text.to_ascii_lowercase().as_str() {
                "1" | "true" => Some(true),
                "0" | "false" => Some(false),
                _ => None,
            }
        })
    }

    /// Numbers with a `;` between each and the next. What is no number is left out.
    fn numbers(&self, name: &str, default: &str) -> Vec<i32> {
        self.text(name, default)
            .split(';')
            .filter_map(|number| number.trim().parse().ok())
            .collect()
    }

    fn read<T>(&self, name: &str, default: T, read: impl Fn(&str) -> Option<T>) -> T {
        let Some(text) = self.0.get(name).map(|text| text.trim()) else {
            return default;
        };
        read(text).unwrap_or_else(|| {
            tracing::warn!(name, text, "a setting cannot be read, and has its default");
            default
        })
    }
}

/// What the hotel's settings come to.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and named after what it does"
)]
pub struct House {
    /// The client releases it is open to; see [`release`].
    pub releases: String,
    /// The web pages it is open to.
    pub origins: Origins,
    /// The proxies in front of it.
    pub proxies: Proxies,
    /// How much one visitor may ask of it.
    pub limits: Limits,
    /// The lowest rank that is let in, while it is closed for maintenance.
    pub maintenance: Option<i32>,
    /// Whether tickets stay good after they have been used.
    pub keeps_tickets: bool,
    /// The room somebody without one of their own starts in, or 0.
    pub home_room: i32,
    /// Whether people start in a room, rather than in front of the hotel.
    pub starts_in_a_room: bool,
    /// Whether the client shows its little notices.
    pub notices: bool,
    /// Whether trading has to be earned.
    pub trading_is_earned: bool,
    /// How many respects a day somebody may give.
    pub daily_respects: i32,
    /// How much furniture fits in a room.
    pub furniture: FurnitureLimits,
    /// Where the hotel is, for the time of day.
    pub timezone: String,
    /// How long people may do nothing in a room.
    pub idling: IdleRules,
    /// How high a step may be.
    pub max_step_height: f64,
    /// Whether people may step down further than they may climb.
    pub allows_falling: bool,
    /// Whether people may cut a corner between two squares that are both walled off.
    pub allows_tight_corners: bool,
    /// Whether somebody sent to a square that is taken walks up to it.
    pub approaches_the_taken: bool,
    /// For how many seconds people hold what they were given, or 0 for as long as they stay.
    pub hold_for: u32,
    /// The lowest rank that counts as staff.
    pub staff_from: i32,
    /// Whether people may know how the hotel is doing.
    pub shows_statistics: bool,
    /// What holds for chat.
    pub chat: Etiquette,
}

impl House {
    /// The rules these settings make.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let seconds = |name, default| Duration::from_secs(settings.number(name, default));

        let (proxies, unread) = Proxies::parse(
            &settings.text("ws.ip.header", ""),
            &settings.text("ws.ip.header.trusted", ""),
        );
        if !unread.is_empty() {
            tracing::warn!(entries = ?unread, "ws.ip.header.trusted holds what is no address");
        }

        Self {
            releases: settings.text("client.release.allowed", release::DEFAULT_ALLOWED),
            origins: Origins::parse(&settings.text("ws.whitelist", "localhost")),
            proxies,
            limits: Limits {
                max_connections: settings.number("ws.connections.per_ip", 20),
                max_failures: settings.number("login.sso.max_failures", 10),
                failure_window: seconds("login.sso.failure_window_sec", 300),
                block: seconds("login.sso.block_sec", 600),
            },
            maintenance: settings
                .flag("hotel.maintenance.enabled", false)
                .then(|| settings.number("hotel.maintenance.min_rank", 5)),
            keeps_tickets: settings.flag("debug_sso", false),
            home_room: settings.number("hotel.home.room", 0),
            starts_in_a_room: settings.flag("retro.style.homeroom", false),
            notices: settings.flag("bubblealerts.enabled", false),
            trading_is_earned: settings.flag("hotel.talenttrack.enabled", false)
                && settings.flag("hotel.trading.requires.perk", false),
            daily_respects: settings.number("hotel.daily.respect", 0),
            furniture: FurnitureLimits {
                total: settings.number("hotel.room.furni.max", 8000),
                floor: settings.number("hotel.room.floorfurni.max", 4000),
                walls: settings.number("hotel.room.wallfurni.max", 4000),
                under_people: settings.flag("wired.place.under", false),
            },
            timezone: settings.text("hotel.timezone", "UTC"),
            idling: IdleRules {
                sleep_after: settings.number("hotel.roomuser.idle.cycles", 240),
                leave_after: settings.number("hotel.roomuser.idle.cycles.kick", 480),
            },
            max_step_height: settings.number("pathfinder.step.maximum.height", 1.1),
            allows_falling: settings.flag("pathfinder.step.allow.falling", true),
            allows_tight_corners: settings.flag("pathfinder.retro-style.diagonals", false),
            approaches_the_taken: settings.flag("pathfinder.occupied_goal.walk_adjacent", true),
            hold_for: settings.number("hotel.rooms.handitem.time", 10),
            staff_from: settings.number("commands.cmd_staffonline.min_rank", 2),
            shows_statistics: settings.flag("info.shown", true),
            chat: etiquette(settings),
        }
    }
}

fn etiquette(settings: &Settings) -> Etiquette {
    let drops_floods = settings
        .text("hotel.chat.flood.mode", "mute")
        .trim()
        .eq_ignore_ascii_case("budget");
    Etiquette {
        max_length: settings.number("hotel.chat.max.length", 100).max(1),
        keeps_log: settings.flag("save.room.chats", false),
        flood: FloodRules {
            asks_for_a_pause: settings.flag("room.chat.delay", false),
            on_flood: if drops_floods {
                OnFlood::Drop
            } else {
                OnFlood::Mute(settings.number("hotel.flood.mute.time", 30))
            },
            counts_with_rights: settings.flag("flood.with.rights", false),
        },
        filters_rooms: settings.flag("hotel.wordfilter.enabled", false)
            && settings.flag("hotel.wordfilter.rooms", false),
        sees_through: settings.flag("hotel.wordfilter.normalise", false),
        mute_for_reported: settings.number("hotel.wordfilter.automute", 0),
        mask: settings.text("hotel.wordfilter.replacement", "bobba"),
        rank_format: settings.text(
            "room.chat.prefix.format",
            "[<font color=\"%color%\">%prefix%</font>] ",
        ),
        staff_may_be_ignored: settings.flag("hotel.allow.ignore.staffs", false),
        banned_bubbles: settings.numbers("commands.cmd_chatcolor.banned_numbers", "23;33;34"),
    }
}

impl Default for House {
    fn default() -> Self {
        Self::new(&Settings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::{House, Settings};
    use crate::chat::OnFlood;

    fn house(settings: &[(&str, &str)]) -> House {
        let settings = settings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        House::new(&Settings::new(settings))
    }

    #[test]
    fn a_setting_says_so_in_any_of_the_ways_the_table_has() {
        for yes in ["1", "true", " TRUE "] {
            assert!(
                house(&[("retro.style.homeroom", yes)]).starts_in_a_room,
                "{yes:?}"
            );
        }
        for no in ["0", "false", "", "yes"] {
            assert!(
                !house(&[("retro.style.homeroom", no)]).starts_in_a_room,
                "{no:?}"
            );
        }
    }

    #[test]
    fn one_that_cannot_be_read_has_its_default() {
        let house = house(&[
            ("hotel.room.furni.max", "many"),
            ("login.sso.max_failures", "-1"),
        ]);
        assert_eq!(house.furniture.total, 8000);
        assert_eq!(house.limits.max_failures, 10);
    }

    #[test]
    fn a_list_leaves_out_what_is_no_number() {
        let banned = |list| house(&[("commands.cmd_chatcolor.banned_numbers", list)]).chat;
        assert_eq!(banned("1; 2;;three;4").banned_bubbles, [1, 2, 4]);
        assert_eq!(banned("").banned_bubbles, [0; 0]);
    }

    #[test]
    fn a_flood_is_muted_unless_lines_are_given_out() {
        let time = ("hotel.flood.mute.time", "5");
        assert_eq!(house(&[time]).chat.flood.on_flood, OnFlood::Mute(5));
        let budget = ("hotel.chat.flood.mode", " Budget ");
        assert_eq!(house(&[time, budget]).chat.flood.on_flood, OnFlood::Drop);
    }

    #[test]
    fn the_hotel_is_closed_only_when_it_says_so() {
        let rank = ("hotel.maintenance.min_rank", "7");
        assert_eq!(house(&[rank]).maintenance, None);
        assert_eq!(
            house(&[rank, ("hotel.maintenance.enabled", "1")]).maintenance,
            Some(7)
        );
    }
}
