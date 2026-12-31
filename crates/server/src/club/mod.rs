//! The club, and the builders' club: who is in it, until when, and what that costs.

pub mod packet;
pub mod payday;
pub(crate) mod table;

use crate::lending::Allotment;
use crate::purse::{Booked, Currency};

pub(crate) const A_DAY: i64 = 86_400;
/// For every so many seconds in the club there is a gift.
const A_GIFT: i64 = 31 * A_DAY;
/// How long a month is in the shop, in days.
const A_MONTH: i64 = 31;

/// A club somebody can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Club {
    /// The one that is just called the club.
    Habbo,
    /// The one for builders.
    Builders,
}

impl Club {
    /// Its name in the database and with the clients, who write it small.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Habbo => "HABBO_CLUB",
            Self::Builders => "BUILDERS_CLUB",
        }
    }
}

/// How somebody stands with a club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Membership {
    /// When they were first in it, in seconds since 1970, if they ever were.
    pub first: Option<i64>,
    /// Since when they are in it without a break, in seconds since 1970.
    pub since: i64,
    /// When that ends, or has ended.
    pub until: i64,
    /// For how many seconds they had been in it before that.
    pub before: i64,
    /// Whether nobody has written down yet that it is over.
    pub is_open: bool,
}

/// A time somebody is in a club, as it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spell {
    /// When it began, in seconds since 1970.
    pub since: i64,
    /// How many seconds it is.
    pub lasts: i64,
    /// Whether nobody has written down yet that it is over.
    pub is_open: bool,
}

impl Membership {
    /// What all the times somebody was in a club come to. The one that ends last of those that are not
    /// written off is the one they are in.
    #[must_use]
    pub fn of(spells: &[Spell]) -> Self {
        let open = spells.iter().enumerate().filter(|(_, spell)| spell.is_open);
        let current = open.max_by_key(|(_, spell)| spell.since.saturating_add(spell.lasts));
        let first = spells.iter().map(|spell| spell.since).min();
        let before = spells
            .iter()
            .enumerate()
            .filter(|(index, _)| current.is_none_or(|(at, _)| at != *index))
            .map(|(_, spell)| spell.lasts)
            .sum();
        current.map_or(
            Self {
                first,
                before,
                ..Self::default()
            },
            |(_, spell)| Self {
                first,
                since: spell.since,
                until: spell.since.saturating_add(spell.lasts),
                before,
                is_open: true,
            },
        )
    }

    /// Whether they are in it.
    #[must_use]
    pub const fn runs(&self, now: i64) -> bool {
        self.until > now
    }

    /// How many seconds they have left in it.
    #[must_use]
    pub const fn left(&self, now: i64) -> i64 {
        if self.runs(now) {
            self.until.saturating_sub(now)
        } else {
            0
        }
    }

    /// How many days that is. The last one counts for as long as there is anything of it.
    #[must_use]
    pub fn days_left(&self, now: i64) -> i64 {
        match self.left(now) {
            0 => 0,
            left => left.div_euclid(A_DAY).max(1),
        }
    }

    /// For how many seconds they have been in it, all told.
    #[must_use]
    pub fn spent(&self, now: i64) -> i64 {
        let this_time = self.until.min(now).saturating_sub(self.since).max(0);
        self.before.saturating_add(this_time)
    }

    /// How many gifts they have had coming in all. The first is for having been in it at all.
    #[must_use]
    pub fn gifts(&self, now: i64) -> i64 {
        let spent = self.spent(now);
        spent.saturating_add(A_GIFT - 1).div_euclid(A_GIFT)
    }

    /// In how many seconds there is another.
    #[must_use]
    pub fn until_gift(&self, now: i64) -> i64 {
        let gifts = self.gifts(now).saturating_mul(A_GIFT);
        gifts.saturating_sub(self.spent(now))
    }

    /// When it ends, or 0 when they are not in it.
    #[must_use]
    pub const fn ends(&self, now: i64) -> i64 {
        if self.runs(now) { self.until } else { 0 }
    }
}

/// What an offer of a club is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// The club.
    #[default]
    Club,
    /// The same, as it was called when there was another below it.
    Vip,
    /// The builders' club.
    Builders,
    /// Room for more furniture, for builders.
    MoreFurniture,
}

impl Sort {
    /// What the database means. What it does not know is the club.
    #[must_use]
    pub fn of(name: &str) -> Self {
        if name.eq_ignore_ascii_case("VIP") {
            Self::Vip
        } else if name.eq_ignore_ascii_case("BUILDERS_CLUB") {
            Self::Builders
        } else if name.eq_ignore_ascii_case("BUILDERS_CLUB_ADDON") {
            Self::MoreFurniture
        } else {
            Self::Club
        }
    }

    const fn is_the_club(self) -> bool {
        matches!(self, Self::Club | Self::Vip)
    }
}

/// So many days in a club, for so much.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// How many days it is.
    pub days: i32,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs of another currency.
    pub points: i32,
    /// Which that is.
    pub currency: i32,
    /// What it is for.
    pub sort: Sort,
    /// Whether it is only for those whose time is nearly over.
    pub is_a_deal: bool,
    /// Whether it can be given to somebody.
    pub is_giftable: bool,
}

/// What the hotel has settled for its club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClubCare {
    /// With how many days left there is a cheaper offer, if there ever is.
    pub deals_within: Option<i64>,
    /// The currency of the page for what costs no credits, or below 0 for any.
    pub loyal_currency: i32,
    /// After how many seconds it is looked again whose time is over. `None` is never.
    pub looks_every: Option<u64>,
}

impl Default for ClubCare {
    fn default() -> Self {
        Self {
            deals_within: None,
            loyal_currency: -1,
            looks_every: Some(10),
        }
    }
}

impl ClubCare {
    /// Whether somebody is about to be out of the club and may stay in it for less.
    #[must_use]
    pub fn has_deal_for(&self, membership: &Membership, now: i64) -> bool {
        membership.runs(now)
            && self
                .deals_within
                .is_some_and(|days| membership.days_left(now) <= days)
    }
}

/// The windows a client has for offers of a club.
pub mod window {
    /// The club.
    pub const CLUB: i32 = 0;
    /// The same.
    pub const VIP: i32 = 1;
    /// The builders' club.
    pub const BUILDERS: i32 = 2;
    /// Room for more furniture.
    pub const MORE_FURNITURE: i32 = 3;
    /// The club, for no credits.
    pub const LOYAL: i32 = 6;

    /// The window that a page of the shop shows, or `None` when it sells no club.
    #[must_use]
    pub fn on(layout: &str) -> Option<i32> {
        match layout {
            "club_buy" => Some(CLUB),
            "vip_buy" => Some(VIP),
            "loyalty_vip_buy" => Some(LOYAL),
            "builders_club_frontpage" | "builders_club_loyalty" => Some(BUILDERS),
            "builders_club_addons" => Some(MORE_FURNITURE),
            _ => None,
        }
    }
}

impl Plan {
    /// Whether it is in this window of the client's.
    #[must_use]
    pub const fn is_in(&self, window: i32, care: &ClubCare) -> bool {
        match window {
            window::CLUB | window::VIP => self.sort.is_the_club(),
            window::BUILDERS => matches!(self.sort, Sort::Builders),
            window::MORE_FURNITURE => matches!(self.sort, Sort::MoreFurniture),
            window::LOYAL => {
                self.sort.is_the_club()
                    && self.credits == 0
                    && self.points > 0
                    && (care.loyal_currency < 0 || care.loyal_currency == self.currency)
            }
            _ => false,
        }
    }

    /// Whether anybody may have it there. A deal is only for those who are offered it, and in no window.
    #[must_use]
    pub const fn is_sold_in(&self, window: i32, care: &ClubCare) -> bool {
        !self.is_a_deal && self.is_in(window, care)
    }

    /// What this many of it come to. `None` when that is no number, or below nothing.
    #[must_use]
    pub fn times(&self, amount: i32) -> Option<Bill> {
        let times = |one: i32| one.checked_mul(amount).filter(|all| *all >= 0);
        let days = times(self.days)?;
        // What builders get more of has a number of pieces for its days.
        let seconds = match self.sort {
            Sort::MoreFurniture => 0,
            _ => i64::from(days).saturating_mul(A_DAY),
        };
        Some(Bill {
            days,
            seconds: i32::try_from(seconds).ok()?,
            credits: times(self.credits)?,
            points: times(self.points)?,
            currency: Currency::new(self.currency),
        })
    }

    /// How many months it is, and how many days besides.
    const fn length(&self) -> (i64, i64) {
        let days = self.days as i64;
        (days.div_euclid(A_MONTH), days.rem_euclid(A_MONTH))
    }
}

/// What somebody pays for how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bill {
    /// How many days it is.
    pub days: i32,
    /// The same in seconds.
    pub seconds: i32,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs of another currency.
    pub points: i32,
    /// Which that is.
    pub currency: Currency,
}

/// All that the clubs offer.
#[derive(Debug, Clone, Default)]
pub struct Plans {
    /// By their numbers.
    all: Vec<Plan>,
    /// The deals in the order that the emulator comes by them.
    deals: Vec<Plan>,
}

/// An offer to stay in the club, and what the same costs otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extension<'a> {
    /// The offer.
    pub plan: &'a Plan,
    /// The usual one.
    pub usual: &'a Plan,
}

impl Plans {
    /// These offers.
    #[must_use]
    pub fn new(mut plans: Vec<Plan>) -> Self {
        plans.sort_by_key(|plan| plan.id);
        let ids = plans.iter().map(|plan| plan.id).collect();
        let in_order = crate::shop::in_map_order(ids);
        let deals = in_order
            .into_iter()
            .filter_map(|id| plans.iter().find(|plan| plan.id == id && plan.is_a_deal))
            .cloned()
            .collect();
        Self { all: plans, deals }
    }

    /// One, by its number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Plan> {
        self.all.iter().find(|plan| plan.id == id)
    }

    /// Those in a window that are for everybody.
    pub fn shown_in(&self, window: i32, care: &ClubCare) -> impl Iterator<Item = &Plan> {
        self.all
            .iter()
            .filter(move |plan| plan.is_sold_in(window, care))
    }

    fn usual(&self) -> impl Iterator<Item = &Plan> {
        self.all
            .iter()
            .filter(|plan| !plan.is_a_deal && plan.sort.is_the_club())
    }

    /// The usual offer that is as long as this one.
    #[must_use]
    pub fn as_long_as(&self, plan: &Plan) -> Option<&Plan> {
        self.usual().find(|usual| usual.days == plan.days)
    }

    /// What somebody is offered by itself whose time is nearly over.
    #[must_use]
    pub fn deal(&self) -> Option<Extension<'_>> {
        let plan = self.deals.first()?;
        let usual = self.as_long_as(plan)?;
        Some(Extension { plan, usual })
    }

    /// What somebody is offered who wants to stay in it: the cheapest deal, if there are any, or else the
    /// cheapest of the usual offers.
    #[must_use]
    pub fn extension(&self, care: &ClubCare) -> Option<Extension<'_>> {
        let deals = self.deals.iter();
        let deal = deals
            .filter(|plan| care.deals_within.is_some() && plan.sort.is_the_club())
            .min_by_key(|plan| plan.credits);
        let plan = deal.or_else(|| self.usual().min_by_key(|plan| plan.credits))?;
        let as_long = self.usual().filter(|usual| usual.days == plan.days);
        let usual = as_long.min_by_key(|plan| plan.credits).unwrap_or(plan);
        Some(Extension { plan, usual })
    }
}

/// How many rooms and friends somebody may have from now on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How many friends.
    pub friends: i32,
    /// How many rooms.
    pub rooms: i32,
}

/// Somebody who is to be in a club, for money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Joining {
    /// Who gets to be in it.
    pub user: i32,
    /// Who pays: they themselves, or somebody who gives it to them.
    pub payer: i32,
    /// Which club.
    pub club: Club,
    /// For how long and how much.
    pub bill: Bill,
    /// Whether who pays does not have to pay credits or the other currency, having no end of them.
    pub is_spared: (bool, bool),
    /// What they may have if they were not in the club until now. `None` when they are not in the
    /// hotel: then nothing is written down of it.
    pub limits: Option<Limits>,
    /// How much more they may have on loan from now on, if it is the builders' club.
    pub allotment: Allotment,
    /// Since when it counts what they spend, for the next payday, if they were not.
    pub counts_from: i64,
    /// When, in seconds since 1970.
    pub now: i64,
}

/// What comes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Joined {
    /// They are in the club.
    Done {
        /// Until when, among other things.
        membership: Membership,
        /// Whether they were not before.
        is_new: bool,
        /// What they have paid of each currency, and what the books say of it.
        paid: Vec<(Currency, i32, Booked)>,
    },
    /// They cannot pay for it.
    TooPoor,
}

/// A gift that somebody in the club has chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Who.
    pub user: i32,
    /// The offer it is.
    pub offer: i32,
    /// What that is called.
    pub name: String,
    /// What is in it.
    pub articles: Vec<i32>,
    /// How many gifts they have had coming in all.
    pub gifts: i64,
    /// When, in seconds since 1970.
    pub now: i64,
}

#[cfg(test)]
mod tests {
    use super::{ClubCare, Membership, Plan, Plans, Sort, Spell};

    fn plan(id: i32, days: i32, credits: i32, is_a_deal: bool) -> Plan {
        Plan {
            id,
            days,
            credits,
            is_a_deal,
            ..Plan::default()
        }
    }

    #[test]
    fn what_was_before_counts_for_how_long_somebody_was_in_the_club() {
        let spell = |since, lasts, is_open| Spell {
            since,
            lasts,
            is_open,
        };
        let spells = [
            spell(0, 100, false),
            spell(500, 100, true),
            spell(500, 50, false),
        ];
        let membership = Membership::of(&spells);
        assert_eq!((membership.before, membership.until), (150, 600));
        assert_eq!(membership.spent(510), 160);
        assert_eq!(membership.spent(1000), 250);
        assert!(membership.runs(599) && !membership.runs(600));
    }

    #[test]
    fn the_last_hours_count_as_a_day() {
        let membership = Membership {
            until: 90_000,
            ..Membership::default()
        };
        assert_eq!(membership.days_left(0), 1);
        assert_eq!(membership.days_left(89_999), 1);
        assert_eq!(membership.days_left(90_000), 0);
    }

    #[test]
    fn whoever_wants_to_stay_is_offered_the_cheapest() {
        let plans = Plans::new(vec![
            plan(1, 31, 50, false),
            plan(2, 93, 40, false),
            plan(3, 31, 30, true),
            plan(4, 93, 20, true),
        ]);
        let usual = ClubCare::default();
        let with_deals = ClubCare {
            deals_within: Some(7),
            ..usual
        };
        let ids = |care| {
            let extension = plans.extension(care).map(|e| (e.plan.id, e.usual.id));
            extension.unwrap_or_default()
        };
        assert_eq!(ids(&usual), (2, 2));
        assert_eq!(ids(&with_deals), (4, 2));
        assert_eq!(plans.deal().map(|e| e.plan.id), Some(3));
    }

    #[test]
    fn what_costs_no_credits_has_a_window_of_its_own() {
        let loyal = Plan {
            points: 5,
            currency: 103,
            sort: Sort::Vip,
            ..plan(1, 31, 0, false)
        };
        let mut care = ClubCare::default();
        assert!(loyal.is_in(6, &care) && loyal.is_in(0, &care) && !loyal.is_in(2, &care));
        care.loyal_currency = 5;
        assert!(!loyal.is_in(6, &care));
    }

    #[test]
    fn a_bill_that_is_no_number_is_none() {
        assert_eq!(plan(1, 31, i32::MAX, false).times(2), None);
        assert_eq!(plan(1, -1, 1, false).times(1), None);
        assert_eq!(plan(1, 24_856, 1, false).times(1), None);
        let bill = plan(1, 31, 5, false).times(2);
        assert_eq!(bill.map(|bill| (bill.days, bill.credits)), Some((62, 10)));
    }
}
