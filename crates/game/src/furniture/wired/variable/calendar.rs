//! What a variable that is a time says of it.
//!
//! An extra that lies with the box that makes the variable takes its number for seconds since 1970, or goes by
//! when it was got or changed. For each part of that time somebody has chosen there is a variable besides it:
//! which day of the week it was, say, or how many hours have gone by since 1970. What is seen on a calendar is
//! seen on that of the room.

use jiff::civil::{Date, DateTime};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Span, Timestamp, ZonedDateTime};

use super::Held;

/// Which time it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Occasion {
    /// The one that the number is.
    #[default]
    Number,
    /// When the variable was got.
    Got,
    /// When it changed last.
    Changed,
}

impl Occasion {
    /// The one with a number.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Got,
            2 => Self::Changed,
            _ => Self::Number,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Number => 0,
            Self::Got => 1,
            Self::Changed => 2,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Number => "value",
            Self::Got => "creation_time",
            Self::Changed => "last_update_time",
        }
    }
}

/// A part of a time, by the number of its bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    // What the clock and the calendar of the room show.
    Thousandth,
    Second,
    Minute,
    Hour,
    WeekDay,
    MonthDay,
    YearDay,
    Week,
    Month,
    Year,
    // How many there have been since 1970.
    Thousandths,
    Seconds,
    Minutes,
    Hours,
    Days,
    Weeks,
    Months,
    /// All of it, where the variable itself is not the time.
    Whole,
}

const PARTS: [(u8, Moment, &str); 17] = [
    (1, Moment::Thousandth, "milliseconds_of_seconds"),
    (2, Moment::Second, "seconds_of_minute"),
    (3, Moment::Minute, "minute_of_hour"),
    (4, Moment::Hour, "hour_of_day"),
    (5, Moment::WeekDay, "day_of_week"),
    (6, Moment::MonthDay, "day_of_month"),
    (7, Moment::YearDay, "day_of_year"),
    (8, Moment::Week, "week_of_year"),
    (9, Moment::Month, "month_of_year"),
    (10, Moment::Year, "year"),
    (20, Moment::Thousandths, "millisecond"),
    (21, Moment::Seconds, "second"),
    (22, Moment::Minutes, "minute"),
    (23, Moment::Hours, "hour"),
    (24, Moment::Days, "day"),
    (25, Moment::Weeks, "week"),
    (26, Moment::Months, "month"),
];

/// The number of the whole time.
const WHOLE: u8 = 31;

const THOUSANDTHS: i64 = 1_000;
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;

impl Moment {
    fn of(number: u8) -> Option<Self> {
        if number == WHOLE {
            return Some(Self::Whole);
        }
        let known = PARTS.iter().find(|(other, ..)| *other == number);
        known.map(|&(_, part, _)| part)
    }

    /// What it is at a time, by the clocks of somewhere.
    fn at(self, seconds: i64, zone: &TimeZone) -> Option<i64> {
        let shown = || Some(zoned(seconds, zone)?.datetime());
        Some(match self {
            Self::Thousandth => 0,
            Self::Second => shown()?.second().into(),
            Self::Minute => shown()?.minute().into(),
            Self::Hour => shown()?.hour().into(),
            Self::WeekDay => shown()?.weekday().to_monday_one_offset().into(),
            Self::MonthDay => shown()?.day().into(),
            Self::YearDay => shown()?.day_of_year().into(),
            Self::Week => shown()?.date().iso_week_date().week().into(),
            Self::Month => shown()?.month().into(),
            Self::Year => shown()?.year().into(),
            Self::Thousandths => seconds * THOUSANDTHS,
            Self::Seconds | Self::Whole => seconds,
            Self::Minutes => seconds.div_euclid(MINUTE),
            Self::Hours => seconds.div_euclid(HOUR),
            Self::Days => seconds.div_euclid(DAY),
            Self::Weeks => seconds.div_euclid(WEEK),
            Self::Months => months_by(seconds)?,
        })
    }

    /// The time it is so much at that is as much later or earlier as this part is.
    fn moved(self, seconds: i64, to: i64, zone: &TimeZone) -> Option<i64> {
        let by = to - self.at(seconds, zone)?;
        let on_the_calendar = |span: Result<Span, jiff::Error>| {
            let moved = shifted(&zoned(seconds, zone)?, span.ok()?)?;
            Some(moved.timestamp().as_second())
        };
        Some(match self {
            // The number has no thousandths, so that only whole seconds count.
            Self::Thousandth => seconds + to.div_euclid(THOUSANDTHS),
            Self::Thousandths => to.div_euclid(THOUSANDTHS),
            Self::Whole => return None,
            Self::Second | Self::Seconds => seconds + by,
            Self::Minute | Self::Minutes => seconds + by * MINUTE,
            Self::Hour | Self::Hours => seconds + by * HOUR,
            Self::Days => seconds + by * DAY,
            Self::Weeks => seconds + by * WEEK,
            Self::WeekDay | Self::MonthDay | Self::YearDay => {
                return on_the_calendar(Span::new().try_days(by));
            }
            Self::Week => return on_the_calendar(Span::new().try_weeks(by)),
            Self::Month => return on_the_calendar(Span::new().try_months(by)),
            Self::Year => return on_the_calendar(Span::new().try_years(by)),
            Self::Months => {
                let moved = zoned(seconds, &TimeZone::UTC)?;
                let moved = moved.checked_add(Span::new().try_months(by).ok()?).ok()?;
                moved.timestamp().as_second()
            }
        })
    }
}

fn zoned(seconds: i64, zone: &TimeZone) -> Option<ZonedDateTime> {
    let time = Timestamp::from_second(seconds).ok()?;
    Some(time.to_zoned_datetime(zone.clone()))
}

/// The same time of the day so many days, months or years away. Where the clocks show it twice, it is the one
/// that goes by the same offset, and where they skip it, it is as much later.
fn shifted(from: &ZonedDateTime, by: Span) -> Option<ZonedDateTime> {
    let to = from.datetime().checked_add(by).ok()?;
    let found = from.time_zone().to_ambiguous_zoned_datetime(to);
    let keeps_later = matches!(
        found.offset(),
        AmbiguousOffset::Fold { after, .. } if after == from.offset()
    );
    if keeps_later {
        found.later().ok()
    } else {
        found.compatible().ok()
    }
}

/// How many whole months have gone by since 1970, or were still to go.
fn months_by(seconds: i64) -> Option<i64> {
    let time: DateTime = zoned(seconds, &TimeZone::UTC)?.datetime();
    let is_midnight = time.time() == jiff::civil::Time::midnight();
    let date: Date = if seconds < 0 && !is_midnight {
        time.date().tomorrow().ok()?
    } else {
        time.date()
    };
    let months = (i64::from(date.year()) - 1970) * 12 + i64::from(date.month()) - 1;
    let days = i64::from(date.day()) - 1;
    // A month that has only begun is none, whichever way they are counted.
    Some(if months < 0 && days > 0 {
        months + 1
    } else {
        months
    })
}

/// Which parts of a time there are variables for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// Which time that is.
    occasion: Occasion,
    /// Which parts, with a bit for each.
    parts: u32,
    /// What old boxes were set to take the number for. Nothing goes by it any more.
    unit: u8,
}

impl Default for Calendar {
    fn default() -> Self {
        Self::new(Occasion::default(), 0, 1)
    }
}

impl Calendar {
    /// The parts of a time a bit is set for.
    #[must_use]
    pub fn new(occasion: Occasion, parts: i32, unit: i32) -> Self {
        let known = PARTS
            .iter()
            .map(|(number, ..)| 1_u32 << number)
            .sum::<u32>();
        Self {
            occasion,
            parts: parts.cast_unsigned() & known,
            unit: u8::try_from(unit.clamp(0, 3)).unwrap_or_default(),
        }
    }

    /// Which time it is about.
    #[must_use]
    pub const fn occasion(self) -> Occasion {
        self.occasion
    }

    /// Which parts there are, with a bit for each.
    #[must_use]
    pub const fn parts(self) -> i32 {
        self.parts.cast_signed()
    }

    /// What old boxes were set to take the number for.
    #[must_use]
    pub fn unit(self) -> i32 {
        self.unit.into()
    }

    /// Whether it goes by when the variable was got or changed, and not by its number.
    pub(super) fn is_about_changes(self) -> bool {
        self.occasion != Occasion::Number
    }

    /// The numbers of the variables there are.
    pub(super) fn numbers(self) -> impl Iterator<Item = u8> {
        let chosen = PARTS.iter().map(|&(number, ..)| number);
        let chosen = chosen.filter(move |number| self.parts & (1 << number) != 0);
        chosen.chain(self.is_about_changes().then_some(WHOLE))
    }

    /// Whether there is one with this number.
    pub(super) fn has(self, part: u8) -> bool {
        self.numbers().any(|number| number == part)
    }

    /// Whether one can be set, which sets the variable it is a part of.
    pub(super) fn can_be_set(self, part: u8) -> bool {
        !self.is_about_changes() && self.has(part)
    }

    /// What one is called after that variable.
    pub(super) fn name(self, part: u8) -> String {
        let occasion = self.occasion.name();
        let part = PARTS.iter().find(|(number, ..)| *number == part);
        part.map_or_else(
            || occasion.to_owned(),
            |(_, _, name)| format!("{occasion}.{name}"),
        )
    }

    /// What one is for something that has the variable. It is nothing if the time is not known.
    pub(super) fn value(self, part: u8, held: &Held, zone: &TimeZone) -> Option<i32> {
        let known = |time: i32| Some(time).filter(|&time| time > 0);
        let seconds = match self.occasion {
            Occasion::Number => held.number,
            Occasion::Got => known(held.since),
            Occasion::Changed => known(held.changed),
        };
        let value = Moment::of(part)?.at(seconds?.into(), zone)?;
        Some(narrowed(value))
    }

    /// The number of the variable once a part of it is set to something, if there is any such time.
    pub(super) fn moved(self, part: u8, number: i32, to: i32, zone: &TimeZone) -> Option<i32> {
        if !self.can_be_set(part) {
            return None;
        }
        let moved = Moment::of(part)?.moved(number.into(), to.into(), zone)?;
        i32::try_from(moved).ok()
    }
}

/// The nearest number there is.
fn narrowed(number: i64) -> i32 {
    let nearest = number.clamp(i32::MIN.into(), i32::MAX.into());
    i32::try_from(nearest).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::{Calendar, Held, Occasion};

    /// A Sunday, 27 December 2026, a quarter past three.
    const SUNDAY: i32 = 1_798_384_500;

    /// An hour ahead of the others in winter, and two in summer.
    fn rome() -> TimeZone {
        TimeZone::get("Europe/Rome").unwrap_or(TimeZone::UTC)
    }

    fn at(number: i32) -> Held {
        Held {
            number: Some(number),
            ..Held::default()
        }
    }

    #[test]
    fn a_time_is_taken_apart_by_the_clocks_of_the_room() {
        let all = Calendar::new(Occasion::Number, -1, 1);
        let rome = rome();
        let part = |part| all.value(part, &at(SUNDAY), &rome);
        let shown = [2, 3, 4, 5, 6, 7, 8, 9, 10].map(part);
        assert_eq!(shown, [0, 15, 16, 7, 27, 361, 52, 12, 2026].map(Some));
        assert_eq!([23, 26].map(part), [499_551, 683].map(Some));
        assert_eq!(part(20), Some(i32::MAX));
        assert!(!all.has(31), "the variable itself is all of it");
    }

    #[test]
    fn months_before_1970_are_counted_towards_it() {
        let all = Calendar::new(Occasion::Number, -1, 1);
        let months = |number| all.value(26, &at(number), &TimeZone::UTC);
        assert_eq!(months(-1), Some(0));
        assert_eq!(months(-31 * 86_400), Some(-1));
        assert_eq!(months(-31 * 86_400 + 1), Some(0));
    }

    #[test]
    fn setting_a_part_moves_the_whole_time() {
        let all = Calendar::new(Occasion::Number, -1, 1);
        let rome = rome();
        let moved = |part, to| all.moved(part, SUNDAY, to, &rome);
        assert_eq!(moved(5, 1), Some(SUNDAY - 6 * 86_400));
        assert_eq!(moved(3, 75), Some(SUNDAY + 3_600));
        assert_eq!(moved(1, 1_500), Some(SUNDAY + 1));
        // In summer the clocks are an hour ahead.
        assert_eq!(moved(9, 7), Some(SUNDAY - 153 * 86_400 - 3_600));
        assert_eq!(moved(10, 9_000), None);
        let changes = Calendar::new(Occasion::Changed, -1, 1);
        assert_eq!(changes.moved(5, SUNDAY, 1, &rome), None);
    }
}
