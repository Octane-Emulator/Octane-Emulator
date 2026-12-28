//! What the hotel's settings say about money.

use std::time::Duration;

use super::Currency;
use crate::account::Allowance;

/// What the hotel's settings say about money.
#[derive(Debug, Clone, PartialEq)]
pub struct MoneyCare {
    /// The currency meant when nobody says which.
    pub primary: Currency,
    /// The one that is called diamonds.
    pub diamonds: Currency,
    /// The currencies clients are told of, as they are written down.
    pub shown: Vec<String>,
    /// What people call currencies, and the number of each.
    pub names: Vec<(String, i32)>,
    /// Whether furniture of which the name begins with `CFC_` can be given up for money.
    pub exchanges_cfc: bool,
    /// What people get for being in the hotel.
    pub payouts: Vec<Payout>,
}

impl MoneyCare {
    /// The numbers of the currencies clients are told of, or `None` when one of them is no number: a
    /// client is then told of none.
    #[must_use]
    pub fn told(&self) -> Option<Vec<Currency>> {
        let numbers = self.shown.iter().map(|number| number.parse().ok());
        numbers.map(|number| number.map(Currency::new)).collect()
    }

    /// The currency somebody means who types this for one, and what it is called. More than one of it
    /// may have an `s` behind it.
    #[must_use]
    pub fn meant(&self, typed: &str) -> Option<(Currency, &str)> {
        let typed = typed.to_lowercase();
        if typed == "credits" || typed == "credit" {
            return Some((Currency::CREDITS, "credits"));
        }
        let is_meant =
            |name: &str| typed == name || typed.strip_suffix('s').is_some_and(|one| one == name);
        let mut names = self.names.iter().filter(|(name, _)| name != "credits");
        let (name, number) = names.find(|(name, _)| is_meant(name))?;
        (*number >= 0).then(|| (Currency::new(*number), name.as_str()))
    }

    /// The currency a word has the name of in it: the longest, if there is more than one.
    pub(super) fn currency_in(&self, word: &str) -> Option<Currency> {
        if word.contains("credit") {
            return Some(Currency::CREDITS);
        }
        let mut found: Option<&(String, i32)> = None;
        for named in self.names.iter().filter(|(name, _)| word.contains(name)) {
            if found.is_none_or(|found| named.0.len() > found.0.len()) {
                found = Some(named);
            }
        }
        found
            .filter(|&&(_, number)| number >= 0)
            .map(|&(_, number)| Currency::new(number))
    }
}

impl Default for MoneyCare {
    fn default() -> Self {
        Self {
            diamonds: Currency::DIAMONDS,
            primary: Currency::DUCKETS,
            shown: Vec::new(),
            names: Vec::new(),
            exchanges_cfc: true,
            payouts: Vec::new(),
        }
    }
}

/// Which amount of somebody's rank they get.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The credits.
    Credits,
    /// The duckets.
    Duckets,
    /// The points.
    Points,
    /// The points for the game of the week.
    Week,
}

/// What everybody in the hotel gets every so often.
#[derive(Debug, Clone, PartialEq)]
pub struct Payout {
    /// How much.
    pub source: Source,
    /// Of what.
    pub currency: Currency,
    /// How often.
    pub every: Duration,
    /// Whether those get nothing who are in no room.
    pub passes_over_the_front: bool,
    /// Whether those get nothing who are asleep.
    pub passes_over_the_idle: bool,
    /// How many times as much those get who are in the club.
    pub in_club: f64,
}

impl Payout {
    /// How much somebody gets whose rank gives this, or nothing.
    #[must_use]
    pub fn amount(&self, allowance: &Allowance, is_in_club: bool) -> Option<i32> {
        let amount = match self.source {
            Source::Credits => allowance.credits,
            Source::Duckets => allowance.duckets,
            Source::Points => allowance.points,
            Source::Week => allowance.week,
        };
        let amount = if is_in_club {
            times(amount, self.in_club)
        } else {
            amount
        };
        let is_paid = if self.source == Source::Week {
            amount > 0
        } else {
            amount != 0
        };
        is_paid.then_some(amount)
    }

    /// Why, as the books have it.
    #[must_use]
    pub const fn reason(&self) -> &'static str {
        match self.source {
            Source::Credits => "economy.api.credits",
            Source::Duckets => "economy.api.pixels",
            Source::Points | Source::Week => "economy.api.currency",
        }
    }
}

/// Some times as much, without what is behind the point.
#[expect(
    clippy::cast_possible_truncation,
    reason = "what is behind the point is to go, and what is too large to be as large as can be"
)]
fn times(amount: i32, by: f64) -> i32 {
    (f64::from(amount) * by) as i32
}

#[cfg(test)]
mod tests {
    use super::{Currency, MoneyCare, Payout, Source};
    use crate::account::Allowance;

    #[test]
    fn people_may_say_one_or_more_of_a_currency() {
        let names = [("ducket", 0), ("shell", -2)];
        let care = MoneyCare {
            names: names.map(|(name, number)| (name.to_owned(), number)).into(),
            ..MoneyCare::default()
        };
        let meant = |typed| care.meant(typed).map(|(currency, _)| currency.get());
        assert_eq!(meant("Credit"), Some(-1));
        assert_eq!(meant("DUCKETS"), Some(0));
        assert_eq!(meant("ducket"), Some(0));
        assert_eq!(meant("shells"), None);
        assert_eq!(meant("gold"), None);
    }

    #[test]
    fn a_client_is_told_of_no_currency_when_one_is_no_number() {
        let told = |shown: &[&str]| {
            let shown = shown.iter().map(|&number| number.to_owned()).collect();
            let care = MoneyCare {
                shown,
                ..MoneyCare::default()
            };
            care.told().map(|told| told.len())
        };
        assert_eq!(told(&["0", "5"]), Some(2));
        assert_eq!(told(&["0", ""]), None);
    }

    #[test]
    fn those_in_the_club_get_more_without_what_is_behind_the_point() {
        let payout = Payout {
            source: Source::Credits,
            currency: Currency::CREDITS,
            every: std::time::Duration::ZERO,
            passes_over_the_front: false,
            passes_over_the_idle: false,
            in_club: 1.5,
        };
        let allowance = Allowance {
            credits: 5,
            week: -1,
            ..Allowance::default()
        };
        assert_eq!(payout.amount(&allowance, false), Some(5));
        assert_eq!(payout.amount(&allowance, true), Some(7));
        let of = |source| Payout {
            source,
            ..payout.clone()
        };
        assert_eq!(of(Source::Points).amount(&allowance, true), None);
        assert_eq!(of(Source::Week).amount(&allowance, false), None);
    }
}
