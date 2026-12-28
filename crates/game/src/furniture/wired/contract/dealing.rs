//! The effects that have people deal by contracts, or have them stop, and what comes of it.

use std::sync::Arc;

use super::{Bargain, Layout, Repeats, Times};
use crate::furniture::ItemId;
use crate::furniture::chest::{Chest, Refusal, Term};
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::wired::variable::{Holder, Operand, Subject};

/// How long people have to make up their minds, in seconds.
const SHORTEST: i32 = 30;
const LONGEST: i32 = 3_600;
const USUAL: i32 = 300;

/// How long they had in the oldest rooms, where nobody could say.
const ONCE_USUAL: i32 = 120;

/// What an effect is set to that has people deal by a contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dealing {
    /// The chests that something goes into and comes out of.
    pub chests: Picks,
    /// The contract. There has to be one, and no more.
    pub contracts: Picks,
    /// Whether they can have it more than once.
    pub repeats: Repeats,
    /// How many times. The furniture whose variable it goes by is what was picked for the first two.
    pub times: Operand,
    /// Whether they have only so much time.
    pub is_timed: bool,
    /// How much, in seconds.
    pub seconds: i32,
    /// Who they are.
    pub users: UserSource,
}

impl Default for Dealing {
    fn default() -> Self {
        let picks = |source| Picks {
            source,
            items: Vec::new(),
        };
        Self {
            chests: picks(FurniSource::Picked),
            contracts: picks(FurniSource::SecondPicks),
            repeats: Repeats::Once,
            times: Operand {
                number: 1,
                what: Subject {
                    holder: Holder::Room,
                    furni: picks(FurniSource::Selector),
                    users: UserSource::Selector,
                    ..Subject::default()
                },
                ..Operand::default()
            },
            is_timed: false,
            seconds: USUAL,
            users: UserSource::Trigger,
        }
    }
}

impl Dealing {
    /// The nearest time that people can be given, or the usual if nobody has said any.
    #[must_use]
    pub fn seconds(seconds: Option<i32>) -> i32 {
        seconds.unwrap_or(USUAL).clamp(SHORTEST, LONGEST)
    }

    /// Whether they have only so much time, and how much, for an effect that was set before anybody could say so.
    #[must_use]
    pub const fn once() -> (bool, i32) {
        (true, ONCE_USUAL)
    }

    pub(crate) fn picks(&self) -> impl Iterator<Item = &Picks> {
        [&self.chests, &self.contracts].into_iter()
    }

    pub(in crate::furniture::wired) fn picks_mut(&mut self) -> impl Iterator<Item = &mut Picks> {
        [&mut self.chests, &mut self.contracts].into_iter()
    }
}

/// What an effect is set to that has whoever set it off stop dealing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rescission {
    /// The contracts by which they may be dealing.
    pub contracts: Picks,
    /// Whether it does not matter by which they are.
    pub is_any: bool,
    /// Whether it was set before anybody could say so. Then triggers hear of it even if nobody was dealing.
    pub is_old: bool,
}

impl Default for Rescission {
    fn default() -> Self {
        Self {
            contracts: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            is_any: false,
            is_old: false,
        }
    }
}

/// What somebody is asked to deal by, as the room hands it on.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    /// The contract.
    pub contract: ItemId,
    /// The chests, the one with the lowest number first.
    pub chests: Vec<Arc<Chest>>,
    /// What they give and get, or nothing if they give what they like.
    pub bargain: Option<Bargain>,
    /// How many times they can have it.
    pub times: Times,
    /// What they read, and how that is laid out.
    pub text: String,
    /// How it is laid out.
    pub layout: Layout,
    /// How much time they have, in seconds, if there is an end to it.
    pub seconds: Option<u32>,
}

/// How somebody is to stop dealing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawal {
    /// The contracts by one of which they have to be dealing, or none if it does not matter.
    pub contracts: Option<Vec<ItemId>>,
    /// Whether another proposal is about to come, which their client is told is in place of this.
    pub is_replaced: bool,
    /// What triggers hear of if they were not dealing, if they do at all.
    pub otherwise: Option<ItemId>,
    /// Whether they do not hear of it either way.
    pub is_quiet: bool,
}

/// What has come of a deal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It is done.
    Done(Totals),
    /// Nothing has come of it.
    Failed(Refusal),
}

/// How much has changed hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    /// How many times it was had.
    pub times: i32,
    /// How many pieces of furniture went into chests.
    pub furniture_in: i32,
    /// How many coins did.
    pub coins_in: i32,
    /// How many pieces came out of them.
    pub furniture_out: i32,
    /// How many coins did.
    pub coins_out: i32,
}

impl Totals {
    /// So many times, with this given and this got for it.
    #[must_use]
    pub fn new(times: i32, given: (i32, i32), got: &[Term]) -> Self {
        let (mut furniture, mut coins) = (0_i32, 0_i32);
        for term in got {
            match term {
                Term::Coins(amount) => coins = coins.saturating_add(*amount),
                Term::Furniture(_, amount) => furniture = furniture.saturating_add(*amount),
            }
        }
        Self {
            times: times.max(1),
            furniture_in: given.0.max(0),
            coins_in: given.1.max(0),
            furniture_out: furniture,
            coins_out: coins,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Dealing, Totals};
    use crate::furniture::chest::{Sort, Term};

    #[test]
    fn people_have_some_time_and_not_too_much() {
        let seconds = [None, Some(0), Some(45), Some(9_999)].map(Dealing::seconds);
        assert_eq!(seconds, [300, 30, 45, 3_600]);
    }

    #[test]
    fn everything_that_somebody_gets_is_counted() {
        let sort = Sort {
            is_wall: false,
            article: 1,
            sprite: 1,
            poster: String::new(),
        };
        let got = [
            Term::Coins(5),
            Term::Furniture(sort.clone(), 2),
            Term::Furniture(sort, 1),
        ];
        let totals = Totals::new(0, (4, -1), &got);
        assert_eq!(
            (totals.times, totals.furniture_in, totals.coins_in),
            (1, 4, 0)
        );
        assert_eq!((totals.furniture_out, totals.coins_out), (3, 5));
    }
}
