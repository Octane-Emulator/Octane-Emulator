//! What somebody may do whatever their rank says, and what has been done to who may do what.
//!
//! A value of somebody's own comes before that of their rank: they may be kept from trading for a week, or hold
//! an evening. [`Rank::with`](crate::account::Rank::with) lays them over a rank.

pub mod records;
pub(crate) mod table;

use crate::account::{Grant, Rank};
use crate::date::DateFormat;

/// The longest that something can be for, in seconds.
const LONGEST: i64 = 1_073_741_823;
/// When time ends in the database.
const LAST: i64 = 2_147_483_647;

/// A permission that somebody has or lacks themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    /// Which.
    pub key: String,
    /// What they have of it.
    pub grant: Grant,
    /// Until when, in seconds since 1970, or 0 for good.
    pub until: i64,
    /// Why, which may be nothing.
    pub reason: String,
    /// Who has given it, or nothing when that was nobody in the hotel.
    pub by: String,
}

impl Own {
    /// Whether it still counts.
    #[must_use]
    pub const fn counts(&self, now: i64) -> bool {
        self.until <= 0 || self.until > now
    }

    /// The number the database has for what they have.
    #[must_use]
    pub const fn value(&self) -> i32 {
        value(self.grant)
    }
}

/// A rank that is over at some time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loan {
    /// Which rank.
    pub rank: i32,
    /// Which they have after that.
    pub then: i32,
    /// Until when, in seconds since 1970.
    pub until: i64,
    /// Why, which may be nothing.
    pub reason: String,
}

/// Something that has been done to who may do what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deed {
    /// When, in seconds since 1970.
    pub at: i64,
    /// Who has done it, or nothing.
    pub by: String,
    /// Whether it was done to a rank, and not to somebody.
    pub to_rank: bool,
    /// To which.
    pub target: i32,
    /// To which permission, or to the rank they have.
    pub subject: String,
    /// What there was.
    pub before: String,
    /// What there is.
    pub after: String,
    /// How that came about.
    pub via: String,
}

/// The number the database has for what somebody has of a permission.
#[must_use]
pub const fn value(grant: Grant) -> i32 {
    match grant {
        Grant::Denied => 0,
        Grant::Held => 1,
        Grant::InOwnRooms => 2,
    }
}

/// What somebody has of a permission, by the number they type.
#[must_use]
pub fn grant(typed: &str) -> Option<Grant> {
    Some(match typed {
        "0" => Grant::Denied,
        "1" => Grant::Held,
        "2" => Grant::InOwnRooms,
        _ => return None,
    })
}

/// For how many seconds something is, by what somebody types: `30m`, `12h`, `7d` or `2w`. 0 is for good, and
/// `None` that it is no time.
#[must_use]
pub fn duration(typed: &str) -> Option<i64> {
    let typed = typed.trim().to_lowercase();
    if matches!(typed.as_str(), "0" | "perm" | "permanent") {
        return Some(0);
    }
    let unit = match typed.chars().next_back()? {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        'w' => 604_800,
        _ => return None,
    };
    let mut amount = typed;
    amount.pop();
    // What does not fit is taken as the emulator does, where it comes round to the other side.
    let amount: i64 = amount.parse().ok()?;
    let seconds = amount.wrapping_mul(unit);
    let is_time = amount > 0 && seconds <= LONGEST;
    is_time.then(|| i64::from(low_half(seconds)))
}

/// The lower half of a number, as Java makes a small one of a large one.
const fn low_half(number: i64) -> i32 {
    let [a, b, c, d, ..] = number.to_le_bytes();
    i32::from_le_bytes([a, b, c, d])
}

/// When something is over that is for so long. That is 0 for what is for good.
#[must_use]
pub fn end(now: i64, duration: i64) -> i64 {
    if duration > 0 {
        now.saturating_add(duration).min(LAST)
    } else {
        0
    }
}

/// How that is told.
#[must_use]
pub fn until(end: i64, zone: &str) -> String {
    if end <= 0 {
        "permanent".to_owned()
    } else {
        format!("until {}", written(end, zone))
    }
}

fn written(at: i64, zone: &str) -> String {
    DateFormat::new("dd-MM-yyyy HH:mm").write(at, zone)
}

fn or_system(name: &str) -> &str {
    if name.is_empty() { "system" } else { name }
}

/// A reason between brackets after something, or nothing.
fn because(reason: &str) -> String {
    if reason.is_empty() {
        String::new()
    } else {
        format!(" ({reason})")
    }
}

const fn described(grant: Option<Grant>) -> &'static str {
    match grant {
        None => "not set for this rank (denied)",
        Some(Grant::Held) => "1 (allowed)",
        Some(Grant::InOwnRooms) => "2 (only with room rights)",
        Some(Grant::Denied) => "0 (denied)",
    }
}

/// Why somebody may do something or not, a line for each part of it.
///
/// `is_known` says whether any rank has a value for it, and `is_here` whether they are in the hotel.
#[must_use]
pub fn explained(
    (name, key): (&str, &str),
    rank: &Rank,
    own: Option<&Own>,
    (is_known, is_here): (bool, bool),
    zone: &str,
) -> Vec<String> {
    let mut lines = vec![format!("Permission check: {name} / {key}")];
    if let Some(own) = own {
        lines.push(format!(
            "User override: {}, {}, set by {}{}",
            described(Some(own.grant)),
            until(own.until, zone),
            or_system(&own.by),
            because(&own.reason)
        ));
        let result = match own.grant {
            Grant::Held => "ALLOWED (user override)",
            Grant::InOwnRooms => "ALLOWED only where the user has room rights (user override)",
            Grant::Denied => "DENIED (user override)",
        };
        lines.push(format!("Result: {result}"));
        return lines;
    }
    let grant = rank.permissions.get(key).copied();
    lines.push(format!(
        "Rank: {} (id {}, level {})",
        rank.name, rank.id, rank.level
    ));
    lines.push(format!("Rank value: {}", described(grant)));
    if !is_known {
        lines.push(
            "Warning: no rank defines this key. A typo, or a key without a migration?".to_owned(),
        );
    }
    // There are no plugins here, so none of them ever grants anything.
    let plugins = match grant {
        Some(Grant::Held) => "not asked (the rank allows it)",
        _ if is_here => "no plugin grants it",
        _ => "not asked (the user is offline)",
    };
    lines.push(format!("Plugins: {plugins}"));
    let result = match grant {
        Some(Grant::Held) => "ALLOWED",
        Some(Grant::InOwnRooms) => "ALLOWED only where the user has room rights",
        Some(Grant::Denied) | None => "DENIED",
    };
    lines.push(format!("Result: {result}"));
    lines
}

/// What somebody has of their own, and which rank they have for a while.
#[must_use]
pub fn listed(name: &str, own: &[Own], loan: Option<&Loan>, zone: &str) -> Vec<String> {
    let mut lines = vec![format!("Own permission values of {name}")];
    lines.extend(own.iter().map(|own| {
        let until = until(own.until, zone);
        let because = because(&own.reason);
        format!("{} = {}, {until}{because}", own.key, own.value())
    }));
    if own.is_empty() {
        lines.push("None: the rank decides everything.".to_owned());
    }
    lines.extend(loan.map(|loan| {
        format!(
            "Temporary rank {}, {}, then back to rank {}{}",
            loan.rank,
            until(loan.until, zone),
            loan.then,
            because(&loan.reason)
        )
    }));
    lines
}

/// One thing that was done, on a line.
#[must_use]
pub fn line(deed: &Deed, zone: &str) -> String {
    let kind = if deed.to_rank { "rank" } else { "user" };
    format!(
        "{} {}: {kind} {} {} {} -> {} ({})",
        written(deed.at, zone),
        or_system(&deed.by),
        deed.target,
        deed.subject,
        deed.before,
        deed.after,
        deed.via
    )
}

#[cfg(test)]
mod tests {
    use super::{duration, end};

    #[test]
    fn a_time_is_a_number_and_a_letter() {
        assert_eq!(duration("30m"), Some(1800));
        assert_eq!(duration(" 2W "), Some(1_209_600));
        assert_eq!(duration("perm"), Some(0));
        for none in ["", "m", "5", "0m", "-1d", "1y", "99999999w", "1.5h"] {
            assert_eq!(duration(none), None, "{none}");
        }
    }

    #[test]
    fn nothing_is_over_after_the_end_of_time() {
        assert_eq!(end(100, 0), 0);
        assert_eq!(end(100, 50), 150);
        assert_eq!(end(1_800_000_000, 1_000_000_000), 2_147_483_647);
    }
}
