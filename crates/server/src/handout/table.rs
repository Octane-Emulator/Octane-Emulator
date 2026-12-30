//! Prizes in the table `wired_rewards_given`, and what else boxes give people.

use mysql::{Transaction, TxOpts};
use octane_game::ItemId;
use octane_persistence::Prepared;

use super::records::PrizeRecords;
use super::{BadLuck, Claim, Draw, Drawn, Stake, Winnings};
use crate::badge::is_code;
use crate::furniture::table as furniture;
use crate::pet::Fauna;
use crate::purse::table::{book_within, hold};
use crate::purse::{Booking, Verdict};
use crate::shop::{Outcome, Receipt, till};
use crate::store::{MySqlStore, StoreError};

type Work<'a> = Prepared<Transaction<'a>>;

const MORE_RESPECT: &str = "UPDATE users_settings \
     SET respects_received = LEAST(respects_received + ?, 2147483647) WHERE user_id = ?";

const MORE_FAME: &str = "UPDATE users_settings \
     SET hof_points = LEAST(hof_points + ?, 2147483647) WHERE user_id = ?";

impl PrizeRecords for MySqlStore {
    fn draw_prize(&self, draw: &Draw, fauna: &Fauna) -> Result<Drawn, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let drawn = draw_within(&mut work, draw, fauna)?;
        if matches!(drawn, Drawn::Won(_)) {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(drawn)
    }

    fn room_with(&self, item: ItemId) -> Result<Option<i32>, StoreError> {
        let room = "SELECT room_id FROM items WHERE id = ? LIMIT 1";
        Ok(self.conn()?.exec_first(room, (item.get(),))?)
    }

    fn forget_prizes(&self, item: ItemId) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "DELETE FROM wired_rewards_given WHERE wired_item = ?",
            (item.get(),),
        )?)
    }

    fn add_respect(&self, user: i32, amount: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(MORE_RESPECT, (amount, user))?)
    }

    fn add_fame(&self, user: i32, amount: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(MORE_FAME, (amount, user))?)
    }
}

fn draw_within(work: &mut Work<'_>, draw: &Draw, fauna: &Fauna) -> Result<Drawn, StoreError> {
    let (box_id, raffle) = (draw.item.get(), &draw.raffle);
    // Before anything is looked at, for what they win goes by what they have.
    hold(work, draw.user)?;
    let before: Vec<(i32, i64)> = work.exec(
        "SELECT reward_id, timestamp FROM wired_rewards_given \
         WHERE user_id = ? AND wired_item = ? ORDER BY timestamp DESC LIMIT ?",
        (draw.user, box_id, raffle.prizes.len()),
    )?;
    let before: Vec<Claim> = before
        .into_iter()
        .map(|(prize, at)| Claim { prize, at })
        .collect();
    let winners: Option<i64> = if raffle.limit > 0 {
        work.exec_first(
            "SELECT COUNT(*) FROM wired_rewards_given WHERE wired_item = ?",
            (box_id,),
        )?
    } else {
        None
    };
    let prize = match draw.outcome(&before, winners.unwrap_or_default()) {
        Ok(prize) => prize,
        Err(why) => return Ok(Drawn::Unlucky(why)),
    };
    let Some(stake) = Stake::of(prize) else {
        return Ok(Drawn::Void);
    };
    // Whoever has had it made out what they get wins that or nothing: others may have had something to do with the box since.
    let ordered = draw.order.as_ref().map(|order| Stake::Offer(order.offer));
    if ordered.is_some_and(|ordered| ordered != stake) {
        return Ok(Drawn::Void);
    }
    let drawn = hand_out(work, draw, stake, fauna)?;
    if matches!(drawn, Drawn::Won(_)) {
        // Last of all, as the emulator has a table for this that takes nothing back.
        work.exec_drop(
            "INSERT INTO wired_rewards_given (wired_item, user_id, reward_id, timestamp) \
             VALUES (?, ?, ?, ?)",
            (box_id, draw.user, prize.number, draw.now),
        )?;
    }
    Ok(drawn)
}

fn hand_out(
    work: &mut Work<'_>,
    draw: &Draw,
    stake: Stake,
    fauna: &Fauna,
) -> Result<Drawn, StoreError> {
    let user = draw.user;
    Ok(Drawn::Won(match stake {
        Stake::Badge(code) if !is_code(&code) => return Ok(Drawn::Void),
        Stake::Badge(code) => match till::award(work, user, &code)? {
            Some(badge) => Winnings::Badge(badge),
            None => return Ok(Drawn::Unlucky(BadLuck::HadBefore)),
        },
        Stake::Money(currency, amount) => {
            let booking = Booking::grant(user, currency, amount, "wired.reward");
            let Verdict::Done(lines) = book_within(work, &[booking])? else {
                return Ok(Drawn::Void);
            };
            let Some(line) = lines.into_iter().next() else {
                return Ok(Drawn::Void);
            };
            Winnings::Money(currency, amount, line)
        }
        Stake::Furniture(article) => {
            let Some(item) = furniture::make(work, user, article)? else {
                return Ok(Drawn::Void);
            };
            Winnings::Goods(Box::new(Receipt {
                furniture: vec![item],
                ..Receipt::default()
            }))
        }
        Stake::Respect(amount) => {
            work.exec_drop(MORE_RESPECT, (amount, user))?;
            Winnings::Respect(amount)
        }
        Stake::Offer(offer) => match &draw.order {
            Some(order) => match till::buy_within(work, order, fauna)? {
                Outcome::Done(receipt) => Winnings::Goods(receipt),
                Outcome::Refused(refusal) => return Ok(Drawn::Refused(refusal)),
            },
            None => return Ok(Drawn::Offer(offer)),
        },
    }))
}
