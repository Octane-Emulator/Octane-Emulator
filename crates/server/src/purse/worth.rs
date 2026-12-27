//! What furniture is worth that somebody may give up for money: it is in its name.

use super::{Currency, MoneyCare};

/// What something is worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worth {
    /// Of what.
    pub currency: Currency,
    /// How much.
    pub amount: i32,
}

impl Worth {
    /// What a piece of furniture of this name is worth, or `None` when it is nothing.
    ///
    /// `CF_50_goldbar` is fifty credits, and so is `CFC_50_goldbar` where the hotel says so. `PF_50` is
    /// fifty duckets, `DF_5_10` ten of currency 5, `CF_diamond_10` ten diamonds. In any other name a
    /// word behind the number may say which currency it is of.
    #[must_use]
    pub fn of(name: &str, care: &MoneyCare) -> Option<Self> {
        let part = |index| whole(name.split('_').nth(index)?);
        let is_credit = name.starts_with("CF_") || name.starts_with("CFC_");
        if is_credit && !name.starts_with("CF_") && !care.exchanges_cfc {
            return None;
        }
        let (currency, amount) = if name.starts_with("CF_diamond_") {
            (Currency::DIAMONDS, part(2)?)
        } else if is_credit {
            if name.contains("_diamond_") {
                return None;
            }
            (Currency::CREDITS, part(1)?)
        } else if name.starts_with("PF_") {
            (Currency::DUCKETS, part(1)?)
        } else if name.starts_with("DF_") {
            (
                Currency::new(name.split('_').nth(1)?.parse().ok()?),
                part(2)?,
            )
        } else {
            return Self::named(name, care);
        };
        Some(Self { currency, amount })
    }

    /// The first number in a name, if a word behind it is a currency.
    fn named(name: &str, care: &MoneyCare) -> Option<Self> {
        let mut parts = name.split('_').skip(1);
        let amount = parts.find_map(|part| {
            let is_number = !part.is_empty() && part.bytes().all(|sign| sign.is_ascii_digit());
            is_number.then(|| whole(part)).flatten()
        })?;
        let currency = parts.find_map(|word| care.currency_in(&word.to_lowercase()))?;
        Some(Self { currency, amount })
    }
}

/// A number above zero.
#[must_use]
pub fn whole(text: &str) -> Option<i32> {
    text.parse().ok().filter(|&number| number > 0)
}

#[cfg(test)]
mod tests {
    use super::super::{Currency, MoneyCare};
    use super::Worth;

    #[test]
    fn it_is_in_the_name() {
        let care = MoneyCare {
            exchanges_cfc: false,
            names: vec![
                ("ducket".to_owned(), 0),
                ("duck".to_owned(), 7),
                ("gold".to_owned(), -2),
            ],
            ..MoneyCare::default()
        };
        let worth = |name| {
            let worth = Worth::of(name, &care)?;
            Some((worth.currency.get(), worth.amount))
        };
        assert_eq!(worth("CF_50_goldbar"), Some((-1, 50)));
        assert_eq!(worth("CFC_50_goldbar"), None);
        assert_eq!(worth("CF_diamond_10"), Some((5, 10)));
        assert_eq!(worth("CF_-5"), None);
        assert_eq!(worth("PF_20"), Some((0, 20)));
        assert_eq!(worth("DF_101_3"), Some((101, 3)));
        assert_eq!(worth("DF_101"), None);
        assert_eq!(worth("BCL_1000_belcredits"), Some((-1, 1000)));
        // The longest name that is in it.
        assert_eq!(worth("XX_a_20_Duckets"), Some((0, 20)));
        assert_eq!(worth("XX_20_gold"), None);
        assert_eq!(worth("chair_2"), None);
        assert_eq!(worth("20_credits"), None);

        let care = MoneyCare {
            exchanges_cfc: true,
            ..care
        };
        assert_eq!(Worth::of("CFC_5", &care).map(|worth| worth.amount), Some(5));
        assert_eq!(Currency::CREDITS.get(), -1);
    }
}
