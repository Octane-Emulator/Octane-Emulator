//! Writing down when something was, for people to read.

use std::fmt::Write;

use jiff::Timestamp;
use jiff::tz::TimeZone;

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
        let timezone = TimeZone::get(timezone).unwrap_or(TimeZone::UTC);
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
        let timezone = TimeZone::get(timezone).unwrap_or(TimeZone::UTC);
        let at = Timestamp::from_second(at).unwrap_or_default();
        at.to_zoned_datetime(timezone)
            .strftime("%a %b %d %H:%M:%S %Z %Y")
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::DateFormat;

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
    fn clocks_differ_from_place_to_place() {
        let written = |timezone| DateFormat::default().write(EVENING, timezone);
        assert_eq!(written("Europe/London"), "2026-07-05 22:15");
        assert_eq!(written("Asia/Tokyo"), "2026-07-06 06:15");
        assert_eq!(written("Middle-earth/Shire"), "2026-07-05 21:15");
    }
}
