//! Writing down when something was, for people to read.

use std::fmt::Write;

use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone, TimeZoneDatabase};

/// The clocks that go by some name: that of a place, such as `Europe/Rome`, or how far they are from UTC, such as `+02:00`
/// or `GMT+2`, which is to the east. Those of a place nobody knows are set to UTC.
#[must_use]
pub fn zone(name: &str) -> TimeZone {
    let name = name.trim();
    let zone = place(name).or_else(|| offset(name));
    zone.unwrap_or(TimeZone::UTC)
}

/// The same for somebody who may be told that there is no such place. Capitals have to be right.
#[must_use]
pub fn known_zone(name: &str) -> Option<TimeZone> {
    if matches!(name, "Z" | "UT") {
        return Some(TimeZone::UTC);
    }
    let zone = place(name);
    let zone = zone.filter(|zone| !zone.is_unknown() && zone.iana_name() == Some(name));
    zone.or_else(|| offset(name))
}

/// The clocks of a place. Some systems leave out the names of old, such as `EST5EDT`, so whatever they do not know is looked up
/// in the table that comes with the hotel.
fn place(name: &str) -> Option<TimeZone> {
    let zone = TimeZone::get(name).ok();
    zone.or_else(|| TimeZoneDatabase::bundled().get(name).ok())
}

fn offset(name: &str) -> Option<TimeZone> {
    let mut prefixes = ["GMT", "UTC", "UT"].iter();
    let written = prefixes.find_map(|prefix| name.strip_prefix(prefix));
    let written = written.unwrap_or(name);
    let (is_west, digits) = match written.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, written.strip_prefix('+')?),
    };
    let has_whole_parts = |digits: &str| digits.split(':').all(|part| part.len() == 2);
    if digits.contains(':') && !has_whole_parts(digits) {
        return None;
    }
    let digits = digits.replace(':', "");
    if !digits.bytes().all(|digit| digit.is_ascii_digit()) || digits.len() > 6 {
        return None;
    }
    // A single digit is an hour. Otherwise there are two for each of the hours, the minutes and the seconds.
    let digits = if digits.len() == 1 {
        format!("0{digits}")
    } else {
        digits
    };
    let part = |from: usize| match digits.get(from..) {
        None | Some("") => Some(0),
        Some(rest) => rest.get(..2)?.parse::<i32>().ok(),
    };
    let (hours, minutes, seconds) = (part(0)?, part(2)?, part(4)?);
    if digits.is_empty() || minutes > 59 || seconds > 59 {
        return None;
    }
    let east = hours * 3_600 + minutes * 60 + seconds;
    let east = if is_west { -east } else { east };
    // Nowhere are clocks more than 18 hours away.
    let offset = (east.abs() <= 18 * 3_600).then(|| Offset::from_seconds(east).ok());
    offset.flatten().map(TimeZone::fixed)
}

/// How a hotel writes the date and the time.
///
/// It is a pattern of the kind Java has: `yyyy`, `MM`, `dd`, `HH`, `mm` and `ss` stand for the year,
/// the month, the day, the hour, the minute and the second, with as many digits as there are letters,
/// and everything else for itself.
///
/// The pattern hotels come with is `yyyy-mm-dd HH:mm`, which means the month and says the minute
/// twice. The reference implementation writes the minute twice. Here an `m` is a minute after an
/// hour, and a month anywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateFormat(String);

impl Default for DateFormat {
    fn default() -> Self {
        Self::new("yyyy-MM-dd HH:mm")
    }
}

impl DateFormat {
    /// This way of writing it.
    #[must_use]
    pub fn new(pattern: impl Into<String>) -> Self {
        Self(pattern.into())
    }

    /// Writes when something was, in seconds since 1970, as the clocks in `timezone` had it. Where
    /// nobody knows of such a place they are set to UTC.
    #[must_use]
    pub fn write(&self, at: i64, timezone: &str) -> String {
        let timezone = zone(timezone);
        let at = Timestamp::from_second(at)
            .unwrap_or_default()
            .to_zoned_datetime(timezone);

        let mut written = String::with_capacity(self.0.len());
        let mut is_after_hour = false;
        let mut rest = self.0.as_str();
        while let Some(letter) = rest.chars().next() {
            let after = rest.trim_start_matches(letter);
            let digits = rest.len().saturating_sub(after.len());
            let number = match letter {
                'y' => Some(i32::from(at.year())),
                'd' => Some(i32::from(at.day())),
                'H' => Some(i32::from(at.hour())),
                'm' if is_after_hour => Some(i32::from(at.minute())),
                'M' | 'm' => Some(i32::from(at.month())),
                's' => Some(i32::from(at.second())),
                _ => None,
            };
            match number {
                Some(number) => {
                    is_after_hour = letter == 'H';
                    let number = if letter == 'y' && digits == 2 {
                        number.rem_euclid(100)
                    } else {
                        number
                    };
                    // Writing to a text cannot fail.
                    let _ = write!(written, "{number:0digits$}");
                }
                None => written.push_str(rest.strip_suffix(after).unwrap_or(rest)),
            }
            rest = after;
        }
        written
    }

    /// Writes when something was as Java does by itself: `Sun Jul 05 21:15:07 UTC 2026`.
    #[must_use]
    pub fn long(at: i64, timezone: &str) -> String {
        let timezone = zone(timezone);
        let at = Timestamp::from_second(at).unwrap_or_default();
        at.to_zoned_datetime(timezone)
            .strftime("%a %b %d %H:%M:%S %Z %Y")
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::{DateFormat, known_zone, zone};

    /// The fifth of July 2026, a quarter past nine and seven seconds in the evening, in London an
    /// hour later.
    const EVENING: i64 = 1_783_286_107;

    #[test]
    fn a_date_is_written_as_the_hotel_likes_it() {
        let written = |pattern: &str| DateFormat::new(pattern).write(EVENING, "UTC");
        assert_eq!(written("yyyy-MM-dd HH:mm"), "2026-07-05 21:15");
        assert_eq!(written("d/M/yy, HH:mm:ss"), "5/7/26, 21:15:07");
        assert_eq!(written(""), "");
    }

    #[test]
    fn the_pattern_hotels_come_with_says_the_month() {
        let written = DateFormat::new("yyyy-mm-dd HH:mm").write(EVENING, "UTC");
        assert_eq!(written, "2026-07-05 21:15");
        let written = DateFormat::new("HH:mm dd-mm").write(EVENING, "UTC");
        assert_eq!(written, "21:15 05-07");
    }

    #[test]
    fn a_date_is_written_as_java_does_by_itself() {
        let written = |timezone| DateFormat::long(EVENING, timezone);
        assert_eq!(written("UTC"), "Sun Jul 05 21:15:07 UTC 2026");
        assert_eq!(written("Europe/Amsterdam"), "Sun Jul 05 23:15:07 CEST 2026");
    }

    #[test]
    fn clocks_are_known_by_a_place_or_by_how_far_they_are_from_utc() {
        let away = |name| zone(name).to_offset(Timestamp::UNIX_EPOCH).seconds();
        for name in [
            "Europe/Rome",
            " Europe/Rome ",
            "GMT+1",
            "UTC+01",
            "UT+01:00",
            "+1",
            "+0100",
            "+01:00:00",
        ] {
            assert_eq!(away(name), 3_600, "{name}");
        }
        assert_eq!(away("-02:30"), -9_000);
        for name in [
            "",
            "+",
            "+19",
            "+123",
            "+1:x",
            "GMT+-1",
            "Middle-earth/Shire",
        ] {
            assert_eq!(away(name), 0, "{name}");
        }
    }

    #[test]
    fn a_zone_is_only_known_by_its_right_name() {
        for name in [
            "EST5EDT",
            "GMT0",
            "US/Pacific",
            "Europe/Rome",
            "Z",
            "UT",
            "GMT",
            "+05:30",
            "UTC-3",
            "+18",
        ] {
            assert!(known_zone(name).is_some(), "{name:?}");
        }
        for name in [
            "",
            "europe/rome",
            " Europe/Rome",
            "z",
            "+0:200",
            "+1:00",
            "+19",
            "Middle-earth/Shire",
        ] {
            assert!(known_zone(name).is_none(), "{name:?}");
        }
    }

    #[test]
    fn clocks_differ_from_place_to_place() {
        let written = |timezone| DateFormat::default().write(EVENING, timezone);
        assert_eq!(written("Europe/London"), "2026-07-05 22:15");
        assert_eq!(written("Asia/Tokyo"), "2026-07-06 06:15");
        assert_eq!(written("Middle-earth/Shire"), "2026-07-05 21:15");
    }
}
