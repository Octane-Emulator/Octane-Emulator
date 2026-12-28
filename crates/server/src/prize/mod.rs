//! What people win out of boxes with prizes, and when they do not.

pub mod packet;
pub mod records;
mod table;

use polaris_game::ItemId;
use polaris_game::furniture::wired::{Prize, Raffle, Spacing};

use crate::purse::{Booked, Currency};
use crate::shop::{NewBadge, Order, Receipt, Refusal};

/// Why somebody wins nothing, as they are told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadLuck {
    /// Everything there was has been won.
    NoneLeft,
    /// They have won something before, or have what they would win.
    HadBefore,
    /// They have won something not so many days ago.
    HadThisDay,
    /// They have won something not so many hours ago.
    HadThisHour,
    /// Nothing was drawn.
    NothingDrawn,
    /// They have won everything there is.
    HadAll,
    /// They have won something not so many minutes ago.
    HadThisMinute,
}

/// Something somebody has won before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Claim {
    /// The number of the prize.
    pub prize: i32,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// Somebody who may win something.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// Who.
    pub user: i32,
    /// Out of which box.
    pub item: ItemId,
    /// What there is in it.
    pub raffle: Raffle,
    /// How lucky they are, from 0 to 99.
    pub luck: i32,
    /// When, in seconds since 1970.
    pub now: i64,
    /// What they get out of the shop, if that is what was drawn for them before.
    pub order: Option<Order>,
}

/// What comes of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawn {
    /// They have won this.
    Won(Winnings),
    /// They win nothing.
    Unlucky(BadLuck),
    /// They win this offer of the shop, and nobody has made out yet what they get for it.
    Offer(i32),
    /// The shop does not give them what they would have won.
    Refused(Refusal),
    /// What they would have won cannot be had.
    Void,
}

/// What somebody has won.
#[derive(Debug, Clone, PartialEq)]
pub enum Winnings {
    /// A badge.
    Badge(NewBadge),
    /// So much of a currency, and what the books say of it.
    Money(Currency, i32, Booked),
    /// Something the shop sells, or a piece of furniture.
    Goods(Box<Receipt>),
    /// So much respect.
    Respect(i32),
}

/// What a prize is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stake {
    /// The badge with this code.
    Badge(String),
    /// So much of a currency.
    Money(Currency, i32),
    /// The article with this number.
    Furniture(i32),
    /// So much respect.
    Respect(i32),
    /// The offer of the shop with this number.
    Offer(i32),
}

impl Stake {
    /// What somebody has typed for one, such as `credits#50`. `None` is nothing there is.
    #[must_use]
    pub fn of(prize: &Prize) -> Option<Self> {
        if prize.is_badge {
            return Some(Self::Badge(prize.what.clone()));
        }
        let (kind, much) = prize.what.trim_end_matches('#').split_once('#')?;
        let much = much.trim().parse().ok().filter(|much: &i32| *much > 0)?;
        let kind = kind.trim();
        Some(match kind.to_ascii_lowercase().as_str() {
            "credits" => Self::Money(Currency::CREDITS, much),
            "diamonds" | "diamond" => Self::Money(Currency::DIAMONDS, much),
            "pixels" => Self::Money(Currency::DUCKETS, much),
            "furni" => Self::Furniture(much),
            "respect" => Self::Respect(much),
            "cata" => Self::Offer(much),
            _ => {
                let currency = kind.strip_prefix("points")?.trim().parse().ok();
                let currency = currency.filter(|currency: &i32| *currency > 0);
                Self::Money(currency.map_or(Currency::DIAMONDS, Currency::new), much)
            }
        })
    }
}

impl Draw {
    /// What somebody wins who has won this before, the last first, when so many have won something out of the box.
    ///
    /// # Errors
    ///
    /// [`BadLuck`] when they win nothing.
    pub fn outcome(&self, before: &[Claim], winners: i64) -> Result<&Prize, BadLuck> {
        let raffle = &self.raffle;
        let won = winners.max(raffle.won.into());
        if raffle.limit > 0 && won >= i64::from(raffle.limit) {
            return Err(BadLuck::NoneLeft);
        }
        if let Some(last) = before.first() {
            self.may_win_again(last.at, before.len() == raffle.prizes.len())?;
        }
        if raffle.is_each_once {
            let has = |prize: &Prize| before.iter().any(|claim| claim.prize == prize.number);
            let next = raffle.prizes.iter().find(|prize| !has(prize));
            return next.ok_or(BadLuck::HadAll);
        }
        let mut left = self.luck;
        let mut prizes = raffle.prizes.iter();
        let drawn = prizes.find(|prize| {
            let odds = i32::from(prize.odds);
            let is_drawn = left < odds;
            left = left.saturating_sub(odds);
            is_drawn
        });
        drawn.ok_or(BadLuck::NothingDrawn)
    }

    /// Whether whoever has won something at some time may win something once more, who may have won everything.
    fn may_win_again(&self, last: i64, has_all: bool) -> Result<(), BadLuck> {
        let every = i64::from(self.raffle.every);
        let since = self.now.saturating_sub(last);
        let has_all = has_all && self.raffle.is_each_once;
        match Spacing::of(self.raffle.spacing) {
            Some(Spacing::Once) => Err(BadLuck::HadBefore),
            Some(Spacing::Minutes) if since <= every.saturating_mul(60) => {
                Err(BadLuck::HadThisMinute)
            }
            _ if has_all => Err(BadLuck::HadAll),
            Some(Spacing::Hours) if since < every.saturating_mul(3_600) => {
                Err(BadLuck::HadThisHour)
            }
            Some(Spacing::Days) if since < every.saturating_mul(86_400) => Err(BadLuck::HadThisDay),
            _ => Ok(()),
        }
    }
}
