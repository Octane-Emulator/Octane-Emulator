//! The questions about badges and what boxes give people, answered from memory.

use octane_game::ItemId;
use octane_server::badge::records::BadgeRecords;
use octane_server::badge::{Badge, is_same};
use octane_server::handout::records::PrizeRecords;
use octane_server::handout::{BadLuck, Claim, Draw, Drawn, Stake, Winnings};
use octane_server::pet::Fauna;
use octane_server::purse::{Booking, Verdict};
use octane_server::sample;
use octane_server::shop::{NewBadge, Outcome, Receipt};
use octane_server::store::{Store, StoreError};

use crate::memory::{Memory, Tables};

pub(crate) fn badges(tables: &Tables, user: i32) -> Vec<Badge> {
    let badges = (1..).zip(&tables.badges);
    let theirs = badges.filter(|(_, (owner, _))| *owner == user);
    let badge = |(id, (_, code)): (i32, &(i32, String))| Badge {
        id,
        code: code.clone(),
        slot: tables.pinned.get(&id).copied().unwrap_or_default(),
    };
    theirs.map(badge).collect()
}

impl BadgeRecords for Memory {
    fn badges_of(&self, user: i32) -> Result<Vec<Badge>, StoreError> {
        Ok(badges(&*self.tables()?, user))
    }

    fn award_badge(&self, user: i32, code: &str) -> Result<Option<NewBadge>, StoreError> {
        let mut tables = self.tables()?;
        let mut theirs = badges(&tables, user).into_iter();
        let has = theirs.any(|badge| is_same(&badge.code, code));
        Ok((!has).then(|| tables.badge(user, code)))
    }

    fn take_badge(&self, user: i32, code: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        for (owner, badge) in &mut tables.badges {
            if *owner == user && is_same(badge, code) {
                *owner = 0;
            }
        }
        Ok(())
    }
}

impl PrizeRecords for Memory {
    fn draw_prize(&self, draw: &Draw, fauna: &Fauna) -> Result<Drawn, StoreError> {
        let (user, item) = (draw.user, draw.item.get());
        let prize = {
            let tables = self.tables()?;
            let mut before: Vec<Claim> = tables
                .won
                .iter()
                .filter(|(from, who, _)| (*from, *who) == (item, user))
                .map(|(_, _, claim)| *claim)
                .collect();
            before.sort_by_key(|claim| -claim.at);
            before.truncate(draw.raffle.prizes.len());
            let winners = tables.won.iter().filter(|(from, _, _)| *from == item);
            match draw.outcome(&before, winners.count().try_into().unwrap()) {
                Ok(prize) => prize.clone(),
                Err(why) => return Ok(Drawn::Unlucky(why)),
            }
        };
        let ordered = draw.order.as_ref().map(|order| Stake::Offer(order.offer));
        if ordered.is_some() && ordered != Stake::of(&prize) {
            return Ok(Drawn::Void);
        }
        let winnings = match Stake::of(&prize) {
            None => return Ok(Drawn::Void),
            Some(Stake::Badge(code)) => match self.award_badge(user, &code)? {
                Some(badge) => Winnings::Badge(badge),
                None => return Ok(Drawn::Unlucky(BadLuck::HadBefore)),
            },
            Some(Stake::Money(currency, amount)) => {
                let booking = Booking::grant(user, currency, amount, "wired.reward");
                match self.tables()?.book_money(&[booking]) {
                    Verdict::Done(lines) => Winnings::Money(currency, amount, lines[0]),
                    Verdict::Refused(_) => return Ok(Drawn::Void),
                }
            }
            Some(Stake::Furniture(article)) => {
                let mut tables = self.tables()?;
                let id = tables
                    .furniture
                    .last_key_value()
                    .map_or(1, |(id, _)| id + 1);
                let mut stored = sample::stored(id, user);
                stored.article = article;
                tables.furniture.insert(id, stored.clone());
                Winnings::Goods(Box::new(Receipt {
                    furniture: vec![stored],
                    ..Receipt::default()
                }))
            }
            Some(Stake::Respect(amount)) => {
                self.add_respect(user, amount)?;
                Winnings::Respect(amount)
            }
            Some(Stake::Offer(offer)) => match &draw.order {
                None => return Ok(Drawn::Offer(offer)),
                Some(order) => match self.buy(order, fauna)? {
                    Outcome::Done(receipt) => Winnings::Goods(receipt),
                    Outcome::Refused(refusal) => return Ok(Drawn::Refused(refusal)),
                },
            },
        };
        let claim = Claim {
            prize: prize.number,
            at: draw.now,
        };
        self.tables()?.won.push((item, user, claim));
        Ok(Drawn::Won(winnings))
    }

    fn room_with(&self, item: ItemId) -> Result<Option<i32>, StoreError> {
        let tables = self.tables()?;
        let stored = tables.furniture.get(&item.get());
        Ok(stored.map(|stored| stored.place.room))
    }

    fn forget_prizes(&self, item: ItemId) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.won.retain(|(from, _, _)| *from != item.get());
        Ok(())
    }

    fn add_respect(&self, user: i32, amount: i32) -> Result<(), StoreError> {
        self.tables()?.praise.push((user, amount, 0));
        Ok(())
    }

    fn add_fame(&self, user: i32, amount: i32) -> Result<(), StoreError> {
        *self.tables()?.fame.entry(user).or_default() += amount;
        Ok(())
    }
}
