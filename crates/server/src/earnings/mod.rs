//! The window in which people collect what they have earned.
//!
//! It has a row for each [`Category`]. Some hold what a part of the hotel owes somebody: what they have sold, paydays, and
//! what wired hands out. Two are opened by getting further: a step of the achievement score, a level of a talent. The rest
//! give what the settings say, once in so many seconds.

pub mod packet;
pub mod records;
mod table;

use records::{Claim, Harvest, Mark, Prize};

use crate::club::payday::{Payday, Payment};
use crate::club::{Joining, Membership};
use crate::house::Settings;
use crate::pet::Fauna;
use crate::purse::{Booked, Currency};
use crate::shop::Receipt;
use crate::store::{Store, StoreError};

/// How long a row stays closed after it was collected, unless the settings say otherwise.
const A_DAY: i32 = 86_400;
/// The most of a kind of money a row gives, of a piece of furniture, and of days in the club.
const MOST_MONEY: i32 = 1_000_000;
const MOST_PIECES: i32 = 100;
const MOST_DAYS: i32 = 365;
const LONGEST_BADGE: usize = 64;

/// A row of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// What there is every day.
    DailyGift,
    /// What wired hands out in games.
    Games,
    /// Every so many points for achievements.
    Achievements,
    /// What somebody has sold.
    Marketplace,
    /// What the club pays.
    Payday,
    /// Every level of a talent.
    Levels,
    /// What others have given.
    Donations,
    /// A bag of something.
    BonusBag,
    /// Boxes.
    MysteryBoxes,
    /// Work for the club.
    ClubJob,
    /// What wired hands out for work.
    Agency,
    /// What did not fit in a chest.
    WiredChest,
}

impl Category {
    /// All of them, in the order of the window.
    pub const ALL: [Self; 12] = [
        Self::DailyGift,
        Self::Games,
        Self::Achievements,
        Self::Marketplace,
        Self::Payday,
        Self::Levels,
        Self::Donations,
        Self::BonusBag,
        Self::MysteryBoxes,
        Self::ClubJob,
        Self::Agency,
        Self::WiredChest,
    ];

    /// What clients, the settings and the database call it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::DailyGift => "daily_gift",
            Self::Games => "games",
            Self::Achievements => "achievements",
            Self::Marketplace => "marketplace",
            Self::Payday => "hc_payday",
            Self::Levels => "level_progress",
            Self::Donations => "donations",
            Self::BonusBag => "bonus_bag",
            Self::MysteryBoxes => "mystery_boxes",
            Self::ClubJob => "club_job",
            Self::Agency => "agency",
            Self::WiredChest => "wired_chest",
        }
    }

    /// The one a client means by this.
    #[must_use]
    pub fn called(key: &str) -> Option<Self> {
        let key = crate::navigator::trim(key).to_lowercase();
        Self::ALL.into_iter().find(|category| category.key() == key)
    }

    /// The number by which a client is told that there is something new in it.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::ClubJob => 0,
            Self::DailyGift => 1,
            Self::Achievements => 2,
            Self::Marketplace => 3,
            Self::Payday => 4,
            Self::Levels => 5,
            Self::BonusBag => 7,
            Self::Donations => 8,
            Self::MysteryBoxes => 9,
            Self::Games => 11,
            Self::WiredChest => 12,
            Self::Agency => 13,
        }
    }

    const fn is_wired(self) -> bool {
        matches!(self, Self::Games | Self::Agency | Self::WiredChest)
    }

    /// Whether a part of the hotel puts something in it.
    const fn is_filled(self) -> bool {
        self.is_wired() || matches!(self, Self::Marketplace | Self::Payday)
    }
}

/// What is in a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reward {
    /// Credits.
    Credits(i32),
    /// Duckets.
    Duckets(i32),
    /// Points of a kind.
    Points(i32, i32),
    /// A badge.
    Badge(String),
    /// So many of a piece of furniture.
    Pieces(i32, i32),
    /// Days in the club.
    Days(i32),
}

impl Reward {
    /// The same so many times. A badge is one badge.
    fn times(&self, times: i32) -> Self {
        let more = |amount: i32| amount.saturating_mul(times);
        match self {
            Self::Credits(amount) => Self::Credits(more(*amount)),
            Self::Duckets(amount) => Self::Duckets(more(*amount)),
            Self::Points(amount, currency) => Self::Points(more(*amount), *currency),
            Self::Badge(badge) => Self::Badge(badge.clone()),
            Self::Pieces(amount, piece) => Self::Pieces(more(*amount), *piece),
            Self::Days(days) => Self::Days(more(*days)),
        }
    }
}

/// What the settings say of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Whether it is there.
    pub is_on: bool,
    /// Whether what fills or opens it is the hotel. If not it gives what is set, once in a while.
    pub is_native: bool,
    /// How many seconds there are between two times.
    pub every: i32,
    /// What it gives.
    pub rewards: Vec<Reward>,
    /// From what score or level on it opens.
    pub least: i32,
    /// How many of the newest steps can be collected at once, or 0 for all of them.
    pub most_steps: i32,
}

impl Default for Row {
    fn default() -> Self {
        Self {
            is_on: true,
            is_native: true,
            every: A_DAY,
            rewards: Vec::new(),
            least: 1,
            most_steps: 0,
        }
    }
}

impl Row {
    fn read(settings: &Settings, category: Category) -> Self {
        let setting = |name: &str| format!("earnings.{}.{name}", category.key());
        let whole = |name: &str, usual: i32| settings.number(&setting(name), usual);
        let money = |name: &str| whole(name, 0).clamp(0, MOST_MONEY);
        let badge = settings.text(&setting("badge"), "");
        let is_badge = (1..=LONGEST_BADGE).contains(&badge.len())
            && badge
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
        let pieces = whole("item.quantity", 1).min(MOST_PIECES);
        let rewards = [
            Some(Reward::Credits(money("credits"))),
            Some(Reward::Duckets(money("pixels"))),
            Some(Reward::Points(
                money("points"),
                whole("points.type", 5).max(0),
            )),
            is_badge.then_some(Reward::Badge(badge)),
            Some(Reward::Pieces(pieces, whole("item_id", 0))),
            Some(Reward::Days(whole("hc.days", 0).min(MOST_DAYS))),
        ];
        let is_something = |reward: &Reward| match reward {
            Reward::Credits(amount)
            | Reward::Duckets(amount)
            | Reward::Points(amount, _)
            | Reward::Days(amount) => *amount > 0,
            Reward::Pieces(amount, piece) => *amount > 0 && *piece > 0,
            Reward::Badge(_) => true,
        };
        let least = match category {
            Category::Achievements => whole("min_score", 1).max(1),
            Category::Levels => whole("min_level", 1).max(0),
            _ => 1,
        };
        Self {
            is_on: settings.flag(&setting("enabled"), true),
            is_native: settings.flag(&setting("native.enabled"), true),
            every: whole("cooldown.seconds", A_DAY).max(60),
            rewards: rewards.into_iter().flatten().filter(is_something).collect(),
            least,
            most_steps: whole("steps.max", 0),
        }
    }
}

/// What the settings say of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarningsCare {
    /// Whether there is one.
    pub is_on: bool,
    /// Its rows, in the order of [`Category::ALL`].
    pub rows: [Row; 12],
    /// How many points for achievements are a step.
    pub score_step: i32,
}

impl Default for EarningsCare {
    fn default() -> Self {
        Self {
            is_on: false,
            rows: std::array::from_fn(|_| Row::default()),
            score_step: 100,
        }
    }
}

impl EarningsCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let step = settings.number("earnings.achievements.score.step", 100);
        Self {
            is_on: settings.flag("earnings.enabled", false),
            rows: Category::ALL.map(|category| Row::read(settings, category)),
            score_step: step.max(1),
        }
    }

    /// What they say of a row.
    #[must_use]
    pub fn row(&self, category: Category) -> &Row {
        let [
            daily,
            games,
            achievements,
            market,
            payday,
            levels,
            donations,
            bag,
            boxes,
            job,
            agency,
            chest,
        ] = &self.rows;
        match category {
            Category::DailyGift => daily,
            Category::Games => games,
            Category::Achievements => achievements,
            Category::Marketplace => market,
            Category::Payday => payday,
            Category::Levels => levels,
            Category::Donations => donations,
            Category::BonusBag => bag,
            Category::MysteryBoxes => boxes,
            Category::ClubJob => job,
            Category::Agency => agency,
            Category::WiredChest => chest,
        }
    }

    /// Whether what a part of the hotel owes somebody waits in this row, and is not paid at once.
    #[must_use]
    pub fn waits(&self, category: Category) -> bool {
        let row = self.row(category);
        self.is_on && row.is_on && row.is_native && category.is_filled()
    }

    /// Whether somebody who gets from this score to that has something new to collect, or from this level to that.
    #[must_use]
    pub fn is_step(&self, category: Category, (from, to): (i32, i32)) -> bool {
        let step = match category {
            Category::Achievements => self.score_step,
            Category::Levels => 1,
            _ => return false,
        };
        self.is_on
            && self.row(category).is_native
            && from.checked_div(step.max(1)) != to.checked_div(step.max(1))
    }
}

/// Whoever looks at the window, as the hotel knows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earner {
    /// Who.
    pub user: i32,
    /// Their points for achievements.
    pub score: i32,
    /// The highest level of a talent they have.
    pub level: i32,
    /// What they have sold and not been paid for, by its number, and how much that is.
    pub sold: (Vec<i32>, i32),
    /// What it is sold for.
    pub currency: Currency,
    /// The pieces of furniture in the settings that there are.
    pub pieces: Vec<i32>,
}

/// A row, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Which.
    pub category: Category,
    /// Whether it is there.
    pub is_on: bool,
    /// Whether it can be collected.
    pub is_open: bool,
    /// When it can be again, in seconds since 1970, or 0.
    pub next: i32,
    /// What is in it.
    pub rewards: Vec<Reward>,
}

/// What has come of collecting a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// They have it.
    Success,
    /// It is not there.
    Disabled,
    /// There is none like that.
    Unknown,
    /// They have had it.
    AlreadyClaimed,
    /// There is nothing in it.
    NoReward,
    /// Something went wrong.
    Error,
}

/// What somebody has got out of a row.
#[derive(Debug)]
pub enum Gain {
    /// What the settings say, and how they stand with the club if that has changed: with it, and whether they are new to it.
    Prize(Box<Receipt>, Option<(Joining, (Membership, bool))>),
    /// They are paid for what they have sold.
    Sold(Vec<i32>, i32, Booked),
    /// They have their paydays.
    Paydays(Vec<Payment>),
    /// They have what wired had for them.
    Wired(i32, Booked),
}

/// A row somebody has collected, or not.
#[derive(Debug)]
pub struct Claimed {
    /// Which.
    pub category: Option<Category>,
    /// What has come of it.
    pub status: Status,
    /// What it looks like now.
    pub entry: Option<Entry>,
    /// What they have got.
    pub gain: Option<Gain>,
}

impl Claimed {
    /// There is no such row.
    #[must_use]
    pub const fn unknown() -> Self {
        Self {
            category: None,
            status: Status::Unknown,
            entry: None,
            gain: None,
        }
    }
}

/// The steps somebody is at, of which each can be collected once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steps {
    /// What they are written down with.
    pub prefix: &'static str,
    /// The first that counts.
    pub first: i32,
    /// The one they are at.
    pub now: i32,
}

/// Somebody at the window. It asks the database, so it is used where that is no harm.
pub struct Window<'a> {
    /// The database.
    pub store: &'a dyn Store,
    /// What the settings say.
    pub care: &'a EarningsCare,
    /// The pets there are.
    pub fauna: &'a Fauna,
    /// Whoever it is.
    pub earner: Earner,
    /// How they would be in the club for a day.
    pub joining: Joining,
    /// What time it is.
    pub now: i64,
}

impl std::fmt::Debug for Window<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Window")
            .field("earner", &self.earner)
            .finish_non_exhaustive()
    }
}

impl Window<'_> {
    /// All the rows.
    #[must_use]
    pub fn entries(&self) -> Vec<Entry> {
        let rows = Category::ALL.into_iter();
        rows.map(|category| self.entry(category)).collect()
    }

    /// A row, as it is now. What the database cannot say is not there.
    #[must_use]
    pub fn entry(&self, category: Category) -> Entry {
        let row = self.care.row(category);
        let is_on = self.care.is_on && row.is_on;
        let entry = |is_open, next, rewards| Entry {
            category,
            is_on,
            is_open,
            next,
            rewards,
        };
        let rewards = self.rewards(category).unwrap_or_else(|error| {
            tracing::warn!(row = category.key(), %error, "nobody knows what somebody has earned");
            Vec::new()
        });
        if !is_on || rewards.is_empty() {
            return entry(false, 0, rewards);
        }
        if self.is_filled(category) {
            return entry(true, 0, rewards);
        }
        if !self.is_far_enough(category) {
            return entry(false, 0, rewards);
        }
        let user = self.earner.user;
        if let Some(steps) = self.steps(category) {
            let left = self.store.earned_steps(user, category, steps);
            let left = left.unwrap_or_else(|error| {
                tracing::warn!(user, %error, "nobody knows how many steps there are");
                0
            });
            return if left > 0 {
                let rewards = rewards.iter().map(|reward| reward.times(left)).collect();
                entry(true, 0, rewards)
            } else {
                entry(false, self.next(row), rewards)
            };
        }
        let period = self.period(row);
        // What nobody knows is as good as had.
        let is_had = self.store.has_earned(user, category, &period);
        if is_had.unwrap_or(true) {
            entry(false, self.next(row), rewards)
        } else {
            entry(true, 0, rewards)
        }
    }

    /// Somebody collects every row.
    pub fn claim_all(&mut self) -> Vec<Claimed> {
        let rows = Category::ALL.into_iter();
        rows.map(|category| self.claim(category)).collect()
    }

    /// Somebody collects a row.
    pub fn claim(&mut self, category: Category) -> Claimed {
        let (status, gain) = self.collect(category).unwrap_or_else(|error| {
            let (user, row) = (self.earner.user, category.key());
            tracing::error!(user, row, %error, "somebody cannot collect what they have earned");
            (Status::Error, None)
        });
        Claimed {
            category: Some(category),
            status,
            entry: Some(self.entry(category)),
            gain,
        }
    }

    fn collect(&mut self, category: Category) -> Result<(Status, Option<Gain>), StoreError> {
        let row = self.care.row(category);
        if !(self.care.is_on && row.is_on) {
            return Ok((Status::Disabled, None));
        }
        let rewards = self.rewards(category)?;
        if rewards.is_empty() {
            return Ok((Status::NoReward, None));
        }
        if self.is_filled(category) {
            let gain = self.empty(category, &rewards)?;
            let status = if gain.is_some() {
                Status::Success
            } else {
                Status::Error
            };
            return Ok((status, gain));
        }
        if !self.is_far_enough(category) {
            return Ok((Status::NoReward, None));
        }
        let earner = &self.earner;
        let Some(prize) = Prize::of(earner.user, &rewards, &earner.pieces) else {
            tracing::error!(row = category.key(), "there is no such furniture to earn");
            return Ok((Status::Error, None));
        };
        let steps = self.steps(category);
        let claim = Claim {
            user: earner.user,
            category,
            mark: steps.map_or_else(|| Mark::Period(self.period(row)), Mark::Steps),
            club: (prize.days > 0).then_some(self.joining),
            prize,
            now: self.now,
        };
        Ok(match self.store.earn(&claim, self.fauna)? {
            Harvest::Done(receipt, club) => {
                let club = claim.club.zip(club);
                (Status::Success, Some(Gain::Prize(receipt, club)))
            }
            Harvest::Had => (Status::AlreadyClaimed, None),
            Harvest::Refused => (Status::Error, None),
        })
    }

    /// Takes what a part of the hotel has put in a row.
    fn empty(
        &mut self,
        category: Category,
        rewards: &[Reward],
    ) -> Result<Option<Gain>, StoreError> {
        let user = self.earner.user;
        match category {
            Category::Marketplace => {
                let earned = (self.earner.currency, self.earner.sold.1);
                let line = self
                    .store
                    .collect_sales(user, &self.earner.sold.0, earned)?;
                Ok(line.map(|line| {
                    let (offers, amount) = std::mem::take(&mut self.earner.sold);
                    Gain::Sold(offers, amount, line)
                }))
            }
            Category::Payday => {
                let payments = self.store.fetch_paydays(user)?;
                // One in a currency there is not counts as paid, though nobody has anything of it.
                Ok((!payments.is_empty()).then_some(Gain::Paydays(payments)))
            }
            _ => {
                let Some(&Reward::Credits(credits)) = rewards.first() else {
                    return Ok(None);
                };
                let line = self.store.take_wired_earnings(user, category, credits)?;
                Ok(line.map(|line| Gain::Wired(credits, line)))
            }
        }
    }

    fn is_filled(&self, category: Category) -> bool {
        category.is_filled() && self.care.row(category).is_native
    }

    fn rewards(&self, category: Category) -> Result<Vec<Reward>, StoreError> {
        let user = self.earner.user;
        if !self.is_filled(category) {
            return Ok(self.care.row(category).rewards.clone());
        }
        Ok(match category {
            Category::Marketplace => {
                let amount = self.earner.sold.1;
                let reward = match self.earner.currency {
                    Currency::CREDITS => Reward::Credits(amount),
                    currency => Reward::Points(amount, currency.get().max(0)),
                };
                (amount > 0).then_some(reward).into_iter().collect()
            }
            Category::Payday => {
                let owed = self.store.owed_paydays(user)?.into_iter();
                owed.filter(|(_, amount)| *amount > 0)
                    .filter_map(|(currency, amount)| owed_in(&currency, amount))
                    .collect()
            }
            _ => {
                let credits = self.store.wired_earnings(user, category)?;
                (credits > 0)
                    .then_some(Reward::Credits(credits))
                    .into_iter()
                    .collect()
            }
        })
    }

    fn is_far_enough(&self, category: Category) -> bool {
        let row = self.care.row(category);
        let has = match category {
            Category::Achievements => self.earner.score,
            Category::Levels => self.earner.level,
            _ => return true,
        };
        !row.is_native || has >= row.least
    }

    fn steps(&self, category: Category) -> Option<Steps> {
        let row = self.care.row(category);
        let step = self.care.score_step.max(1);
        let (prefix, first, now) = match category {
            _ if !row.is_native => return None,
            Category::Achievements => (
                "score:",
                row.least.checked_div(step)?,
                self.earner.score.checked_div(step)?,
            ),
            Category::Levels => ("level:", row.least, self.earner.level),
            _ => return None,
        };
        let newest = now.saturating_sub(row.most_steps).saturating_add(1);
        Some(Steps {
            prefix,
            first: if row.most_steps > 0 {
                first.max(newest)
            } else {
                first
            },
            now,
        })
    }

    /// Which of the times this is that a row can be collected.
    fn period(&self, row: &Row) -> String {
        self.now.div_euclid(row.every.max(1).into()).to_string()
    }

    /// When the next one is.
    fn next(&self, row: &Row) -> i32 {
        let every = i64::from(row.every.max(1));
        let next = self.now.div_euclid(every).saturating_add(1);
        i32::try_from(next.saturating_mul(every)).unwrap_or(i32::MAX)
    }
}

/// What the club owes somebody, in a currency of this name.
fn owed_in(currency: &str, amount: i32) -> Option<Reward> {
    let currency = crate::navigator::trim(currency);
    Some(match Payday::paid_in(currency) {
        Some(Currency::CREDITS) => Reward::Credits(amount),
        Some(Currency::DUCKETS) if currency.parse::<i32>().is_err() => Reward::Duckets(amount),
        Some(currency) => Reward::Points(amount, currency.get()),
        None => Reward::Points(amount, currency.parse::<i32>().ok()?.max(0)),
    })
}
