//! The wheel of fortune, which somebody spins in a window of their client: for nothing so many times a day, and for money or
//! with what they have won after that. The wheel on a wall of a room is something else (`room/chore.rs` in `polaris-game`).

pub mod packet;
pub(crate) mod table;

use std::collections::VecDeque;

use crate::chat::shorten;
use crate::furniture::Catalogue;
use crate::prize::Present;
use crate::purse::{Booking, Currency, Name};
use crate::shop::Good;

/// How many of those who won last are shown.
pub(crate) const WINNERS: usize = 50;
/// How many slices somebody can put on the wheel at once.
pub const MOST_SLICES: i32 = 64;
/// How long what is written on a slice is at most.
const LONGEST_TEXT: usize = 64;
/// How much of anything a slice gives at most, how many copies of furniture, and how much it weighs.
const MOST: i32 = 1_000_000;
const MOST_COPIES: i32 = 100;
const HEAVIEST: i32 = 1_000_000;
/// How many spins somebody can keep.
pub(crate) const MOST_SPINS: i32 = 10_000;
/// Whom a badge from the wheel is said to be from.
pub const GIVER: &str = "Fortune Wheel";

/// How the wheel is run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelCare {
    /// Whether anybody can spin it.
    pub is_on: bool,
    /// How often somebody spins it for nothing each day.
    pub free: i32,
    /// What another time costs. Nobody can buy one for nothing.
    pub costs: i32,
    /// In which currency.
    pub currency: Currency,
}

impl Default for WheelCare {
    fn default() -> Self {
        Self {
            is_on: true,
            free: 1,
            costs: 50,
            currency: Currency::DIAMONDS,
        }
    }
}

/// How often somebody can still spin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Balance {
    /// For nothing, today.
    pub free: i32,
    /// With what they have bought and won, which they keep.
    pub extra: i32,
}

/// The day on which there are new spins for nothing, counted from 1970.
#[must_use]
pub fn day(seconds: i64) -> i32 {
    i32::try_from(seconds.div_euclid(24 * 60 * 60)).unwrap_or(i32::MAX)
}

/// Something the wheel can stop at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Slice {
    /// Its number, or nothing above 0 for one that is new.
    pub id: i32,
    /// What it gives: `credits`, `points`, `spin`, `item`, `badge` or `nothing`.
    pub kind: String,
    /// Which piece of furniture or badge.
    pub value: String,
    /// How much of it.
    pub amount: i32,
    /// The currency of points.
    pub currency: i32,
    /// How often the wheel stops here, beside the others.
    pub weight: i32,
    /// What is written on it.
    pub label: String,
}

/// What somebody gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gift {
    /// So many more spins.
    Spins(i32),
    /// Anything else, or nothing.
    Present(Box<Present>),
}

/// A text as long as there is room for it. Where the emulator cuts a sign in two, its database makes a question mark of the
/// half that is left.
fn cut(text: &str) -> String {
    let short = shorten(text, LONGEST_TEXT);
    let is_halved = short.len() < text.len() && short.encode_utf16().count() < LONGEST_TEXT;
    format!("{short}{}", if is_halved { "?" } else { "" })
}

impl Slice {
    /// The same within what there may be. What nobody knows gives nothing.
    #[must_use]
    pub fn checked(self) -> Self {
        let is_known = matches!(
            &*self.kind,
            "credits" | "points" | "spin" | "item" | "badge" | "nothing"
        );
        Self {
            kind: if is_known {
                self.kind
            } else {
                "nothing".to_owned()
            },
            value: cut(&self.value),
            label: cut(&self.label),
            amount: self.amount.clamp(0, MOST),
            weight: self.weight.clamp(0, HEAVIEST),
            ..self
        }
    }

    /// The piece of furniture it gives.
    fn article(&self) -> Option<i32> {
        let number = self.value.trim_matches(|sign| sign <= ' ').parse();
        number.ok().filter(|_| self.kind == "item")
    }

    /// What somebody gets whose spin ends here.
    #[must_use]
    pub fn gift(&self, user: i32, catalogue: &Catalogue) -> Gift {
        let amount = self.amount.clamp(0, MOST);
        let mut present = Present::nothing(user);
        match &*self.kind {
            "spin" => return Gift::Spins(amount),
            "credits" if amount > 0 => {
                let pay = Booking::grant(user, Currency::CREDITS, amount, "economy.api.credits");
                present.pay = Some(pay);
            }
            "points" if amount > 0 => {
                let currency = Currency::new(self.currency);
                present.pay = Some(Booking {
                    // Credits as well are written down as points here.
                    name: Name::New(format!("currency:{user}:{}", self.currency), String::new()),
                    what: "currency_grant",
                    ..Booking::grant(user, currency, amount, "economy.api.currency")
                });
            }
            "badge" if !self.value.is_empty() => {
                present.goods.push(Good::Badge(self.value.clone()));
            }
            "item" => {
                let article = self.article().filter(|id| catalogue.article(*id).is_some());
                let copies = 0..amount.min(MOST_COPIES);
                let pieces = article.into_iter().flat_map(|article| {
                    copies.clone().map(move |_| Good::Furniture {
                        article,
                        state: String::new(),
                        badge: None,
                        is_pair: false,
                        is_hopper: false,
                        guild: None,
                    })
                });
                present.goods.extend(pieces);
            }
            _ => {}
        }
        Gift::Present(Box::new(present))
    }
}

/// Somebody who has won, as they were then.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Winner {
    /// What they were called.
    pub name: String,
    /// What they looked like.
    pub figure: String,
    /// What was written on the slice.
    pub label: String,
}

/// The wheel: what is on it, and who has won last.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wheel {
    /// Its slices, all the way round.
    pub slices: Vec<Slice>,
    /// Those who have won, the last first.
    pub winners: VecDeque<Winner>,
}

impl Wheel {
    /// Where it stops, given a way to get a number nobody can tell before that is below what is asked. `None` when it has
    /// nothing to stop at.
    #[must_use]
    pub fn turn(&self, below: impl FnOnce(i32) -> i32) -> Option<&Slice> {
        let weights = self.slices.iter().map(|slice| slice.weight.max(0));
        let whole = weights.clone().fold(0, i32::wrapping_add);
        if whole <= 0 {
            return None;
        }
        let stop = below(whole);
        let mut passed = 0_i32;
        let found = self.slices.iter().zip(weights).find(|(_, weight)| {
            passed = passed.wrapping_add(*weight);
            stop < passed
        });
        found.map(|(slice, _)| slice).or(self.slices.last())
    }

    /// Somebody has won.
    pub fn won(&mut self, winner: Winner) {
        self.winners.push_front(winner);
        self.winners.truncate(WINNERS);
    }
}

/// Somebody spins the wheel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spin {
    /// Who.
    pub user: i32,
    /// On which day.
    pub day: i32,
    /// How often they can for nothing on each.
    pub free: i32,
    /// What they get.
    pub gift: Gift,
    /// When it is, in seconds since 1970.
    pub now: i64,
}

#[cfg(test)]
mod tests {
    use super::{Slice, Wheel, Winner, day};

    fn slice(id: i32, weight: i32) -> Slice {
        Slice {
            id,
            weight,
            ..Slice::default()
        }
    }

    #[test]
    fn the_wheel_stops_as_often_as_each_slice_weighs() {
        let wheel = |weights: &[i32]| Wheel {
            slices: (1..).zip(weights).map(|(id, w)| slice(id, *w)).collect(),
            ..Wheel::default()
        };
        let stops = |weights: &[i32], stop| wheel(weights).turn(|_| stop).map(|slice| slice.id);
        let at = [0, 1, 2, 4, 5].map(|stop| stops(&[2, 0, 3, -7, 1], stop));
        assert_eq!(at, [1, 1, 3, 3, 5].map(Some));
        assert_eq!(stops(&[], 0), None);
        assert_eq!(stops(&[0, -1], 0), None);
        assert_eq!(stops(&[i32::MAX, 1], 0), None, "more than can be counted");
    }

    #[test]
    fn a_slice_is_put_within_what_there_may_be() {
        let slice = Slice {
            kind: "gold".to_owned(),
            value: format!("{}😀", "a".repeat(63)),
            label: "b".repeat(70),
            amount: -4,
            weight: 2_000_000,
            ..Slice::default()
        };
        let slice = slice.checked();
        assert_eq!(
            (&*slice.kind, slice.amount, slice.weight),
            ("nothing", 0, 1_000_000)
        );
        assert_eq!(slice.value, format!("{}?", "a".repeat(63)));
        assert_eq!(slice.label.len(), 64);
    }

    #[test]
    fn only_the_last_winners_are_kept() {
        let mut wheel = Wheel::default();
        for number in 0..60 {
            wheel.won(Winner {
                label: number.to_string(),
                ..Winner::default()
            });
        }
        let first = wheel.winners.front().map(|winner| winner.label.as_str());
        assert_eq!((wheel.winners.len(), first), (50, Some("59")));
        assert_eq!((day(86_399), day(86_400)), (0, 1));
    }
}
