//! What the settings say of the reception.

use std::fmt;

use super::cookie::CookieCare;
use super::joining::KnownCare;
use super::limiter::{Limit, Limits};
use super::mail::MailCare;
use super::robot::Turnstile;
use super::signet::SealingCare;
use crate::house::Settings;
use crate::naming::kept_names;
use crate::whisper::WhisperCare;
use crate::wired::api::ApiCare;

/// Something nobody may read in a log.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

/// The secret that the emulator's database came with once. Everybody has it, so it is none.
const PUBLISHED: &str = "vA9OXBF7W8VBryT4xuOHIRtlfID60A2Sy54CjQZ7Nb/nL9gQKnbQJ5iYkyJ58TtD";

/// What a new account begins with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    /// Whether there are any new accounts.
    pub is_open: bool,
    /// How many there may be from one address, or 0 for any number.
    pub per_address: i64,
    /// What somebody looks like who has not said.
    pub look: String,
    /// What they say of themselves.
    pub motto: String,
    /// How many credits they have.
    pub credits: i32,
    /// How many duckets.
    pub duckets: i32,
    /// How many diamonds.
    pub diamonds: i32,
}

/// How the reception is kept.
#[derive(Debug, Clone)]
pub struct ReceptionCare {
    /// How many requests are answered at a time.
    pub at_a_time: usize,
    /// What holds for programs that want the variables of rooms.
    pub programs: ApiCare,
    /// How many seconds a page is remembered after it was last here.
    pub remembers_for: i64,
    /// What that is signed with. When there is nothing, something is made up and written down.
    pub remember_secret: Secret,
    /// How many seconds a page may ask for things before it has to come back.
    pub admits_for: i64,
    /// What that is signed with, likewise.
    pub access_secret: Secret,
    /// For how many seconds a ticket is said to be good.
    pub ticket_lasts: i64,
    /// Where a page keeps who it is.
    pub cookie: CookieCare,
    /// How often somebody may guess.
    pub limits: Limits,
    /// How long it is remembered which names are taken.
    pub known: KnownCare,
    /// How much news there is.
    pub news: i64,
    /// Who says whether somebody is a robot.
    pub turnstile: Turnstile,
    /// Where letters are brought.
    pub mail: MailCare,
    /// Where a link for a forgotten password goes, with `%token%` in it, or nothing.
    pub reset_link: String,
    /// How many seconds it is at least between two names of the same person.
    pub between_names: i64,
    /// How many names that somebody had before are kept for them.
    pub kept_names: i32,
    /// What of the requests may be encrypted.
    pub whisper: WhisperCare,
    /// Whether what goes over the connections is sealed.
    pub sealing: SealingCare,
    /// What new accounts begin with.
    pub welcome: Welcome,
}

impl Default for ReceptionCare {
    fn default() -> Self {
        Self::new(&Settings::default())
    }
}

impl ReceptionCare {
    /// Reads it from the settings.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let days = settings.number("login.remember.duration.days", 0);
        let days: i64 = if days > 0 {
            days
        } else {
            settings.number("login.remember.days", 30)
        };
        let access_secret = settings.text("login.access.jwt.secret", "");
        let is_published = access_secret.trim() == PUBLISHED;
        let access_secret = Secret(if is_published {
            String::new()
        } else {
            access_secret
        });
        let number = |name, default| settings.number(name, default);
        Self {
            programs: ApiCare::new(settings),
            at_a_time: match settings.number("auth.http.pool.size", 16) {
                0 => 16,
                size => size,
            },
            remembers_for: days.max(1).saturating_mul(86400),
            remember_secret: Secret(settings.text("login.remember.jwt.secret", "")),
            admits_for: settings
                .number("login.access.jwt.ttl.seconds", 86400)
                .max(60),
            access_secret,
            ticket_lasts: settings.number("login.sso.ticket.ttl.seconds", 60).max(15),
            whisper: WhisperCare::new(settings),
            sealing: SealingCare::new(settings),
            cookie: CookieCare::new(
                &settings.text("login.remember.cookie.name", "octane_remember"),
                &settings.text("login.remember.cookie.samesite", "Strict"),
                settings.flag("login.remember.cookie.secure", true),
            ),
            limits: Limits {
                are_on: settings.flag("login.ratelimit.enabled", true),
                address: Limit {
                    most: number("login.ratelimit.max_attempts", 5),
                    within: number("login.ratelimit.window_sec", 60),
                    holds: number("login.ratelimit.lockout_sec", 120),
                },
                account: Limit {
                    most: number("login.ratelimit.account.max_attempts", 10),
                    within: number("login.ratelimit.account.window_sec", 900),
                    holds: number("login.ratelimit.account.lockout_sec", 300),
                },
                probe: Limit {
                    most: number("login.probe.max_attempts", 20),
                    within: number("login.probe.window_sec", 60),
                    holds: 0,
                },
            },
            known: KnownCare {
                is_on: settings.flag("login.probe.cache_enabled", true),
                seconds: settings.number("login.probe.cache_ttl_sec", 60),
                most: settings.number("login.probe.cache_max_entries", 10_000),
            },
            news: settings.number("login.news.limit", 5).clamp(1, 20),
            turnstile: Turnstile::new(
                settings.flag("login.turnstile.enabled", false),
                settings.text("login.turnstile.sitekey", ""),
                Secret(settings.text("login.turnstile.secretkey", "")),
            ),
            mail: MailCare::new(settings),
            reset_link: settings.text("password.reset.url", ""),
            kept_names: kept_names(settings),
            between_names: settings
                .number("rename.cooldown_days", 30_i64)
                .max(0)
                .saturating_mul(86400),
            welcome: Welcome {
                is_open: settings.flag("login.register.enabled", true),
                per_address: settings.number("register.max_per_ip", 5),
                look: settings.text(
                    "register.default.look",
                    "hr-100-7.hd-180-1.ch-210-66.lg-270-82.sh-290-80",
                ),
                motto: settings.text("register.default.motto", "I love Habbo!"),
                credits: settings.number("new_user_credits", 0).max(0),
                duckets: settings.number("new_user_duckets", 0).max(0),
                diamonds: settings.number("new_user_diamonds", 0).max(0),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{PUBLISHED, ReceptionCare, Secret};
    use crate::house::Settings;

    fn care(settings: &[(&str, &str)]) -> ReceptionCare {
        let settings = settings
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()));
        ReceptionCare::new(&Settings::new(settings.collect::<HashMap<_, _>>()))
    }

    #[test]
    fn a_secret_that_everybody_has_is_none() {
        let secret = |value| care(&[("login.access.jwt.secret", value)]).access_secret;
        assert_eq!(secret(PUBLISHED), Secret::default());
        assert_eq!(secret("ours"), Secret("ours".to_owned()));
        assert!(!format!("{:?}", secret("ours")).contains("ours"));
    }

    #[test]
    fn days_are_taken_from_the_newer_setting_when_it_has_any() {
        let days = |newer| {
            let older = ("login.remember.days", "5");
            let care = care(&[older, ("login.remember.duration.days", newer)]);
            care.remembers_for.checked_div(86400)
        };
        assert_eq!([days("0"), days("9")], [Some(5), Some(9)]);
    }
}
