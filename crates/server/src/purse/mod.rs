//! Money: what somebody has of each currency, and what is done with it.
//!
//! The database has the last word on what somebody has. Every change is asked of it as a [`Booking`],
//! which it either does whole and writes a line about, or refuses. What the hotel keeps itself, a
//! [`Purse`], is only what the database last said.

pub mod packet;

mod care;
pub(crate) mod table;
mod worth;

use std::collections::BTreeMap;
use std::sync::Arc;

use polaris_game::Pocket;

pub use care::{MoneyCare, Payout, Source};
pub use worth::{Worth, whole};

/// What is paid with, by the number the client and the database know it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Currency(i32);

impl Currency {
    /// Credits. They have a column of their own, and no number a client is told.
    pub const CREDITS: Self = Self(-1);
    /// Duckets, which used to be pixels.
    pub const DUCKETS: Self = Self(0);
    /// Diamonds, for furniture that is named after them.
    pub const DIAMONDS: Self = Self(5);

    /// The currency with this number.
    #[must_use]
    pub const fn new(number: i32) -> Self {
        Self(number)
    }

    /// Its number.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }

    /// Whether anybody can have it at all.
    #[must_use]
    pub const fn exists(self) -> bool {
        self.0 >= Self::CREDITS.0
    }
}

/// What somebody has of one currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Balance {
    amount: i32,
    /// The line in the books it is from. What an earlier one says is no longer so.
    line: u64,
}

/// What somebody has of each currency.
#[derive(Debug, Clone, Default)]
pub struct Purse {
    balances: BTreeMap<Currency, Balance>,
    /// What rooms go by who say what they have.
    pocket: Option<Arc<Pocket>>,
}

/// Two are the same if the same is in them, whoever looks.
impl PartialEq for Purse {
    fn eq(&self, other: &Self) -> bool {
        self.balances == other.balances
    }
}

impl Eq for Purse {}

impl Purse {
    /// A purse with this much of each of these in it. Nobody has less than nothing.
    pub fn new(amounts: impl IntoIterator<Item = (Currency, i32)>) -> Self {
        let balance = |amount: i32| Balance {
            amount: amount.max(0),
            line: 0,
        };
        let amounts = amounts.into_iter();
        Self {
            balances: amounts
                .map(|(currency, amount)| (currency, balance(amount)))
                .collect(),
            pocket: None,
        }
    }

    /// What a room goes by to say how much is in it, now and as long as they are there. By points, by
    /// diamonds and by what the rare thing at the front is for it means these currencies.
    pub fn pocket(&mut self, [points, diamonds, rare]: [Currency; 3]) -> Arc<Pocket> {
        if let Some(pocket) = &self.pocket {
            return Arc::clone(pocket);
        }
        let pocket = Arc::new(Pocket::new(points.get(), diamonds.get()).with_rare(rare.get()));
        for (currency, balance) in &self.balances {
            pocket.count(currency.get(), balance.amount);
        }
        self.pocket = Some(Arc::clone(&pocket));
        pocket
    }

    /// What a room goes by, if any has asked yet.
    #[must_use]
    pub fn shown_in(&self) -> Option<&Pocket> {
        self.pocket.as_deref()
    }

    /// How much there is in it.
    #[must_use]
    pub fn amount(&self, currency: Currency) -> i32 {
        self.balances
            .get(&currency)
            .map_or(0, |balance| balance.amount)
    }

    /// Takes over what the books say. What two clerks have written down may be heard of the other way
    /// round, and then the later of the two stands.
    pub fn settle(&mut self, currency: Currency, booked: &Booked) {
        self.settle_gift(currency, booked, 0);
    }

    /// The same when so much of it is what a room has had them given, and expects.
    pub fn settle_gift(&mut self, currency: Currency, booked: &Booked, amount: i32) {
        let balance = self.balances.entry(currency).or_default();
        if booked.line > balance.line {
            *balance = Balance {
                amount: booked.after,
                line: booked.line,
            };
        }
        if let Some(pocket) = &self.pocket {
            let has = self.amount(currency);
            pocket.settle_money(currency.get(), amount, Some(has));
        }
    }
}

/// By which name a booking is in the books. No two have the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Name {
    /// One nobody has had before, behind this, and with something behind it for each of those that are
    /// booked together.
    New(String, String),
    /// This one, for what can only be booked once.
    Only(String),
}

/// A change to what somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    /// Its name.
    pub name: Name,
    /// Whose money it is.
    pub user: i32,
    /// Who does it, if it is anybody.
    pub by: Option<i32>,
    /// What it is.
    pub what: &'static str,
    /// What for.
    pub reason: String,
    /// Of what.
    pub currency: Currency,
    /// How much they get, or, below zero, lose.
    pub amount: i32,
    /// The piece of furniture it is for, if it is.
    pub item: Option<i32>,
    /// Anything more there is to say about it.
    pub note: String,
}

impl Booking {
    /// Money for somebody, or, below zero, from them, for a reason of the hotel's.
    #[must_use]
    pub fn grant(user: i32, currency: Currency, amount: i32, reason: &str) -> Self {
        let name = if currency == Currency::CREDITS {
            format!("credits:{user}")
        } else {
            format!("currency:{user}:{}", currency.get())
        };
        Self {
            name: Name::New(name, String::new()),
            user,
            by: Some(user),
            what: match (currency == Currency::CREDITS, amount > 0) {
                (true, true) => "credit_grant",
                (true, false) => "credit_debit",
                (false, true) => "currency_grant",
                (false, false) => "currency_debit",
            },
            reason: reason.to_owned(),
            currency,
            amount,
            item: None,
            note: String::new(),
        }
    }

    /// The same, by somebody of the staff who has typed a command for it.
    #[must_use]
    pub fn by_command(
        user: i32,
        currency: Currency,
        amount: i32,
        command: &str,
        staff: i32,
    ) -> Self {
        Self {
            name: Name::New(format!("{command}:{staff}"), String::new()),
            by: Some(staff),
            ..Self::grant(user, currency, amount, &format!("command.{command}"))
        }
    }

    /// What somebody is paid for getting to a level of an achievement, by what that is written down as.
    #[must_use]
    pub fn for_level(
        user: i32,
        name: String,
        (currency, reward): (Currency, i32),
        achievement: &str,
    ) -> Self {
        Self {
            name: Name::Only(name),
            what: "achievement_reward",
            note: achievement.to_owned(),
            ..Self::grant(user, currency, reward, "achievement.level")
        }
    }

    /// What a piece of furniture is worth, for whoever gives it up.
    #[must_use]
    pub fn for_furniture(user: i32, item: i32, worth: Worth, furniture: &str) -> Self {
        Self {
            name: Name::Only(format!("furniture-redeem:{item}")),
            what: "furniture_redeem",
            item: Some(item),
            note: furniture.to_owned(),
            ..Self::grant(user, worth.currency, worth.amount, "furniture.redeem")
        }
    }

    /// What somebody pays for something in the shop, by the name of the purchase and what sets this
    /// part of it apart. What is made up of more than one sort of thing goes by another name.
    #[must_use]
    pub fn purchase(
        user: i32,
        currency: Currency,
        price: i32,
        (purchase, part): (&str, &str),
        is_mixed: bool,
    ) -> Self {
        let (what, reason) = if is_mixed {
            ("catalog_payment_reserve", "catalog.payment.reserve")
        } else {
            ("catalog_purchase", "catalog.purchase")
        };
        Self {
            name: Name::Only(format!("{purchase}:{part}")),
            what,
            note: purchase.to_owned(),
            ..Self::grant(user, currency, price.saturating_neg(), reason)
        }
    }

    /// Credits for somebody who has traded for furniture that stood for them, by what the trade is
    /// written down as.
    #[must_use]
    pub fn for_trade(user: i32, from: i32, credits: i32, log: u64) -> Self {
        Self {
            name: Name::New("room-trade".to_owned(), format!(":recipient:{user}")),
            by: Some(from),
            what: "trade_credit_conversion",
            note: format!("tradeId={log}"),
            ..Self::grant(user, Currency::CREDITS, credits, "room.trade.credit_furni")
        }
    }

    /// What somebody pays to rent something for longer or to have it for good: so many credits, and so much of
    /// another currency. What is nothing is not booked.
    #[must_use]
    pub fn for_rent(user: i32, credits: i32, (currency, points): (Currency, i32)) -> Vec<Self> {
        let part = |currency, price: i32, suffix: &str| Self {
            name: Name::New(format!("catalog-payment:{user}"), suffix.to_owned()),
            what: "catalog_payment_reserve",
            note: format!("catalog-payment:{user}"),
            ..Self::grant(
                user,
                currency,
                price.saturating_neg(),
                "catalog.payment.reserve",
            )
        };
        let mut parts = Vec::new();
        if credits != 0 {
            parts.push(part(Currency::CREDITS, credits, ":credits"));
        }
        if points != 0 {
            parts.push(part(currency, points, ":points"));
        }
        parts
    }

    /// What somebody pays to rent a space in a room.
    #[must_use]
    pub fn for_space(user: i32, item: i32, price: i32) -> Self {
        Self {
            name: Name::New(format!("rentable_space:{item}:{user}"), String::new()),
            ..Self::grant(
                user,
                Currency::CREDITS,
                price.saturating_neg(),
                "rentable_space.rent",
            )
        }
    }

    /// Both sides of what one pays the other.
    #[must_use]
    pub fn payment(from: i32, to: i32, currency: Currency, amount: i32) -> [Self; 2] {
        let side = |user, amount: i32, suffix: &str, what, note| Self {
            name: Name::New(format!("cmd_pay:{from}"), suffix.to_owned()),
            by: Some(from),
            what,
            note,
            ..Self::grant(user, currency, amount, "command.cmd_pay")
        };
        [
            side(
                from,
                amount.saturating_neg(),
                ":debit",
                "pay_debit",
                format!("to={to}"),
            ),
            side(to, amount, ":credit", "pay_credit", format!("from={from}")),
        ]
    }

    /// What somebody has after it who had this much, or `None` when that cannot be: nobody has less
    /// than nothing, or more than can be counted.
    #[must_use]
    pub const fn applied_to(&self, before: i32) -> Option<i32> {
        if before < 0 || self.amount == 0 || !self.currency.exists() {
            return None;
        }
        match before.checked_add(self.amount) {
            Some(after) if after >= 0 => Some(after),
            _ => None,
        }
    }
}

/// A line in the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Booked {
    /// What they have now.
    pub after: i32,
    /// Which line it is. A later one has a higher number.
    pub line: u64,
}

/// What came of bookings that are to be done together or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// They are done: a line for each.
    Done(Vec<Booked>),
    /// None is, for this one of them, counted from 0, cannot be.
    Refused(usize),
}

impl Verdict {
    /// The line about the first, if they are done.
    #[must_use]
    pub fn first(&self) -> Option<Booked> {
        match self {
            Self::Done(lines) => lines.first().copied(),
            Self::Refused(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Booked, Booking, Currency, Purse};

    #[test]
    fn the_later_line_stands_whichever_is_heard_first() {
        let mut purse = Purse::new([(Currency::CREDITS, 10), (Currency::DUCKETS, -3)]);
        assert_eq!(purse.amount(Currency::DUCKETS), 0);
        purse.settle(Currency::CREDITS, &Booked { after: 30, line: 8 });
        purse.settle(Currency::CREDITS, &Booked { after: 20, line: 7 });
        assert_eq!(purse.amount(Currency::CREDITS), 30);
        purse.settle(Currency::DUCKETS, &Booked { after: 5, line: 1 });
        assert_eq!(purse.amount(Currency::DUCKETS), 5);
    }

    #[test]
    fn a_pocket_has_in_it_what_the_purse_has_now() {
        let amounts = [(Currency::CREDITS, 10), (Currency::DIAMONDS, 3)];
        let mut purse = Purse::new(amounts);
        let pocket = purse.pocket([Currency::DUCKETS, Currency::DIAMONDS, Currency::DIAMONDS]);
        let there = || (pocket.credits(), pocket.points(), pocket.diamonds());
        assert_eq!(there(), (10, 0, 3));

        purse.settle(Currency::DUCKETS, &Booked { after: 7, line: 1 });
        purse.settle(Currency::DIAMONDS, &Booked { after: 4, line: 2 });
        assert_eq!(there(), (10, 7, 4));
        assert_eq!(pocket.duckets(), 7);
    }

    #[test]
    fn nobody_has_less_than_nothing_or_more_than_can_be_counted() {
        let of = |amount| Booking::grant(1, Currency::CREDITS, amount, "why");
        assert_eq!(of(-10).applied_to(10), Some(0));
        assert_eq!(of(-11).applied_to(10), None);
        assert_eq!(of(1).applied_to(i32::MAX), None);
        assert_eq!(of(0).applied_to(10), None);
        let nothing = Booking::grant(1, Currency::new(-2), 1, "why");
        assert_eq!(nothing.applied_to(10), None);
    }
}
