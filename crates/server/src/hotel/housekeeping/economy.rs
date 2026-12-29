//! Giving people something.

use super::super::entrance::key;
use super::super::ledger::MOVABLES;
use super::super::{Hotel, Moment};
use super::{Act, FAILED, INVALID, NOBODY, Operator, TOO_HIGH, Task};
use crate::club::{Bill, Club, Joined, Joining};
use crate::housekeeping::{MOST_GIVEN, Target, seconds};
use crate::lending::Allotment;
use crate::purse::{Booking, Currency, Verdict};
use crate::wired::api::Enough;

const A_DAY: i32 = 24 * 3600;
/// How many pieces of furniture are given at once at most.
const MOST_ITEMS: i32 = 100;

impl Hotel {
    /// Somebody gets credits, or, where that is said, so much of another currency.
    pub(super) fn grant(&self, by: Operator, user: i32, currency: Option<i32>, amount: i32) {
        let action = currency.map_or_else(
            || "user.give_credits".to_owned(),
            |currency| format!("user.give_currency_{currency}"),
        );
        let is_one = currency.is_none_or(|currency| currency >= 0);
        if user <= 0 || !is_one || !(1..=MOST_GIVEN).contains(&amount) {
            return self.refuse_act(&by, &action, INVALID);
        }
        let guard = self.guard(&by);
        let of = currency.map_or(Currency::CREDITS, Currency::new);
        let reason = if currency.is_some() {
            "housekeeping.user.give_currency"
        } else {
            "housekeeping.user.give_credits"
        };
        let mut booking = Booking::grant(user, of, amount, reason);
        booking.by = Some(by.user);
        booking.note.clone_from(&action);
        self.have_done(
            Task::new(by, action, key(user)),
            move |store| {
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                if store.rank_of(user)?.is_none() {
                    return Ok(Err(if currency.is_some() { NOBODY } else { FAILED }));
                }
                Ok(match store.book(&[booking])? {
                    Verdict::Done(lines) => Ok(lines),
                    Verdict::Refused(_) => Err(FAILED),
                })
            },
            move |hotel, _, lines, _| {
                if let Some(guest) = hotel.guest_called(user) {
                    for line in &lines {
                        guest.account.purse.settle(of, line);
                    }
                }
                hotel.tell_balance(user, of, amount);
                let detail = match currency {
                    Some(currency) => format!("type={currency} amount={amount}"),
                    None => format!("amount={amount}"),
                };
                Act::new(Target::User(user), detail)
            },
        );
    }

    /// Somebody gets so many of a piece of furniture. They find it once they come in again.
    pub(super) fn grant_items(&self, by: Operator, user: i32, article: i32, count: i32) {
        const ACTION: &str = "user.grant_item";
        if user <= 0 || article <= 0 || count <= 0 {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let guard = self.guard(&by);
        let is_one = self.catalogue.article(article).is_some();
        let count = count.min(MOST_ITEMS);
        self.have_done(
            Task {
                failure: "housekeeping.error.economy_failed",
                ..Task::new(by, ACTION, key(user))
            },
            move |store| {
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                if store.rank_of(user)?.is_none() {
                    return Ok(Err(NOBODY));
                }
                if !is_one {
                    return Ok(Err("housekeeping.error.item_not_found"));
                }
                let given = store.give_items(user, article, count)?;
                Ok(given.map_err(Enough::text))
            },
            move |_, _, (), _| {
                let detail = format!("itemId={article} quantity={count}");
                Act::new(Target::User(user), detail)
            },
        );
    }

    /// Somebody is in the club for so many days more, or not any more.
    pub(super) fn set_club(&self, by: Operator, user: i32, days: i32, now: Moment) {
        const ACTION: &str = "user.set_hc";
        if user <= 0 || days < 0 {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let guard = self.guard(&by);
        let is_here = self.connections.contains_key(&user);
        let joining = Joining {
            user,
            payer: user,
            club: Club::Habbo,
            bill: Bill {
                days,
                seconds: seconds(days, A_DAY),
                credits: 0,
                points: 0,
                currency: Currency::CREDITS,
            },
            is_spared: (true, true),
            limits: is_here.then(|| self.limits_in_club(true)),
            allotment: Allotment::default(),
            counts_from: self.house.payday.counts_from(now.seconds()),
            now: now.seconds(),
        };
        self.have_done(
            Task::new(by, ACTION, MOVABLES),
            move |store| {
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                if store.rank_of(user)?.is_none() {
                    return Ok(Err(NOBODY));
                }
                if days == 0 {
                    return Ok(Ok((store.end_club(user, joining.now)?, false)));
                }
                Ok(match store.join_club(&joining)? {
                    Joined::Done {
                        membership, is_new, ..
                    } => Ok((membership, is_new)),
                    Joined::TooPoor => Err(FAILED),
                })
            },
            move |hotel, _, (membership, is_new), now| {
                let until = membership.until;
                if let Some(&id) = hotel.connections.get(&user) {
                    if days > 0 {
                        hotel.let_in(id, &joining, (membership, is_new), now);
                    } else if let Some(guest) = hotel.guest_mut(id) {
                        // They are told when it is next looked who is out of the club.
                        guest.account.club = membership;
                        hotel.hand_keys(id, now);
                    }
                }
                let expires = if until > now.seconds() { until } else { 0 };
                let detail = format!("days={days} expire={expires}");
                Act::new(Target::User(user), detail)
            },
        );
    }
}
