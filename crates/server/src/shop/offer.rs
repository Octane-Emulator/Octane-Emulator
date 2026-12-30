//! What the shop sells.

use std::collections::HashMap;

use super::contents::Contents;
use crate::furniture::{Article, Catalogue, Sort};

/// How long an effect lasts of which it does not say, in seconds.
const EFFECT_LASTS: i32 = 86_400;
/// How long an effect may last at most.
const EFFECT_LASTS_AT_MOST: i32 = 31_536_000;

/// An offer as it is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredOffer {
    /// Its number.
    pub id: i32,
    /// What is in it, as the database writes it.
    pub contents: String,
    /// The page it is on.
    pub page: i32,
    /// What it is called.
    pub name: String,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs in the other currency.
    pub points: i32,
    /// Which currency that is.
    pub currency: i32,
    /// How many of what is in it somebody gets.
    pub amount: i32,
    /// How many there are of it in all, or 0 when there is no end to them.
    pub edition: i32,
    /// How many of those have been sold, as the database says.
    pub sold: i32,
    /// What else there is to say of what is in it.
    pub details: String,
    /// Whether it is only for the club.
    pub is_for_the_club: bool,
    /// Whether many may be bought at once.
    pub is_cheaper_by_the_dozen: bool,
    /// The number a client looks it up by, or less than 1.
    pub finds: i32,
    /// Its place on the page.
    pub position: i32,
    /// For how many days it is rented out, or 0 when it is sold.
    pub rented_for: i32,
    /// The icon it is, or 0 when it is none.
    pub icon: i32,
}

impl StoredOffer {
    /// Why it cannot be sold, if it cannot.
    pub(super) const fn problem(&self) -> Option<&'static str> {
        if self.id <= 0 {
            return Some("its number is not above zero");
        }
        if self.credits < 0 || self.points < 0 {
            return Some("it costs less than nothing");
        }
        if self.currency < 0 {
            return Some("there is no such currency");
        }
        if self.amount <= 0 {
            return Some("there is less than one of it");
        }
        // Of what there is no end to it says nothing how many are sold. It is what is left of when there was one.
        let is_oversold = self.edition > 0 && self.sold > self.edition;
        if self.sold < 0 || self.edition < 0 || is_oversold {
            return Some("there cannot be this many sold");
        }
        None
    }
}

/// An offer of the shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What is stored of it.
    pub record: StoredOffer,
    /// Every piece in it, once each. Those the hotel does not have are not among them.
    pub articles: Vec<i32>,
    amounts: HashMap<i32, i32>,
    /// Whether it may be given to somebody.
    pub is_giftable: bool,
    /// Whether many of it are cheaper together.
    pub has_discount: bool,
}

/// Whether what is called this stands for credits.
fn is_credit(name: &str) -> bool {
    name.starts_with("cf_") || name.starts_with("cfc_")
}

impl Offer {
    pub(super) fn new(record: StoredOffer, contents: Contents, catalogue: &Catalogue) -> Self {
        let known = |id: &i32| catalogue.article(*id).is_some();
        let articles: Vec<i32> = contents.articles.into_iter().filter(known).collect();
        let mut offer = Self {
            record,
            articles,
            amounts: contents.amounts,
            is_giftable: false,
            has_discount: false,
        };
        offer.has_discount = offer.is_worth_a_discount(catalogue);
        // Only one piece by itself is ever given.
        let lone = contents.lone.and_then(|id| catalogue.article(id));
        offer.is_giftable =
            lone.is_some_and(|article| article.is_giftable) && offer.can_be_wrapped(catalogue);
        offer
    }

    fn is_worth_a_discount(&self, catalogue: &Catalogue) -> bool {
        let name = self.record.name.to_lowercase();
        let of_what = self
            .articles
            .iter()
            .filter_map(|&id| catalogue.article(id))
            .map(|article| article.definition.name.to_lowercase());
        self.record.is_cheaper_by_the_dozen
            && self.record.icon <= 0
            && self.record.amount == 1
            && self.record.edition <= 0
            && self.amounts.len() <= 1
            && !is_credit(&name)
            && !name.starts_with("rentable_bot_")
            && of_what
                .into_iter()
                .all(|name| !is_credit(&name) && !name.starts_with("rentable_bot"))
    }

    fn can_be_wrapped(&self, catalogue: &Catalogue) -> bool {
        self.record.icon <= 0
            && self.record.rented_for <= 0
            && self.is_single()
            && self
                .articles
                .iter()
                .filter_map(|&id| catalogue.article(id))
                .all(|article| article.is_giftable && self.fits_a_box(article))
    }

    /// Whether it is one piece and no more.
    #[must_use]
    pub fn is_single(&self) -> bool {
        self.record.amount <= 1 && self.articles.len() == 1
    }

    /// Whether this, which is in it, goes into a box.
    #[must_use]
    pub fn fits_a_box(&self, article: &Article) -> bool {
        let name = article.definition.name.as_str();
        self.amount_of(article.definition.id) <= 1
            && article.sort != Sort::Badge
            && !article.is_bot()
            && !article.is_pet()
            && !name.contains("avatar_effect")
            && !article.is_of_a_guild
    }

    /// How many of a piece are in it.
    #[must_use]
    pub fn amount_of(&self, article: i32) -> i32 {
        let amount = self.amounts.get(&article).copied();
        amount.unwrap_or(self.record.amount)
    }

    /// Whether there is an end to it.
    #[must_use]
    pub const fn is_limited(&self) -> bool {
        self.record.edition > 0
    }

    /// The number a client finds it by, if it does.
    #[must_use]
    pub const fn found_by(&self) -> Option<i32> {
        if self.record.finds > 0 {
            Some(self.record.finds)
        } else if self.has_discount {
            Some(self.record.id)
        } else {
            None
        }
    }

    /// For how many seconds somebody has the effect that is in it, or 0 when it is for good.
    #[must_use]
    pub fn effect_lasts(&self) -> i32 {
        let text = self.record.details.trim();
        if text.eq_ignore_ascii_case("permanent") {
            return 0;
        }
        text.parse().map_or(EFFECT_LASTS, |seconds: i32| {
            seconds.clamp(0, EFFECT_LASTS_AT_MOST)
        })
    }

    /// What the bot in it looks like.
    #[must_use]
    pub fn figure(&self) -> &str {
        let details = self.record.details.as_str();
        details
            .split(';')
            .find_map(|part| part.strip_prefix("figure:"))
            .unwrap_or(details)
    }
}

#[cfg(test)]
mod tests {
    use super::StoredOffer;

    #[test]
    fn only_what_there_is_an_end_to_can_be_sold_too_often() {
        let is_sold = |edition, sold| {
            let offer = StoredOffer {
                id: 1,
                amount: 1,
                edition,
                sold,
                ..StoredOffer::default()
            };
            offer.problem().is_none()
        };
        assert!(is_sold(10, 0) && is_sold(10, 10));
        assert!(!is_sold(10, 11), "more than there are");
        assert!(is_sold(0, 14), "it was limited once, and is no more");
        assert!(!is_sold(0, -1) && !is_sold(-1, 0));
    }
}
