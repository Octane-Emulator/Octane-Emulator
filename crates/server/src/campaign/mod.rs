//! The campaigns of the hotel: one row starts and stops the quests and the reward tracks that carry its code together.
//!
//! They are in `campaign_schedule`. A code without a row there changes nothing, and in a hotel whose database is older than
//! that table no code has one. The calendars with doors are something else, see [`calendar`](crate::calendar).

pub(crate) mod table;

use std::collections::BTreeMap;

/// From when and until when something is there, in seconds since 1970. Either is 0 where nothing is said of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Window {
    /// From when it is.
    pub starts_at: i64,
    /// From when it no longer is.
    pub ends_at: i64,
}

impl Window {
    /// The part that both have.
    #[must_use]
    pub fn within(self, outer: Self) -> Self {
        let ends_at = match (self.ends_at, outer.ends_at) {
            (..=0, end) | (end, ..=0) => end,
            (own, outer) => own.min(outer),
        };
        Self {
            starts_at: self.starts_at.max(outer.starts_at).max(0),
            ends_at: ends_at.max(0),
        }
    }
}

/// One campaign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Campaign {
    /// Whether it is there at all. What belongs to one that is not is not there either.
    pub is_on: bool,
    /// When it is.
    pub window: Window,
}

impl Campaign {
    /// When something that belongs to it is there, which says this of itself. `None` while the campaign is off.
    #[must_use]
    pub fn limit(self, own: Window) -> Option<Window> {
        self.is_on.then(|| own.within(self.window))
    }
}

/// The campaigns there are, by their codes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Schedule(BTreeMap<String, Campaign>);

/// Capital letters in a code and spaces around it do not count.
fn key(code: &str) -> String {
    code.trim().to_lowercase()
}

impl FromIterator<(String, Campaign)> for Schedule {
    fn from_iter<I: IntoIterator<Item = (String, Campaign)>>(campaigns: I) -> Self {
        let campaigns = campaigns.into_iter();
        Self(campaigns.map(|(code, its)| (key(&code), its)).collect())
    }
}

impl Schedule {
    /// The campaign with this code, if it has a row.
    #[must_use]
    pub fn of(&self, code: &str) -> Option<Campaign> {
        self.0.get(&key(code)).copied()
    }

    /// The same for a quest of the calendar of a season. Those have a campaign for each day, with its number behind the code,
    /// and a row without a number is for all days that have none of their own.
    #[must_use]
    pub fn of_season(&self, code: &str) -> Option<Campaign> {
        self.of(code).or_else(|| {
            let code = key(code);
            let (season, day) = code.rsplit_once('_')?;
            let is_day = !day.is_empty() && day.bytes().all(|b| b.is_ascii_digit());
            self.of(season).filter(|_| is_day)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Campaign, Schedule, Window};

    const fn window(starts_at: i64, ends_at: i64) -> Window {
        Window { starts_at, ends_at }
    }

    #[test]
    fn what_belongs_to_a_campaign_is_there_when_both_are() {
        let both = |own: Window, outer| own.within(outer);
        assert_eq!(both(window(0, 0), window(5, 9)), window(5, 9));
        assert_eq!(both(window(6, 8), window(5, 9)), window(6, 8));
        assert_eq!(both(window(3, 12), window(5, 9)), window(5, 9));
        assert_eq!(both(window(3, 12), window(0, 0)), window(3, 12));
        assert_eq!(both(window(-3, -1), window(0, 0)), window(0, 0));
    }

    #[test]
    fn a_season_has_one_row_for_all_its_days() {
        let campaign = |ends_at| Campaign {
            is_on: ends_at != 3,
            window: window(0, ends_at),
        };
        let rows = [("Winter ", 1), ("winter_2", 2), ("off", 3)];
        let schedule: Schedule = rows
            .map(|(code, end)| (code.to_owned(), campaign(end)))
            .into_iter()
            .collect();
        let end = |found: Option<Campaign>| found.map(|its| its.window.ends_at);
        assert_eq!(end(schedule.of("WINTER")), Some(1));
        assert_eq!(end(schedule.of("winter_1")), None);
        assert_eq!(end(schedule.of_season("winter_1")), Some(1));
        assert_eq!(end(schedule.of_season("winter_2")), Some(2));
        assert_eq!(end(schedule.of_season("winter_")), None);
        assert_eq!(end(schedule.of_season("winter_x")), None);
        let off = schedule.of("off").unwrap_or_else(|| unreachable!());
        assert_eq!(off.limit(window(0, 0)), None);
    }
}
