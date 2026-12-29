//! What conditions about the time are set to: from when until when, at which hours and on which days.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// The clocks a condition goes by, if not those of the room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    /// What somebody has called them, such as `Europe/Rome`.
    pub name: String,
    /// The clocks.
    pub clocks: TimeZone,
}

/// Which conditions about the time there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimingKind {
    /// It is between two moments.
    Dates,
    /// It is some time of the day.
    Hours,
    /// It is some day.
    Days,
}

/// When it has to be for a condition to be met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Timing {
    /// Between two moments.
    Dates(DateRange),
    /// At some time of the day.
    Hours(Hours),
    /// On some day.
    Days(Days),
}

/// From one moment until another, both of them included, in seconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DateRange {
    from: i32,
    until: i32,
}

impl DateRange {
    /// The range between two moments. If the second comes before the first there is none.
    ///
    /// Without a second one it has no end, and it is never within that: the clients say that it is open then, but no
    /// hotel has ever taken it for that.
    #[must_use]
    pub fn new(from: i32, until: i32) -> Self {
        let (from, until) = (from.max(0), until.max(0));
        if until > 0 && from > until {
            return Self::default();
        }
        Self { from, until }
    }

    /// When it begins.
    #[must_use]
    pub const fn from(self) -> i32 {
        self.from
    }

    /// When it ends, or 0 if nobody has said.
    #[must_use]
    pub const fn until(self) -> i32 {
        self.until
    }

    /// The numbers on the form, which leaves out an end there is none of, and then a beginning as well.
    #[must_use]
    pub(super) fn numbers(self) -> Vec<i32> {
        match (self.from, self.until) {
            (0, 0) => Vec::new(),
            (from, 0) => vec![from],
            (from, until) => vec![from, until],
        }
    }

    fn holds(self, now: i64) -> bool {
        self.until > 0 && (i64::from(self.from)..=i64::from(self.until)).contains(&now)
    }
}

/// How a part of the time is compared, such as the hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Extent {
    /// It may be any.
    #[default]
    Any,
    /// It is the first number.
    Exactly,
    /// It is from the first number to the second.
    Between,
}

impl Extent {
    /// The one with a number as it is written down. Any other number is for any time.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Exactly,
            2 => Self::Between,
            _ => Self::Any,
        }
    }

    /// The number it is written down by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Any => 0,
            Self::Exactly => 1,
            Self::Between => 2,
        }
    }
}

/// What a part of the time has to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    /// How it is compared with the numbers.
    pub extent: Extent,
    /// The first number, which is remembered though it may be any.
    pub from: u16,
    /// The second.
    pub to: u16,
}

impl Span {
    /// The span between the numbers nearest to these that there are.
    #[must_use]
    pub fn new(extent: Extent, from: i32, to: i32, of: std::ops::RangeInclusive<i32>) -> Self {
        let near = |number: i32| {
            let number = number.clamp(*of.start(), *of.end());
            u16::try_from(number).unwrap_or_default()
        };
        Self {
            extent,
            from: near(from),
            to: near(to),
        }
    }

    /// The same as forms have it, which only say whether it matters.
    #[must_use]
    pub(super) fn chosen(
        matters: bool,
        from: i32,
        to: i32,
        of: std::ops::RangeInclusive<i32>,
    ) -> Self {
        let span = Self::new(Extent::Any, from, to, of);
        let extent = match (matters, span.from == span.to) {
            (false, _) => Extent::Any,
            (true, true) => Extent::Exactly,
            (true, false) => Extent::Between,
        };
        Self { extent, ..span }
    }

    /// Whether it matters.
    #[must_use]
    pub(super) const fn matters(self) -> bool {
        !matches!(self.extent, Extent::Any)
    }

    /// The two numbers as the form has them. It only has a second one where that counts.
    #[must_use]
    pub(super) fn ends(self) -> [i32; 2] {
        let to = match self.extent {
            Extent::Between => self.to,
            Extent::Any | Extent::Exactly => self.from,
        };
        [self.from.into(), to.into()]
    }

    /// Whether some number is within it, as hours are: from ten to five goes through midnight.
    const fn holds_around(self, number: u16) -> bool {
        match self.extent {
            Extent::Any => true,
            Extent::Exactly => number == self.from,
            Extent::Between if self.from <= self.to => number >= self.from && number <= self.to,
            Extent::Between => number >= self.from || number <= self.to,
        }
    }

    /// The same as days are, where it makes no difference which number comes first.
    fn holds(self, number: u16) -> bool {
        match self.extent {
            Extent::Any => true,
            Extent::Exactly => number == self.from,
            Extent::Between => (self.from.min(self.to)..=self.from.max(self.to)).contains(&number),
        }
    }
}

/// Some time of the day.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hours {
    /// The hour.
    pub hour: Span,
    /// The minute.
    pub minute: Span,
    /// The second.
    pub second: Span,
    /// By which clocks, if not by those of the room.
    pub zone: Option<Zone>,
}

impl Hours {
    /// The hours there are, and the minutes and seconds.
    pub const HOURS: std::ops::RangeInclusive<i32> = 0..=23;
    /// See [`HOURS`](Self::HOURS).
    pub const SIXTIETHS: std::ops::RangeInclusive<i32> = 0..=59;

    /// Whether it is so at some time of the day.
    #[must_use]
    pub const fn holds(&self, hour: u16, minute: u16, second: u16) -> bool {
        self.hour.holds_around(hour)
            && self.minute.holds_around(minute)
            && self.second.holds_around(second)
    }
}

/// Some of the days of a week, or of the months of a year, as a bit for each. The first has the second bit, as it is
/// written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticked(u16);

impl Ticked {
    /// All days of a week, of which Monday is the first.
    pub const WEEK: Self = Self(0b1111_1110);
    /// All months of a year.
    pub const YEAR: Self = Self(0b1_1111_1111_1110);

    /// Those of all of them that are ticked, as it is written down.
    #[must_use]
    pub fn stored(number: i32, all: Self) -> Self {
        let number = number & i32::from(all.0);
        Self(u16::try_from(number).unwrap_or_default())
    }

    /// The same as forms have it, where the first has the first bit.
    #[must_use]
    pub(super) fn sent(number: i32, all: Self) -> Self {
        Self::stored(number.wrapping_shl(1), all)
    }

    /// All of them if none is ticked, as it was before that could be meant.
    #[must_use]
    pub const fn or_all(self, all: Self) -> Self {
        if self.0 == 0 { all } else { self }
    }

    /// The number it is written down by.
    #[must_use]
    pub fn number(self) -> i32 {
        self.0.into()
    }

    /// The number forms have.
    #[must_use]
    pub(super) fn on_the_form(self) -> i32 {
        i32::from(self.0 >> 1)
    }

    const fn has(self, which: u16) -> bool {
        self.0 & (1 << which) != 0
    }
}

/// Some days.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Days {
    /// The days of the week. If there are none, it never is one.
    pub weekdays: Ticked,
    /// The day of the month.
    pub day: Span,
    /// The months, the same way.
    pub months: Ticked,
    /// The year.
    pub year: Span,
    /// By which clocks, if not by those of the room.
    pub zone: Option<Zone>,
}

impl Default for Days {
    fn default() -> Self {
        Self {
            weekdays: Ticked::WEEK,
            day: Span {
                extent: Extent::Any,
                from: 1,
                to: 31,
            },
            months: Ticked::YEAR,
            year: Span::default(),
            zone: None,
        }
    }
}

impl Days {
    /// The days a month can have.
    pub const DAYS: std::ops::RangeInclusive<i32> = 1..=31;
    /// The years there are.
    pub const YEARS: std::ops::RangeInclusive<i32> = 0..=9_999;

    /// Whether it is so of a day, `weekday` being 1 for Monday.
    #[must_use]
    pub fn holds(&self, weekday: u16, day: u16, month: u16, year: u16) -> bool {
        self.weekdays.has(weekday)
            && self.months.has(month)
            && self.day.holds(day)
            && self.year.holds(year)
    }
}

impl Timing {
    /// What such a condition is set to that nobody has set.
    #[must_use]
    pub fn fresh(kind: TimingKind) -> Self {
        match kind {
            TimingKind::Dates => Self::Dates(DateRange::default()),
            TimingKind::Hours => Self::Hours(Hours::default()),
            TimingKind::Days => Self::Days(Days::default()),
        }
    }

    /// The kind of condition it is for.
    #[must_use]
    pub const fn kind(&self) -> TimingKind {
        match self {
            Self::Dates(_) => TimingKind::Dates,
            Self::Hours(_) => TimingKind::Hours,
            Self::Days(_) => TimingKind::Days,
        }
    }

    /// Whether it is that time now, `room` being the clocks of the room.
    #[must_use]
    pub fn holds(&self, now: Timestamp, room: &TimeZone) -> bool {
        let there = |zone: &Option<Zone>| {
            let clocks = zone.as_ref().map_or(room, |zone| &zone.clocks);
            clocks.to_datetime(now)
        };
        let whole = |number: i8| u16::try_from(number).unwrap_or_default();
        match self {
            Self::Dates(range) => range.holds(now.as_second()),
            Self::Hours(hours) => {
                let now = there(&hours.zone);
                hours.holds(whole(now.hour()), whole(now.minute()), whole(now.second()))
            }
            Self::Days(days) => {
                let now = there(&days.zone);
                days.holds(
                    whole(now.weekday().to_monday_one_offset()),
                    whole(now.day()),
                    whole(now.month()),
                    u16::try_from(now.year()).unwrap_or_default(),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use jiff::tz::{Offset, TimeZone};

    use super::{DateRange, Days, Extent, Hours, Span, Ticked, Timing, Zone};

    fn between(from: u16, to: u16) -> Span {
        Span {
            extent: Extent::Between,
            from,
            to,
        }
    }

    #[test]
    fn a_range_holds_from_its_first_second_to_its_last() {
        let holds = |from, until, now| DateRange::new(from, until).holds(now);
        for (now, is_so) in [(99, false), (100, true), (200, true), (201, false)] {
            assert_eq!(holds(100, 200, now), is_so, "at {now}");
        }
        assert!(holds(0, 200, 0), "it may begin with the beginning");
    }

    #[test]
    fn a_range_without_an_end_never_holds() {
        let open = DateRange::new(100, 0);
        assert!(!open.holds(150));
        assert_eq!(open.numbers(), [100], "though it is remembered");
        assert_eq!(DateRange::new(200, 100), DateRange::default());
        assert_eq!(DateRange::new(-5, -7).numbers(), Vec::<i32>::new());
        assert_eq!(DateRange::new(-5, 7).numbers(), [0, 7]);
    }

    #[test]
    fn hours_go_through_midnight_and_days_do_not() {
        let night = Hours {
            hour: between(22, 5),
            ..Hours::default()
        };
        for (hour, is_so) in [(21, false), (22, true), (0, true), (5, true), (6, false)] {
            assert_eq!(night.holds(hour, 0, 0), is_so, "at {hour}");
        }
        let days = Days {
            day: between(25, 5),
            ..Days::default()
        };
        for (day, is_so) in [(4, false), (5, true), (25, true), (26, false)] {
            assert_eq!(days.holds(1, day, 1, 2026), is_so, "on the {day}th");
        }
    }

    #[test]
    fn all_parts_of_the_time_have_to_be_right() {
        let hours = Hours {
            hour: between(9, 17),
            minute: Span {
                extent: Extent::Exactly,
                from: 30,
                to: 59,
            },
            ..Hours::default()
        };
        assert!(hours.holds(9, 30, 59));
        assert!(!hours.holds(9, 31, 0));
        assert!(!hours.holds(8, 30, 0));
    }

    #[test]
    fn no_day_is_none_of_the_week() {
        let days = |weekdays, months| Days {
            weekdays: Ticked::sent(weekdays, Ticked::WEEK),
            months: Ticked::sent(months, Ticked::YEAR),
            ..Days::default()
        };
        assert!(days(1, 1).holds(1, 5, 1, 2026), "a Monday in January");
        assert!(!days(1, 1).holds(2, 5, 1, 2026));
        assert!(!days(0, 4_095).holds(1, 5, 1, 2026));
        assert!(days(64, 2_048).holds(7, 5, 12, 2026));
        let none = Ticked::stored(0, Ticked::WEEK);
        assert_eq!(none.or_all(Ticked::WEEK), Ticked::WEEK);
    }

    #[test]
    fn a_box_goes_by_its_own_clocks_if_it_has_any() -> Result<(), jiff::Error> {
        // The last second of a year, by those of the room.
        let now = Timestamp::from_second(1_767_225_599)?;
        let sylvester = |zone| {
            Timing::Days(Days {
                day: Span {
                    extent: Extent::Exactly,
                    from: 31,
                    to: 31,
                },
                zone,
                ..Days::default()
            })
        };
        let east = Zone {
            name: "+14:00".to_owned(),
            clocks: TimeZone::fixed(Offset::from_hours(14)?),
        };
        assert!(sylvester(None).holds(now, &TimeZone::UTC));
        assert!(!sylvester(Some(east)).holds(now, &TimeZone::UTC));
        Ok(())
    }
}
