//! What the hotel says about programs that want the variables of rooms.

use std::ops::RangeInclusive;

use crate::house::Settings;

/// So many within so many thousandths of a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowance {
    /// How many.
    pub most: u32,
    /// Within how long.
    pub within: u32,
}

/// What holds for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCare {
    /// Whether there is any such thing.
    pub is_on: bool,
    /// How much a program may send along, in bytes.
    pub longest_body: usize,
    /// Whether it is counted how much they ask.
    pub is_counted: bool,
    /// How much may be asked from an address.
    pub address: Allowance,
    /// How much may be asked with a key.
    pub key: Allowance,
    /// How much may be changed in a room.
    pub writes: Allowance,
    /// How often an address may be wrong about a key.
    pub failures: Allowance,
    /// For how long nobody listens to it after that, in thousandths of a second.
    pub shuts_out: u32,
    /// How many things a program may want at once.
    pub most_at_once: usize,
    /// How many variables it may take from everybody at once.
    pub most_cleared: usize,
    /// How many there may be on a page.
    pub longest_page: usize,
    /// The pages that may read an answer.
    pub pages: Vec<String>,
}

/// A setting that is a number there is some room for. What is beyond that is as good as not said.
fn within(settings: &Settings, name: &str, usual: u32, bounds: RangeInclusive<u32>) -> u32 {
    let said: i64 = settings.number(name, usual.into());
    let said = u32::try_from(said).ok();
    said.filter(|said| bounds.contains(said)).unwrap_or(usual)
}

fn size(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

impl ApiCare {
    /// What the settings of the hotel say.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        const LONGEST: u32 = 3_600_000;
        const DAY: u32 = 86_400_000;
        let number = |name: &str, usual, bounds| within(settings, name, usual, bounds);
        Self {
            is_on: settings.flag("wired.api.enabled", false),
            longest_body: size(number(
                "wired.api.max_payload_bytes",
                16_384,
                256..=1_048_576,
            )),
            is_counted: settings.flag("wired.api.rate_limit.enabled", true),
            address: Allowance {
                most: number("wired.api.rate_limit.per_ip", 120, 1..=100_000),
                within: number(
                    "wired.api.rate_limit.per_ip.window_ms",
                    10_000,
                    100..=LONGEST,
                ),
            },
            key: Allowance {
                most: number("wired.api.rate_limit.per_key", 60, 1..=100_000),
                within: number(
                    "wired.api.rate_limit.per_key.window_ms",
                    10_000,
                    100..=LONGEST,
                ),
            },
            writes: Allowance {
                most: number("wired.api.rate_limit.room_writes", 200, 1..=100_000),
                within: number(
                    "wired.api.rate_limit.room_writes.window_ms",
                    10_000,
                    100..=LONGEST,
                ),
            },
            failures: Allowance {
                most: number("wired.api.auth_fail.max", 10, 1..=10_000),
                within: number("wired.api.auth_fail.window_ms", 60_000, 1_000..=DAY),
            },
            shuts_out: number("wired.api.auth_fail.block_ms", 300_000, 1_000..=DAY),
            most_at_once: size(number("wired.api.batch.max", 100, 1..=1_000)),
            most_cleared: size(number("wired.api.bulk_delete.max", 20, 1..=200)),
            longest_page: size(number("wired.api.page_size.max", 100, 1..=1_000)),
            pages: pages(&settings.text("wired.api.cors.origins", "*")),
        }
    }

    /// The page an answer says may read it, `page` being the one that asks. There is none if it may not.
    #[must_use]
    pub fn reader<'a>(&self, page: Option<&'a str>) -> Option<&'a str> {
        if self.pages.iter().any(|one| one == "*") {
            return Some("*");
        }
        let page = page?;
        let presented = bare(page);
        let host = presented.split_once("://");
        let is_it = |one: &String| {
            let one = bare(one);
            if one.contains("://") {
                return one.eq_ignore_ascii_case(presented);
            }
            host.is_some_and(|(scheme, host)| {
                let is_web = ["http", "https"]
                    .iter()
                    .any(|web| scheme.eq_ignore_ascii_case(web));
                is_web && one.eq_ignore_ascii_case(host)
            })
        };
        self.pages.iter().any(is_it).then_some(page)
    }
}

/// Pages with a comma between each and the next.
fn pages(said: &str) -> Vec<String> {
    let pages = said.split(',').map(str::trim);
    pages
        .filter(|page| !page.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A page without what may stand around it.
fn bare(page: &str) -> &str {
    let page = page.trim();
    page.strip_suffix('/').unwrap_or(page)
}

#[cfg(test)]
mod tests {
    use super::{ApiCare, Settings};

    fn care(settings: &[(&str, &str)]) -> ApiCare {
        let settings = settings.iter();
        let settings = settings.map(|&(name, value)| (name.to_owned(), value.to_owned()));
        ApiCare::new(&Settings::new(settings.collect()))
    }

    #[test]
    fn it_is_off_unless_somebody_says_so() {
        assert!(!care(&[]).is_on);
        assert!(care(&[("wired.api.enabled", "1")]).is_on);
    }

    #[test]
    fn what_is_out_of_bounds_is_as_good_as_not_said() {
        let care = care(&[
            ("wired.api.batch.max", "0"),
            ("wired.api.page_size.max", "-3"),
            ("wired.api.bulk_delete.max", "200"),
            ("wired.api.max_payload_bytes", "9999999"),
        ]);
        let said = (
            care.most_at_once,
            care.longest_page,
            care.most_cleared,
            care.longest_body,
        );
        assert_eq!(said, (100, 100, 200, 16_384));
    }

    #[test]
    fn a_page_is_named_with_or_without_how_it_is_reached() {
        let care = care(&[(
            "wired.api.cors.origins",
            "one.example, https://two.example/",
        )]);
        for page in [
            "http://one.example",
            "https://ONE.example/",
            "https://two.example",
        ] {
            assert_eq!(care.reader(Some(page)), Some(page));
        }
        for page in [
            "http://two.example",
            "file://one.example",
            "one.example",
            "null",
        ] {
            assert_eq!(care.reader(Some(page)), None, "{page}");
        }
        assert_eq!(care.reader(None), None);
    }

    #[test]
    fn anybody_may_read_an_answer_unless_somebody_says_who() {
        assert_eq!(care(&[]).reader(None), Some("*"));
        assert_eq!(
            care(&[("wired.api.cors.origins", "")]).reader(Some("http://x")),
            None
        );
    }
}
