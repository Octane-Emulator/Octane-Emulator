//! A calendar with a door for each day, and something behind each.
//!
//! A [`Campaign`] begins at some moment, and a door opens every 24 hours after that. Somebody may be up to two days late
//! when doors close again. What is behind a door is what is set for that day, or any of what is set for no day.

pub mod packet;
pub mod records;
mod table;

use crate::furniture::{Article, Catalogue};
use crate::house::Settings;

/// Whoever holds this opens other calendars than the one the hotel shows.
pub const STAFF: &str = "cmd_calendar_staff";
/// Whoever holds this opens doors at other times.
pub const FORCES: &str = "acc_calendar_force";

const A_DAY: i64 = 86_400;
/// For how many days a door stays open where they close.
const LATE: i32 = 2;

/// What the hotel's settings say of it.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarCare {
    /// Whether there is any.
    pub is_on: bool,
    /// The one everybody sees.
    pub campaign: String,
    /// How many times as many duckets there are behind a door for whoever is in the club.
    pub in_club: f64,
    /// The offers of the shop that are held out one a day, by their numbers.
    pub offers: String,
}

impl Default for CalendarCare {
    fn default() -> Self {
        Self {
            is_on: false,
            campaign: String::new(),
            in_club: 2.0,
            offers: String::new(),
        }
    }
}

impl CalendarCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let usual = Self::default();
        Self {
            is_on: settings.flag("hotel.calendar.enabled", usual.is_on),
            campaign: settings.text("hotel.calendar.default", &usual.campaign),
            in_club: settings.number("hotel.calendar.pixels.hc_modifier", usual.in_club),
            offers: settings.text("seasonalcalendar.dailyoffer.items", &usual.offers),
        }
    }

    /// Whether somebody may open doors of a campaign of this name.
    #[must_use]
    pub fn opens(&self, campaign: &str, is_staff: bool) -> bool {
        self.is_on && (is_staff || self.campaign == campaign)
    }

    /// The offer of the shop that is held out on a day.
    #[must_use]
    pub fn offer(&self, now: i64) -> Option<i32> {
        if self.offers.trim().is_empty() {
            return None;
        }
        // What is empty at the end does not count, as in the reference implementation.
        let offers: Vec<&str> = self.offers.trim_end_matches(',').split(',').collect();
        let days = i64::try_from(offers.len()).ok()?;
        let today = now.div_euclid(A_DAY).checked_rem_euclid(days)?;
        let offer = offers.get(usize::try_from(today).ok()?)?;
        offer.trim().parse().ok().filter(|&offer: &i32| offer > 0)
    }
}

/// Something behind a door.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reward {
    /// Which.
    pub id: i32,
    /// The day it is for, counted from one, or 0 for any.
    pub day: i32,
    /// What it is called, with places for what it holds.
    pub name: String,
    /// Where its picture is.
    pub image: String,
    /// How many credits it holds.
    pub credits: i32,
    /// How many duckets.
    pub duckets: i32,
    /// How many points.
    pub points: i32,
    /// Of which kind.
    pub currency: i32,
    /// The badge, or nothing.
    pub badge: String,
    /// The piece of furniture, or 0.
    pub item: i32,
    /// The club it lets somebody in, or nothing.
    pub club: Option<String>,
    /// For how many days.
    pub club_days: i32,
}

impl Reward {
    fn article<'a>(&self, catalogue: &'a Catalogue) -> Option<&'a Article> {
        catalogue.article(self.item).filter(|_| self.item > 0)
    }

    /// How many duckets somebody finds in it.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "what is behind the point is to go, and what is too large to be as large as can be"
    )]
    pub fn duckets_for(&self, times: f64) -> i32 {
        (f64::from(self.duckets) * times) as i32
    }
}

/// A door somebody has opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    /// Which, counted from nothing.
    pub day: i32,
    /// What was behind it.
    pub reward: i32,
}

/// A calendar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Campaign {
    /// Which.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What it looks like.
    pub image: String,
    /// When its first door opens, in seconds since 1970.
    pub since: i64,
    /// How many doors it has.
    pub days: i32,
    /// Whether doors close again.
    pub closes: bool,
    /// What there is behind them, by number.
    pub rewards: Vec<Reward>,
}

impl Campaign {
    /// Which day it is: 0 on the first.
    #[must_use]
    pub fn day(&self, now: i64) -> i32 {
        let days = now.saturating_sub(self.since).div_euclid(A_DAY);
        i32::try_from(days).unwrap_or(if days < 0 { i32::MIN } else { i32::MAX })
    }

    /// Whether it is on. It is for one day longer than it has doors.
    #[must_use]
    pub fn is_on(&self, now: i64) -> bool {
        (0..=self.days).contains(&self.day(now))
    }

    /// What is behind a door that can be opened now. `chance` picks one of so many.
    pub fn behind(
        &self,
        day: i32,
        now: i64,
        is_forced: bool,
        chance: impl FnOnce(usize) -> usize,
    ) -> Option<&Reward> {
        if !(0..self.days).contains(&day) || !self.is_on(now) {
            return None;
        }
        let late = self.day(now).saturating_sub(day);
        let is_open = late >= 0 && (late <= LATE || !self.closes);
        if !is_open && !is_forced {
            return None;
        }
        let for_day = |day| -> Vec<&Reward> {
            let rewards = self.rewards.iter();
            rewards.filter(|reward| reward.day == day).collect()
        };
        let mut rewards = for_day(day.saturating_add(1));
        if rewards.is_empty() {
            rewards = for_day(0);
        }
        if rewards.is_empty() {
            tracing::warn!(campaign = self.name, day, "there is nothing behind a door");
            return None;
        }
        rewards.get(chance(rewards.len())).copied()
    }

    /// What was behind a door. When that is gone, it is what is set for the day now.
    fn was_behind(&self, opened: Opened) -> Option<&Reward> {
        let by_day = |reward: &&Reward| reward.day == opened.day.saturating_add(1);
        self.rewards
            .iter()
            .find(|reward| reward.id == opened.reward)
            .or_else(|| self.rewards.iter().find(by_day))
    }

    /// The doors that are closed for good, for somebody who has opened these.
    fn closed(&self, now: i64, opened: &[Opened]) -> Vec<i32> {
        if !self.closes {
            return Vec::new();
        }
        let today = self.day(now);
        (0..self.days)
            .filter(|day| !(0..=LATE).contains(&today.saturating_sub(*day)))
            .filter(|day| opened.iter().all(|opened| opened.day != *day))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{A_DAY, CalendarCare, Campaign, Reward};

    #[test]
    fn a_door_stays_open_for_two_days_where_they_close() {
        let reward = |id, day| Reward {
            id,
            day,
            ..Reward::default()
        };
        let campaign = Campaign {
            days: 5,
            closes: true,
            rewards: vec![reward(1, 0), reward(2, 2)],
            ..Campaign::default()
        };
        let behind = |day, today, is_forced| {
            let reward = campaign.behind(day, A_DAY * today + 5, is_forced, |_| 0);
            reward.map(|reward| reward.id)
        };
        assert_eq!(behind(1, 0, false), None);
        assert_eq!(behind(1, 1, false), Some(2));
        assert_eq!(behind(1, 3, false), Some(2));
        assert_eq!(behind(1, 4, false), None);
        assert_eq!(behind(1, 4, true), Some(2));
        assert_eq!(behind(4, 5, false), Some(1));
        assert_eq!(behind(4, 6, true), None);
        assert_eq!(behind(-1, 0, true), None);
        assert_eq!(behind(5, 5, true), None);
    }

    #[test]
    fn an_offer_is_held_out_every_day() {
        let care = |offers: &str| CalendarCare {
            offers: offers.to_owned(),
            ..CalendarCare::default()
        };
        let days = care("4, 5 ,x,");
        assert_eq!(
            [0, 1, 2, 3].map(|day| days.offer(day * A_DAY)),
            [Some(4), Some(5), None, Some(4)]
        );
        assert_eq!(care(" ").offer(0), None);
        assert_eq!(care(",").offer(0), None);
    }
}
