//! What boxes are set to that give people something out of chests, or that go by what is in them.

use super::letters::cut;
use super::setup::Quantifier;
use super::source::{FurniSource, Picks, UserSource};
use super::variable::{Operand, Order};
use crate::furniture::ItemId;
use crate::furniture::chest::{Keeps, Order as Turn};

/// What an effect gives people out of chests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payout {
    /// The chests.
    pub chests: Picks,
    /// What it gives.
    pub what: Payment,
    /// Whether that is everything there is, and not only so much of it.
    pub is_everything: bool,
    /// How much of it otherwise.
    pub amount: Operand,
    /// Who gets it.
    pub users: UserSource,
    /// What they are told with it.
    pub text: String,
    /// Whether their client shows it at once.
    pub is_shown: bool,
}

/// What it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payment {
    /// Coins.
    Coins(Earnings),
    /// Furniture, and which of it first.
    Furniture(Turn),
}

/// What coins are earned by, for whoever counts that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Earnings {
    /// Games.
    #[default]
    Games,
    /// Work.
    Agency,
}

/// What is wrong with a form for a box that has to do with chests, or with contracts that go by them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChestFault {
    /// Something was picked that is no chest for coins, or not one that it can give anything out of.
    NoCoinChest,
    /// The same for furniture.
    NoFurnitureChest,
    /// Something was picked that is no chest.
    NoChest,
    /// Something was picked that is no contract.
    NoContract,
    /// The same, nor anything else that has people deal.
    NoDeal,
}

impl ChestFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NoCoinChest => "wiredfurni.error.require_coin_chests",
            Self::NoFurnitureChest => "wiredfurni.error.require_furni_chests",
            Self::NoChest => "wiredfurni.error.require_chests",
            Self::NoContract => "wiredfurni.error.require_contracts",
            Self::NoDeal => "wiredfurni.error.require_contracts_or_trade_wired",
        }
    }
}

impl Earnings {
    /// Those by a number.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            13 => Self::Agency,
            _ => Self::Games,
        }
    }

    /// Their number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Games => 11,
            Self::Agency => 13,
        }
    }
}

impl Payment {
    /// What a box gives out of chests for this that says no more of it than a number, or nothing.
    #[must_use]
    pub const fn of(keeps: Keeps, number: i32) -> Self {
        match keeps {
            Keeps::Coins => Self::Coins(Earnings::of(number)),
            Keeps::Furniture => Self::Furniture(Turn::of(number)),
        }
    }

    /// The number that says that.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Coins(earnings) => earnings.number(),
            Self::Furniture(turn) => turn.number(),
        }
    }

    /// Which chests it is in.
    #[must_use]
    pub const fn keeps(self) -> Keeps {
        match self {
            Self::Coins(_) => Keeps::Coins,
            Self::Furniture(_) => Keeps::Furniture,
        }
    }
}

impl Payout {
    /// How many lines people are told, and how long they are in all, in the client's units.
    const LINES: usize = 3;
    const LENGTH: usize = 200;

    pub(super) fn fresh(keeps: Keeps) -> Self {
        Self {
            chests: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            what: Payment::of(keeps, 0),
            is_everything: false,
            amount: {
                let mut amount = Operand::fresh();
                amount.number = 1;
                amount.what.furni.source = FurniSource::Selector;
                amount.what.users = UserSource::Selector;
                amount
            },
            users: UserSource::Trigger,
            text: String::new(),
            is_shown: false,
        }
    }

    /// As much of what somebody has typed as people can be told.
    #[must_use]
    pub fn text(typed: &str) -> String {
        let typed = typed.replace('\r', "");
        let lines: Vec<&str> = typed.split('\n').take(Self::LINES).collect();
        cut(&lines.join("\n"), Self::LENGTH)
    }
}

/// What a condition asks of what is in chests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// The chests.
    pub chests: Picks,
    /// What of it counts, or everything.
    pub sorts: Option<Models>,
    /// How the amount has to compare.
    pub order: Order,
    /// With how much.
    pub amount: Operand,
    /// Whether each chest has to have it, or any. Where sorts count it is each sort, in all chests together.
    pub quantifier: Quantifier,
}

/// Furniture that stands for whatever is like it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Models {
    /// The furniture.
    pub picks: Picks,
    /// The number of an article somebody has typed, as they did in the oldest rooms.
    pub article: i32,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            picks: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            article: 0,
        }
    }
}

impl Stored {
    pub(super) fn fresh(is_by_sort: bool) -> Self {
        let source = if is_by_sort {
            FurniSource::SecondPicks
        } else {
            FurniSource::Picked
        };
        Self {
            chests: Picks {
                source,
                items: Vec::new(),
            },
            sorts: is_by_sort.then(Models::default),
            order: Order::AtLeast,
            amount: Operand {
                number: 1,
                ..Operand::fresh()
            },
            quantifier: Quantifier::All,
        }
    }

    /// All furniture it goes by.
    pub(super) fn picks(&self) -> impl Iterator<Item = &Picks> {
        let sorts = self.sorts.iter().map(|sorts| &sorts.picks);
        [&self.chests, &self.amount.what.furni]
            .into_iter()
            .chain(sorts)
    }

    pub(super) fn picks_mut(&mut self) -> impl Iterator<Item = &mut Picks> {
        let sorts = self.sorts.iter_mut().map(|sorts| &mut sorts.picks);
        [&mut self.chests, &mut self.amount.what.furni]
            .into_iter()
            .chain(sorts)
    }
}

/// An extra that counts how much of some sorts of furniture there is in chests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stocktaking {
    /// The furniture that stands for whatever is like it.
    pub sorts: Picks,
    /// The chests.
    pub chests: Picks,
    /// Whether only that counts which the chests show.
    pub is_shown_only: bool,
    /// The variable that is so much then.
    pub variable: Option<ItemId>,
}

impl Default for Stocktaking {
    fn default() -> Self {
        let from = |source| Picks {
            source,
            items: Vec::new(),
        };
        Self {
            sorts: from(FurniSource::Picked),
            chests: from(FurniSource::SecondPicks),
            is_shown_only: false,
            variable: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Payout;

    #[test]
    fn people_are_told_three_lines_and_no_more() {
        assert_eq!(Payout::text("a\r\nb\n\nc"), "a\nb\n");
        assert_eq!(Payout::text(&"x".repeat(300)).len(), 200);
        assert_eq!(Payout::text(""), "");
    }
}
