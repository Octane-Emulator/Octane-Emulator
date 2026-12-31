//! Quests: something to do so many times, for a reward.
//!
//! Most stand in a row, which is called a campaign: there is always one of each that somebody can take, and the next is
//! there once they have completed it. Those of the day stand apart from that, and are there again the next day. People are
//! on one quest at a time. How far they are with the others is kept.
//!
//! Which there are is in `quests`, and how far people are in `users_quests`.

pub mod packet;
pub(crate) mod table;

use std::collections::BTreeMap;
use std::sync::Arc;

use octane_game::{Assignment, Goal, OpenTo, QuestHeadway};

use crate::purse::{Booked, Booking, Currency};
use crate::shop::NewBadge;

const SECONDS_IN_A_DAY: i64 = 86_400;

/// Something to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quest {
    /// Its number.
    pub id: i32,
    /// The campaign it is in.
    pub campaign: String,
    /// What it is called there. Clients look up the rest by both.
    pub code: String,
    /// What chain it is in, for clients that show one.
    pub chain: String,
    /// The lower, the sooner it comes.
    pub order: i32,
    /// What there is to do.
    pub goal: Goal,
    /// How many times.
    pub needed: i32,
    /// What the reward is of.
    pub currency: Currency,
    /// How much that is.
    pub reward: i32,
    /// The badge there is for it as well, or nothing.
    pub badge: String,
    /// Whether it is one of the easy ones, for those of the day.
    pub is_easy: bool,
    /// Whether it is one of the day, and in no campaign.
    pub is_daily: bool,
    /// For how many seconds somebody is on it who takes it, if it belongs to a season. It is 0 for one that does not.
    pub lasts: i32,
    /// The page of the shop clients open for it.
    pub page: String,
    /// Which picture there is of it.
    pub image: String,
    /// From when it can be taken, in seconds since 1970, or 0.
    pub starts_at: i64,
    /// From when it no longer can, or 0.
    pub ends_at: i64,
    /// The rooms in which wired may get people further with it.
    pub open_to: OpenTo,
}

impl Quest {
    /// Whether it belongs to a season.
    #[must_use]
    pub const fn is_seasonal(&self) -> bool {
        self.lasts > 0
    }

    /// Whether its time is over.
    #[must_use]
    pub const fn has_ended(&self, now: i64) -> bool {
        self.ends_at > 0 && now >= self.ends_at
    }

    /// What a room has to know of it.
    #[must_use]
    pub fn assignment(&self) -> Assignment {
        Assignment {
            id: self.id,
            campaign: self.campaign.clone(),
            code: self.code.clone(),
            chain: self.chain.clone(),
            order: self.order,
            is_daily: self.is_daily,
            needed: self.needed,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            open_to: self.open_to.clone(),
        }
    }

    /// Whether it can be taken.
    #[must_use]
    pub const fn is_open(&self, now: i64) -> bool {
        now >= self.starts_at && !self.has_ended(now)
    }

    /// What clients call what there is to do.
    const fn kind(&self) -> &'static str {
        match self.goal {
            Goal::PlaceFurniture => "PLACE_ITEM",
            goal => goal.name(),
        }
    }
}

/// How far somebody is with a quest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pursuit {
    /// How many times they have done it.
    pub progress: i32,
    /// Whether they are on it.
    pub is_accepted: bool,
    /// When they last took it, in seconds since 1970, or 0.
    pub accepted_at: i64,
    /// When they completed it, or 0.
    pub completed_at: i64,
}

impl Pursuit {
    /// What a room has to know of it.
    #[must_use]
    pub const fn headway(self) -> QuestHeadway {
        QuestHeadway {
            progress: self.progress,
            is_accepted: self.is_accepted,
            accepted_at: self.accepted_at,
            completed_at: self.completed_at,
        }
    }

    /// Whether they have completed it.
    #[must_use]
    pub const fn is_completed(self) -> bool {
        self.completed_at > 0
    }

    /// Whether they did so today, as the clock goes in Greenwich.
    #[must_use]
    pub const fn is_completed_today(self, now: i64) -> bool {
        self.is_completed() && self.completed_at >= now - now.rem_euclid(SECONDS_IN_A_DAY)
    }

    /// Whether this stands, whatever somebody is said to have come to who was thought not to have completed it. One of the day
    /// they can take again on a later one.
    #[must_use]
    pub const fn stands_against(self, later: Self, is_daily: bool) -> bool {
        self.is_completed() && (!is_daily || self.is_completed_today(later.accepted_at))
    }
}

/// How far somebody is with all quests they ever took, by the numbers of those.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pursuits(pub BTreeMap<i32, Pursuit>);

impl Pursuits {
    /// How far they are with this one.
    #[must_use]
    pub fn of(&self, quest: i32) -> Pursuit {
        self.0.get(&quest).copied().unwrap_or_default()
    }

    /// The one they are on.
    #[must_use]
    pub fn accepted(&self) -> Option<i32> {
        let is_on =
            |(_, pursuit): &(&i32, &Pursuit)| pursuit.is_accepted && !pursuit.is_completed();
        self.0.iter().find(is_on).map(|(&quest, _)| quest)
    }

    fn completed(&self, quests: &[Arc<Quest>]) -> usize {
        let is_done = |quest: &&Arc<Quest>| self.of(quest.id).is_completed();
        quests.iter().filter(is_done).count()
    }
}

/// All quests there are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Quests {
    all: BTreeMap<i32, Arc<Quest>>,
    /// Those of each campaign, one after the other. The campaigns are as they were read.
    campaigns: Vec<(String, Vec<Arc<Quest>>)>,
    /// Those of the day.
    daily: Vec<Arc<Quest>>,
}

impl FromIterator<Quest> for Quests {
    fn from_iter<I: IntoIterator<Item = Quest>>(quests: I) -> Self {
        let mut known = Self::default();
        for quest in quests {
            let quest = Arc::new(quest);
            known.all.insert(quest.id, Arc::clone(&quest));
            if quest.is_daily {
                known.daily.push(quest);
                continue;
            }
            let campaign = known
                .campaigns
                .iter_mut()
                .find(|(name, _)| *name == quest.campaign);
            if let Some((_, chain)) = campaign {
                chain.push(quest);
            } else {
                let name = quest.campaign.clone();
                known.campaigns.push((name, vec![quest]));
            }
        }
        let chains = known.campaigns.iter_mut().map(|(_, chain)| chain);
        for chain in chains.chain([&mut known.daily]) {
            chain.sort_by_key(|quest| (quest.order, quest.id));
        }
        known
    }
}

/// An entry of a list of quests, as clients show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<'a> {
    campaign: &'a str,
    /// How many of the campaign they have completed, or, of those of the day, today.
    completed: usize,
    count: usize,
    order: i32,
    /// The quest, unless there is none left in the campaign.
    quest: Option<(&'a Quest, Pursuit)>,
    /// For how long the quest is still there, if it belongs to a season.
    left: i64,
}

impl Quests {
    /// The one of this number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Arc<Quest>> {
        self.all.get(&id)
    }

    /// What rooms have to know of all of them.
    pub fn assignments(&self) -> impl Iterator<Item = Assignment> {
        self.all.values().map(|quest| quest.assignment())
    }

    fn chain(&self, campaign: &str) -> &[Arc<Quest>] {
        let chain = self.campaigns.iter().find(|(name, _)| name == campaign);
        chain.map_or(&[], |(_, chain)| chain)
    }

    /// The one of a campaign that somebody can take: the first that they have not completed. What has ended before they did
    /// is missed, and for what has not started they have to wait.
    #[must_use]
    pub fn current(&self, campaign: &str, pursuits: &Pursuits, now: i64) -> Option<&Arc<Quest>> {
        next(self.chain(campaign), pursuits, now)
    }

    /// Whether somebody can take this one.
    #[must_use]
    pub fn can_take(&self, quest: &Quest, pursuits: &Pursuits, now: i64) -> bool {
        if quest.is_daily {
            quest.is_open(now) && !pursuits.of(quest.id).is_completed_today(now)
        } else {
            self.current(&quest.campaign, pursuits, now)
                .is_some_and(|current| current.id == quest.id)
        }
    }

    /// The one somebody goes on with when they are on none: the next of the campaign in which they completed one last. One of
    /// the day or of a season is not taken by itself.
    #[must_use]
    pub fn next_after_last(&self, pursuits: &Pursuits, now: i64) -> Option<&Arc<Quest>> {
        let completed = pursuits.0.iter().filter(|(_, how)| how.is_completed());
        let completed = completed.filter_map(|(id, how)| Some((how, self.get(*id)?)));
        let last = completed
            .filter(|(_, quest)| !quest.is_daily && !quest.is_seasonal())
            .max_by_key(|(how, quest)| (how.completed_at, quest.order))?;
        self.current(&last.1.campaign, pursuits, now)
            .filter(|next| !next.is_seasonal())
    }

    /// Those of the day that somebody can still take.
    fn open_today(&self, is_easy: bool, pursuits: &Pursuits, now: i64) -> Vec<&Arc<Quest>> {
        let daily = self.daily.iter().filter(|quest| quest.is_easy == is_easy);
        daily
            .filter(|quest| self.can_take(quest, pursuits, now))
            .collect()
    }

    /// The one of the day that is shown to somebody who wants to see the so manieth of the easy or the hard ones, with how
    /// many there are of both. If they are on one, it is that.
    #[must_use]
    pub fn of_today(
        &self,
        (is_easy, index): (bool, i32),
        pursuits: &Pursuits,
        now: i64,
    ) -> (Option<&Arc<Quest>>, [usize; 2]) {
        let [easy, hard] = [true, false].map(|is_easy| self.open_today(is_easy, pursuits, now));
        let pool = if is_easy { &easy } else { &hard };
        let tracked = pursuits.accepted().and_then(|id| self.get(id));
        let tracked = tracked.filter(|quest| quest.is_daily);
        let index = usize::try_from(index).unwrap_or(0);
        let picked = index.checked_rem(pool.len());
        let picked = picked.and_then(|index| pool.get(index).copied());
        (tracked.or(picked), [easy.len(), hard.len()])
    }

    /// A quest as somebody is shown it.
    #[must_use]
    pub fn show<'a>(&self, quest: &'a Quest, pursuits: &Pursuits, now: i64) -> Shown<'a> {
        let (completed, count) = if quest.is_daily {
            let done = |quest: &&Arc<Quest>| pursuits.of(quest.id).is_completed_today(now);
            (self.daily.iter().filter(done).count(), self.daily.len())
        } else {
            let chain = self.chain(&quest.campaign);
            (pursuits.completed(chain), chain.len())
        };
        let how = pursuits.of(quest.id);
        let lasts = i64::from(quest.lasts);
        let left = if quest.ends_at > 0 {
            quest.ends_at.saturating_sub(now).max(0)
        } else if !how.is_accepted || how.accepted_at < 1 {
            lasts
        } else {
            lasts
                .saturating_sub(now.saturating_sub(how.accepted_at))
                .max(0)
        };
        Shown {
            campaign: &quest.campaign,
            completed,
            count,
            order: quest.order,
            quest: Some((quest, how)),
            left,
        }
    }

    /// What somebody is shown of each campaign, be it of those of a season or of the others: the quest they can take, or that
    /// they have completed all.
    #[must_use]
    pub fn list(&self, is_seasonal: bool, pursuits: &Pursuits, now: i64) -> Vec<Shown<'_>> {
        let campaigns = self.campaigns.iter();
        let entries = campaigns.filter_map(|(campaign, chain)| {
            if let Some(quest) = next(chain, pursuits, now) {
                let is_shown = quest.is_seasonal() == is_seasonal;
                return is_shown.then(|| self.show(quest, pursuits, now));
            }
            let is_of_season = chain.iter().any(|quest| quest.is_seasonal());
            let is_done = pursuits.completed(chain) == chain.len();
            (is_of_season == is_seasonal && is_done).then(|| Shown {
                campaign,
                completed: chain.len(),
                count: chain.len(),
                // Clients show what belongs to a season on the day that is its place in the row.
                order: chain
                    .last()
                    .filter(|_| is_seasonal)
                    .map_or(0, |last| last.order),
                quest: None,
                left: 0,
            })
        });
        entries.collect()
    }
}

fn next<'a>(chain: &'a [Arc<Quest>], pursuits: &Pursuits, now: i64) -> Option<&'a Arc<Quest>> {
    chain
        .iter()
        .find(|quest| !pursuits.of(quest.id).is_completed() && !quest.has_ended(now))
        .filter(|quest| quest.is_open(now))
}

/// What the reward for a quest is in the books as. One of the day can be completed again on another.
#[must_use]
pub fn name_of_pay(user: i32, quest: i32, completed_at: i64) -> String {
    format!("quest:{user}:{quest}:{completed_at}:points")
}

/// Somebody has completed a quest, and is to have what there is for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    /// Who.
    pub user: i32,
    /// Which quest.
    pub quest: i32,
    /// Whether it is one of the day.
    pub is_daily: bool,
    /// How far they are with it now.
    pub pursuit: Pursuit,
    /// What they are paid, if anything.
    pub pay: Option<Booking>,
    /// The badge they get if they do not have it, or nothing.
    pub badge: String,
}

/// What somebody has got for a quest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rewards {
    /// What they were paid.
    pub paid: Option<Booked>,
    /// The badge that is new to them.
    pub badge: Option<NewBadge>,
    /// Whether they had completed it before, and so get nothing.
    pub was_done: bool,
}

#[cfg(test)]
mod tests {
    use octane_game::{Goal, OpenTo};

    use super::{Pursuit, Pursuits, Quest, Quests};
    use crate::purse::Currency;

    fn quest(id: i32, campaign: &str, order: i32) -> Quest {
        Quest {
            id,
            campaign: campaign.to_owned(),
            code: format!("{campaign}_{order}"),
            chain: String::new(),
            order,
            goal: Goal::Talk,
            needed: 5,
            currency: Currency::DUCKETS,
            reward: 10,
            badge: String::new(),
            is_easy: true,
            is_daily: false,
            lasts: 0,
            page: String::new(),
            image: "1".to_owned(),
            starts_at: 0,
            ends_at: 0,
            open_to: OpenTo::None,
        }
    }

    fn completed(quests: &[(i32, i64)]) -> Pursuits {
        let done = |&(id, completed_at)| {
            let pursuit = Pursuit {
                completed_at,
                ..Pursuit::default()
            };
            (id, pursuit)
        };
        Pursuits(quests.iter().map(done).collect())
    }

    fn current(quests: &Quests, pursuits: &Pursuits, now: i64) -> Option<i32> {
        quests.current("chat", pursuits, now).map(|quest| quest.id)
    }

    #[test]
    fn a_campaign_goes_on_with_what_is_not_completed_and_not_over() {
        let quests: Quests = [
            quest(3, "chat", 2),
            Quest {
                ends_at: 100,
                ..quest(1, "chat", 1)
            },
            Quest {
                starts_at: 500,
                ..quest(2, "chat", 3)
            },
        ]
        .into_iter()
        .collect();
        assert_eq!(current(&quests, &completed(&[]), 99), Some(1));
        assert_eq!(current(&quests, &completed(&[]), 100), Some(3));
        assert_eq!(current(&quests, &completed(&[(3, 50)]), 499), None);
        assert_eq!(current(&quests, &completed(&[(3, 50)]), 500), Some(2));
        let all = completed(&[(3, 50), (2, 600), (1, 60)]);
        assert_eq!(quests.list(false, &all, 600).len(), 1);
        assert_eq!(quests.list(true, &all, 600).len(), 0);
    }

    #[test]
    fn what_was_completed_last_is_gone_on_with() {
        let quests: Quests = [
            quest(1, "chat", 1),
            quest(2, "chat", 2),
            quest(3, "walk", 1),
            quest(4, "walk", 2),
        ]
        .into_iter()
        .collect();
        let next = |done: &[(i32, i64)]| {
            quests
                .next_after_last(&completed(done), 900)
                .map(|quest| quest.id)
        };
        assert_eq!(next(&[]), None);
        assert_eq!(next(&[(1, 20), (3, 10)]), Some(2));
        assert_eq!(next(&[(1, 20), (3, 30)]), Some(4));
        assert_eq!(next(&[(1, 20), (2, 40), (3, 30)]), None);
    }

    #[test]
    fn one_of_the_day_is_there_again_after_midnight() {
        let daily = |id, is_easy| Quest {
            is_daily: true,
            is_easy,
            ..quest(id, "daily", id)
        };
        let quests: Quests = [daily(1, true), daily(2, true), daily(3, false)]
            .into_iter()
            .collect();
        let shown = |index, pursuits: &Pursuits, now| {
            let (quest, counts) = quests.of_today((true, index), pursuits, now);
            (quest.map(|quest| quest.id), counts)
        };
        let midnight = 86_400 * 20_000;
        let done = completed(&[(1, midnight - 1)]);
        assert_eq!(shown(-4, &done, midnight - 1), (Some(2), [1, 1]));
        assert_eq!(shown(3, &done, midnight), (Some(2), [2, 1]));
        let all = completed(&[(1, midnight), (2, midnight)]);
        assert_eq!(shown(0, &all, midnight + 5), (None, [0, 1]));
    }
}
