//! The day on which the club gives people something back of what they have spent.

use jiff::civil::DateTime;
use jiff::{Span, Timestamp, ZonedDateTime};

use super::A_DAY;
use crate::date::zone;
use crate::purse::{Booked, Currency};

/// How a day is written where the next is kept.
const WRITTEN: &str = "%Y-%m-%d %H:%M:%S";
/// Units of time, with how many seconds each is when nobody asks which month or year.
const UNITS: [(&str, i64); 7] = [
    ("second", 1),
    ("minute", 60),
    ("hour", 3600),
    ("day", 86_400),
    ("week", 604_800),
    ("month", 2_628_000),
    ("year", 31_536_000),
];

/// When and how the club pays people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payday {
    /// Whether there is any.
    pub is_held: bool,
    /// When it is next, in seconds since 1970, or `None` when that cannot be read.
    pub next: Option<i64>,
    /// How long after that it is again, in words.
    pub every: String,
    /// What asks the database for what somebody has spent. It has `@user_id`, `@timestamp_start` and
    /// `@timestamp_end` in it.
    pub question: String,
    /// What they are paid in, by a name or a number.
    pub currency: String,
    /// How many hundredths of what they have spent they get.
    pub percent: i32,
    /// What they get for having been in the club for so many days, by the days.
    pub for_staying: Vec<(i64, i32)>,
    /// Whether nothing counts that somebody spent before they were last in the club.
    pub begins_anew: bool,
    /// Whether it waits for them until they come for it.
    pub is_fetched: bool,
}

/// What somebody is due on the next payday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Due {
    /// For how many days they have been in the club without a break.
    pub days: i32,
    /// What they have spent since the last.
    pub spent: i32,
    /// What they get for having stayed.
    pub for_staying: i32,
    /// What they get back of what they have spent.
    pub for_spending: i32,
}

impl Due {
    /// What they get in all.
    #[must_use]
    pub const fn total(&self) -> i32 {
        self.for_staying.saturating_add(self.for_spending)
    }
}

impl Payday {
    /// Reads a day that is written down, by the clocks of the hotel.
    #[must_use]
    pub fn read(text: &str, timezone: &str) -> Option<i64> {
        let day = DateTime::strptime(WRITTEN, text.trim()).ok()?;
        let day = day
            .to_zoned_datetime(zone(timezone))
            .ok()?
            .timestamp()
            .as_second();
        // Later than this the emulator does not count.
        i32::try_from(day).is_ok().then_some(day)
    }

    /// Writes one down.
    #[must_use]
    pub fn write(day: i64, timezone: &str) -> String {
        at(day, timezone).strftime(WRITTEN).to_string()
    }

    /// The payday after this one.
    #[must_use]
    pub fn after(&self, day: i64, timezone: &str) -> i64 {
        let mut then = at(day, timezone);
        for (amount, unit) in lengths(&self.every) {
            let span = Span::new();
            let span = match unit {
                "second" => span.try_seconds(amount),
                "minute" => span.try_minutes(amount),
                "hour" => span.try_hours(amount),
                "day" => span.try_days(amount),
                "week" => span.try_weeks(amount),
                "month" => span.try_months(amount),
                _ => span.try_years(amount),
            };
            if let Ok(later) = span.and_then(|span| then.checked_add(span)) {
                then = later;
            }
        }
        then.timestamp().as_second()
    }

    /// The first payday after `day` that is still to come. `None` when there is no telling.
    #[must_use]
    pub fn first_after(&self, day: i64, now: i64, timezone: &str) -> Option<i64> {
        /// So many that have gone by are counted one by one, and the next is counted from now when there are more.
        const MOST: usize = 5_000;
        let mut next = day;
        for _ in 0..MOST {
            let later = self.after(next, timezone);
            if later <= next {
                return None;
            }
            next = later;
            if next >= now {
                return Some(next);
            }
        }
        Some(self.after(now, timezone))
    }

    /// When the next one is once the settings have been read again. A day that has gone by may have been read before
    /// that payday was held, so it is only taken when there was none.
    #[must_use]
    pub fn next_as_set(&self, before: Option<i64>, now: i64) -> Option<i64> {
        self.next
            .filter(|next| *next > now || before.is_none())
            .or(before)
    }

    /// Since when it counts what somebody spends who joins the club at `now`.
    #[must_use]
    pub fn counts_from(&self, now: i64) -> i64 {
        if self.begins_anew {
            return now;
        }
        let every = lengths(&self.every)
            .filter_map(|(amount, unit)| {
                let (_, seconds) = UNITS.iter().find(|(name, _)| *name == unit)?;
                amount.checked_mul(*seconds)
            })
            .fold(0_i64, i64::saturating_add);
        self.ends().saturating_sub(every.min(i32::MAX.into()))
    }

    /// Up to when it counts.
    #[must_use]
    pub fn ends(&self) -> i64 {
        self.next.unwrap_or_else(|| i32::MAX.into())
    }

    /// How many minutes it is until then.
    #[must_use]
    pub fn minutes_left(&self, now: i64) -> i64 {
        self.ends().saturating_sub(now).max(0).div_euclid(60)
    }

    /// The question of what somebody has spent since then, and what goes into it. `None` when it asks
    /// for anything else.
    #[must_use]
    pub fn question_for(&self, user: i32, since: i64) -> Option<(String, Vec<i64>)> {
        let mut answers = Vec::new();
        let mut asked = String::new();
        let mut is_quoted = false;
        let mut rest = self.question.as_str();
        while let Some(sign) = rest.chars().next() {
            let after = rest.get(sign.len_utf8()..).unwrap_or_default();
            if sign == '\'' {
                is_quoted = !is_quoted;
            }
            let is_name = |sign: char| sign.is_ascii_alphanumeric() || sign == '_';
            let length = after.find(|sign| !is_name(sign)).unwrap_or(after.len());
            if sign != '@' || is_quoted || length == 0 {
                asked.push(sign);
                rest = after;
                continue;
            }
            let (name, after) = after.split_at_checked(length)?;
            asked.push('?');
            answers.push(match name {
                "user_id" => user.into(),
                "timestamp_start" => since,
                "timestamp_end" => self.ends(),
                _ => return None,
            });
            rest = after;
        }
        Some((asked, answers))
    }

    /// Which part of what they have spent people get back.
    #[must_use]
    pub fn share(&self) -> f64 {
        f64::from(self.percent) / 100.0
    }

    /// Which currency it is in. `None` when nobody can tell, and nobody gets anything then.
    #[must_use]
    pub fn paid_in(currency: &str) -> Option<Currency> {
        match currency.to_lowercase().as_str() {
            "credits" | "coins" | "credit" | "coin" => Some(Currency::CREDITS),
            "diamonds" | "diamond" => Some(Currency::new(5)),
            "duckets" | "ducket" | "pixels" | "pixel" => Some(Currency::DUCKETS),
            number => {
                let number = number.parse().ok().filter(|number| *number >= 0);
                number.map(Currency::new)
            }
        }
    }

    /// What somebody is due who is in the club since then and has spent this much.
    #[must_use]
    pub fn due(&self, since: i64, spent: i32, now: i64) -> Due {
        let days = now.saturating_sub(since).div_euclid(A_DAY).max(0);
        let staying = self.for_staying.iter();
        Due {
            days: i32::try_from(days).unwrap_or(i32::MAX),
            spent,
            for_staying: staying
                .filter(|(least, _)| days >= *least)
                .map(|(_, much)| *much)
                .fold(0, i32::max),
            for_spending: part(spent, self.share()),
        }
    }
}

/// A part of an amount, without what is behind the point.
#[expect(
    clippy::cast_possible_truncation,
    reason = "what is behind the point is to go, and what is too large to be as large as can be"
)]
fn part(amount: i32, share: f64) -> i32 {
    (f64::from(amount) * share).floor() as i32
}

pub(super) fn at(day: i64, timezone: &str) -> ZonedDateTime {
    let day = Timestamp::from_second(day).unwrap_or_default();
    day.to_zoned_datetime(zone(timezone))
}

/// The lengths of time in a text, such as `1 month`.
fn lengths(text: &str) -> impl Iterator<Item = (i64, &'static str)> {
    let words: Vec<&str> = text.split(' ').collect();
    let pairs: Vec<(i64, &'static str)> = words
        .windows(2)
        .filter_map(|pair| {
            let [amount, unit] = pair else { return None };
            let digits = amount.trim_start_matches(|sign: char| !sign.is_ascii_digit());
            let amount: i32 = digits.parse().ok()?;
            let unit = UNITS.iter().find(|(name, _)| unit.starts_with(name))?;
            Some((amount.into(), unit.0))
        })
        .collect();
    pairs.into_iter()
}

/// How many seconds these are, such as those of "1 week 2 days". What is not said like that counts for nothing.
#[must_use]
pub fn seconds_in(text: &str) -> i32 {
    let each = lengths(text).map(|(amount, unit)| {
        let unit = UNITS.iter().find(|(name, _)| *name == unit);
        unit.map_or(0, |&(_, seconds)| amount.saturating_mul(seconds))
    });
    i32::try_from(each.sum::<i64>()).unwrap_or(i32::MAX)
}

/// What somebody was still owed, and has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    /// How much.
    pub amount: i32,
    /// Of which currency, and what the books say of it. `None` when nobody can tell which it was.
    pub booked: Option<(Currency, Booked)>,
}

#[cfg(test)]
mod tests {
    use super::{A_DAY, Currency, Due, Payday, seconds_in};

    #[test]
    fn a_length_of_time_is_told_in_words() {
        assert_eq!(seconds_in("1 week 2 days "), 777_600);
        assert_eq!(seconds_in("3 fortnights, -5 minutes"), 300);
        assert_eq!(seconds_in("90 years"), i32::MAX);
        assert_eq!(seconds_in("soon"), 0);
    }

    fn payday() -> Payday {
        Payday {
            is_held: true,
            next: Some(1000),
            every: "1 month".to_owned(),
            question: "SELECT @user_id, '@user_id', @timestamp_start, @timestamp_end".to_owned(),
            currency: "credits".to_owned(),
            percent: 10,
            for_staying: vec![(7, 5), (30, 10), (60, 15)],
            begins_anew: false,
            is_fetched: false,
        }
    }

    #[test]
    fn a_day_is_read_by_the_clocks_of_the_hotel() {
        let day = Payday::read("2026-02-15 00:00:00", "Europe/Amsterdam");
        assert_eq!(day, Some(1_771_110_000));
        let written = day.map(|day| Payday::write(day, "Europe/Amsterdam"));
        assert_eq!(written.as_deref(), Some("2026-02-15 00:00:00"));
        assert_eq!(Payday::read("soon", "UTC"), None);
    }

    #[test]
    fn a_month_is_as_long_as_the_month_is() {
        let next = |every: &str, from: &str| {
            let payday = Payday {
                every: every.to_owned(),
                ..payday()
            };
            let from = Payday::read(from, "UTC").unwrap_or_default();
            Payday::write(payday.after(from, "UTC"), "UTC")
        };
        assert_eq!(
            next("1 month", "2026-01-31 08:00:00"),
            "2026-02-28 08:00:00"
        );
        assert_eq!(
            next("2 weeks 1 day", "2026-01-01 00:00:00"),
            "2026-01-16 00:00:00"
        );
        assert_eq!(next("often", "2026-01-01 00:00:00"), "2026-01-01 00:00:00");
    }

    #[test]
    fn what_is_between_quotes_is_not_asked_for() {
        let asked = payday().question_for(7, 12);
        let question = "SELECT ?, '@user_id', ?, ?".to_owned();
        assert_eq!(asked, Some((question, vec![7, 12, 1000])));
        let other = Payday {
            question: "SELECT @other".to_owned(),
            ..payday()
        };
        assert_eq!(other.question_for(7, 12), None);
    }

    #[test]
    fn a_share_is_rounded_as_the_emulator_does() {
        let payday = Payday {
            percent: 29,
            ..payday()
        };
        assert_eq!(payday.due(0, 100, 0).for_spending, 28);
    }

    #[test]
    fn a_currency_goes_by_a_name_or_a_number() {
        assert_eq!(Payday::paid_in("Coins"), Some(Currency::CREDITS));
        assert_eq!(Payday::paid_in("diamonds"), Some(Currency::new(5)));
        assert_eq!(Payday::paid_in("103"), Some(Currency::new(103)));
        assert_eq!(Payday::paid_in("-1"), None);
        assert_eq!(Payday::paid_in("shells"), None);
    }

    #[test]
    fn who_stays_longer_gets_more() {
        let due = payday().due(0, 59, 86_400 * 45);
        assert_eq!(
            due,
            Due {
                days: 45,
                spent: 59,
                for_staying: 10,
                for_spending: 5
            }
        );
        assert_eq!(due.total(), 15);
        assert_eq!(payday().due(0, 9, 86_400).total(), 0);
    }

    #[test]
    fn what_counts_begins_a_month_before_or_at_once() {
        assert_eq!(payday().counts_from(500), 1000 - 2_628_000);
        let anew = Payday {
            begins_anew: true,
            ..payday()
        };
        assert_eq!(anew.counts_from(500), 500);
    }

    #[test]
    fn the_next_payday_is_still_to_come() {
        let mut payday = Payday {
            every: "1 week".to_owned(),
            ..payday()
        };
        let next = |payday: &Payday, day, now| payday.first_after(day, now, "UTC");
        assert_eq!(next(&payday, 0, 1), Some(7 * A_DAY));
        assert_eq!(next(&payday, 0, 20 * A_DAY), Some(21 * A_DAY));
        "1 second".clone_into(&mut payday.every);
        assert_eq!(next(&payday, 0, 20 * A_DAY), Some(20 * A_DAY + 1));
        "never".clone_into(&mut payday.every);
        assert_eq!(next(&payday, 0, 20 * A_DAY), None);
    }

    #[test]
    fn a_payday_that_is_set_anew_is_taken_unless_it_may_have_been_held() {
        let set = |next| Payday { next, ..payday() };
        assert_eq!(set(Some(300)).next_as_set(Some(200), 100), Some(300));
        assert_eq!(set(Some(150)).next_as_set(Some(200), 100), Some(150));
        assert_eq!(set(Some(50)).next_as_set(Some(200), 100), Some(200));
        assert_eq!(set(Some(50)).next_as_set(None, 100), Some(50));
        assert_eq!(set(None).next_as_set(Some(200), 100), Some(200));
    }
}
