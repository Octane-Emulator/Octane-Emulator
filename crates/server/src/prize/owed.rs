//! What people have earned and could not be given: a piece of furniture nobody has made yet, or money there was no room for.
//!
//! It waits for them in `users_pending_rewards`, and is tried again each time they come in, so many times. The emulator puts
//! everything there before it gives it. So whoever moves from it may have something waiting as well, that was earned a
//! moment before it stopped.

use super::{Present, Prize, Reward};
use crate::furniture::Catalogue;
use crate::pet::Fauna;
use crate::purse::{Booking, Currency, Name};
use crate::shop::Receipt;
use crate::store::StoreError;

/// What money is called there. Which it is stands behind it.
const MONEY: &str = "points";

/// How many times it is tried. After that it is up to staff.
pub(crate) const MOST_TRIES: i32 = 10;

/// Something somebody has earned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owed {
    /// What it is in the books as. It is given only once by this name.
    pub name: String,
    /// What it is.
    pub reward: Reward,
}

impl Owed {
    /// A reward as it is written down, or `None` when it is nothing.
    pub(super) fn new(name: String, reward: &Reward) -> Option<Self> {
        let (kind, extra) = if let Prize::Money(currency) = reward.prize() {
            (MONEY.to_owned(), currency.get().to_string())
        } else {
            let kind = reward.kind.trim().to_lowercase();
            (kind, reward.extra.trim().to_owned())
        };
        let is_something = match kind.as_str() {
            "" => false,
            MONEY => reward.amount > 0,
            "badge" => !extra.is_empty(),
            _ => true,
        };
        is_something.then_some(Self {
            name,
            reward: Reward {
                kind,
                extra,
                amount: reward.amount,
            },
        })
    }

    /// What somebody gets who is given it, or `None` when the hotel has no such thing.
    #[must_use]
    pub fn present(&self, user: i32, known: (&Catalogue, &Fauna)) -> Option<Present> {
        if self.reward.kind == MONEY {
            let currency = Currency::new(self.reward.extra.parse().ok()?);
            let mut present = Present::nothing(user);
            present.pay = Some(Booking {
                name: Name::Only(self.name.clone()),
                ..Booking::grant(user, currency, self.reward.amount, "quests.reward")
            });
            return Some(present);
        }
        let present = self.reward.promise(user, self.name.clone(), known);
        (!present.is_missing()).then_some(present)
    }
}

/// What the hotel has to keep of it.
pub trait OwedRecords {
    /// What waits for somebody and has not been tried too often, the oldest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn owed(&self, user: i32) -> Result<Vec<Owed>, StoreError>;

    /// Gives somebody something that waits for them, by its name, and it no longer does. `None`, and nothing of it, when they
    /// cannot have it, for which there is no present either when the hotel has no such thing. Then it was tried once more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn settle_owed(
        &self,
        name: &str,
        present: Option<&Present>,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError>;
}

#[cfg(test)]
mod tests {
    use super::Owed;
    use crate::furniture::Catalogue;
    use crate::pet::Fauna;
    use crate::prize::Reward;

    fn owed(kind: &str, extra: &str, amount: i32) -> Option<(String, String)> {
        let reward = Reward {
            kind: kind.to_owned(),
            extra: extra.to_owned(),
            amount,
        };
        let owed = Owed::new("a name".to_owned(), &reward)?;
        Some((owed.reward.kind, owed.reward.extra))
    }

    #[test]
    fn what_is_nothing_is_not_owed() {
        let is = |kind: &str, extra: &str| Some((kind.to_owned(), extra.to_owned()));
        assert_eq!(owed("Credits", "", 5), is("points", "-1"));
        assert_eq!(owed("diamonds", "", 5), is("points", "5"));
        assert_eq!(owed("duckets", "", 0), None);
        assert_eq!(owed(" Badge ", " X ", 0), is("badge", "X"));
        assert_eq!(owed("badge", " ", 1), None);
        assert_eq!(owed("furni", "", 0), is("furni", ""));
        assert_eq!(owed(" ", "", 1), None);
    }

    #[test]
    fn what_the_hotel_does_not_have_stays_owed() {
        let present = |kind: &str, extra: &str| {
            let reward = Reward {
                kind: kind.to_owned(),
                extra: extra.to_owned(),
                amount: 1,
            };
            let owed = Owed {
                name: "a name".to_owned(),
                reward,
            };
            owed.present(7, (&Catalogue::default(), &Fauna::default()))
        };
        assert!(present("points", "0").is_some_and(|present| present.pay.is_some()));
        assert_eq!(present("points", "x"), None);
        assert_eq!(present("furni", "no such chair"), None);
        assert_eq!(present("gold", ""), None);
        assert_eq!(present("pet", "99"), None);
        assert!(present("badge", "X").is_some());
    }
}
