//! Rooms that are sold with all that is in them.
//!
//! A page of the shop can stand for a room. Whoever buys what is on it gets a room of their own that is
//! like that one.

pub mod packet;
pub(crate) mod table;

use crate::purse::{Booked, Currency};
use crate::shop::NewBadge;

/// What the page of a room is known by to links, before the number of the room.
pub const PAGE: &str = "room_bundle_";

/// A room for sale that is the room of somebody who is not staff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayersRoom {
    /// The page it is sold on.
    pub page: i32,
    /// The room.
    pub room: i32,
    /// What its owner is called.
    pub owner: String,
}

/// Somebody buys a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sale {
    /// Who.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// The room that theirs is to be like.
    pub room: i32,
    /// How many rooms they may have.
    pub most: i32,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs besides.
    pub points: i32,
    /// What the points are of.
    pub currency: Currency,
    /// Whether they have no end of credits, and so pay none.
    pub is_spared_credits: bool,
    /// The same of everything else.
    pub is_spared_points: bool,
    /// Whether the bots come with it.
    pub has_bots: bool,
    /// The badges that come with it.
    pub badges: Vec<String>,
}

/// What came of that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sold {
    /// They have it.
    Done {
        /// The number of their room.
        room: i32,
        /// What it is called.
        name: String,
        /// What they paid.
        paid: Vec<(Currency, i32, Booked)>,
        /// The badges they did not have yet.
        badges: Vec<NewBadge>,
    },
    /// They have this many rooms already, which is as many as they may.
    TooMany(i32),
    /// They cannot pay for it.
    TooPoor,
    /// The room it is to be like is not there.
    NoRoom,
}

/// Somebody puts up a room for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForSale {
    /// Which.
    pub room: i32,
    /// The page that its page is to be under.
    pub parent: i32,
    /// The rank that it takes to see it.
    pub min_rank: i32,
    /// What it is to cost in credits.
    pub credits: i32,
    /// What it is to cost besides.
    pub points: i32,
    /// What the points are of.
    pub currency: i32,
}

impl ForSale {
    /// Whether anybody can pay for it, in a hotel that has these other currencies.
    #[must_use]
    pub fn has_sound_price(&self, currencies: &[String]) -> bool {
        let is_known = || {
            let wanted = self.currency.to_string();
            currencies.iter().any(|number| number.trim() == wanted)
        };
        self.credits >= 0 && self.points >= 0 && (self.points == 0 || is_known())
    }
}

/// What stands in the name of a room, or in what is said of it, for whoever gets one like it.
const NEW_OWNER: &str = "%username%";

/// The most characters the name of a room has in the database.
pub(crate) const LONGEST_NAME: usize = 60;

/// The most characters there are of what is said of a room.
pub(crate) const LONGEST_DESCRIPTION: usize = 512;

/// The same text for the room of this owner, up to so many characters. `None` when it says nothing of an owner.
#[must_use]
pub fn filled_in(text: &str, owner: &str, longest: usize) -> Option<String> {
    let has_place = text.contains(NEW_OWNER);
    let fits = |text: String| text.chars().take(longest).collect();
    has_place.then(|| fits(text.replace(NEW_OWNER, owner)))
}

/// Writes down what is in a room for its offer: how many of what, and one of the piece that the offer may
/// name besides.
#[must_use]
pub fn written(inside: &[(i32, i64)], besides: &str) -> String {
    let besides = besides.parse::<i32>().ok();
    let others = inside
        .iter()
        .copied()
        .filter(|&(article, _)| Some(article) != besides);
    let besides = besides.map(|article| (article, 1));
    others
        .chain(besides)
        .fold(String::new(), |all, (article, count)| {
            all + &format!("{article}:{count};")
        })
}

#[cfg(test)]
mod tests {
    use super::{ForSale, written};

    #[test]
    fn a_piece_besides_takes_the_place_of_the_same_in_the_room() {
        assert_eq!(written(&[(3, 2), (7, 1)], ""), "3:2;7:1;");
        assert_eq!(written(&[(3, 2), (7, 1)], "3"), "7:1;3:1;");
        assert_eq!(written(&[], ""), "");
    }

    #[test]
    fn a_room_is_only_sold_for_money_there_is() {
        let listing = |credits, points, currency| ForSale {
            room: 1,
            parent: -1,
            min_rank: 1,
            credits,
            points,
            currency,
        };
        let known = ["0".to_owned(), " 5".to_owned()];
        assert!(listing(0, 0, 77).has_sound_price(&known));
        assert!(listing(3, 2, 5).has_sound_price(&known));
        assert!(!listing(3, 2, 7).has_sound_price(&known));
        assert!(!listing(-1, 0, 5).has_sound_price(&known));
        assert!(!listing(1, -2, 5).has_sound_price(&known));
    }
}
