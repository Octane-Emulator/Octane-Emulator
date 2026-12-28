//! Contracts: extras that say what people give for something, and what they get for it.
//!
//! A contract does nothing by itself. An effect has people [deal](Dealing) by it: they are shown what it asks for, lay that on a
//! counter, and once they have agreed to it, it goes into chests, and what they get comes out of chests. One that asks for
//! nothing gives people something at once. There is a sort of its own for each of those, and a bespoke one that can be either
//! and goes by variables.

mod bargain;
mod dealing;
mod draft;
mod wares;

pub use self::bargain::{Bargain, Offered, Repeats, Tally, Times};
pub use self::dealing::{Dealing, Outcome, Proposal, Rescission, Totals, Withdrawal};
pub use self::draft::{Draft, contents, drafted, edit};
pub use self::wares::{Ware, Wares};
use super::chest::Earnings;
use super::letters::cut;
use super::source::{FurniSource, Picks, UserSource};
use super::variable::{Holder, Operand, Subject};
use crate::furniture::ItemId;

/// How many ways to pay a contract can say, and how many things each of them and what is given for it.
pub(super) const MOST_PRICES: usize = 8;
pub(super) const MOST_CLAUSES: usize = 8;

/// How much somebody can be asked for of one thing.
const MOST_COINS: i32 = 100_000;
const MOST_PIECES: i32 = 500;

/// How long what people read can be, in the client's units.
const LONGEST_REQUEST: usize = 60;
const LONGEST_PRAISE: usize = 200;

/// The number of credits among the currencies.
pub(super) const CREDITS: i32 = -1;

/// What a contract is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContractKind {
    /// People give something.
    Payment,
    /// They get something.
    Reward,
    /// They do both.
    Trade,
    /// Any of that, by variables and by furniture beside it.
    Bespoke,
}

/// What a contract says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// What it is for.
    pub kind: ContractKind,
    /// What people give: any of these will do.
    pub prices: Vec<Vec<Clause>>,
    /// What they get.
    pub returns: Vec<Clause>,
    /// The chests that were picked for the contract itself, as they were in older rooms.
    pub chests: Vec<ItemId>,
    /// Whether people give whatever they like. Only a payment is ever so.
    pub is_donation: bool,
    /// What people read who are asked for something.
    pub request: String,
    /// How that is laid out.
    pub layout: Layout,
    /// What people earn by it.
    pub earnings: Earnings,
    /// Whether people are shown at once what they get.
    pub is_shown: bool,
    /// What they read with it.
    pub praise: String,
    /// What a bespoke one says if it was set on the form it has now: what people give, and what they get.
    pub bespoke: Option<Box<[Element; 2]>>,
}

/// So much of something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    /// What.
    pub what: Good,
    /// How much of it.
    pub amount: i32,
}

/// Something that people give or get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Good {
    /// Money of this currency. Whichever it is, it is paid in coins.
    Money(i32),
    /// Furniture like this.
    Furniture {
        /// Whether it hangs on walls.
        is_wall: bool,
        /// The number of the article.
        article: i32,
        /// Which poster it is, or nothing if any will do.
        poster: String,
    },
}

/// How what people are asked for is laid out for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// As it usually is.
    #[default]
    Generic,
    /// As for a game.
    Games,
}

/// One side of a bespoke contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// Whether there is anything on it.
    pub is_on: bool,
    /// Whether that is furniture, and not coins.
    pub is_furniture: bool,
    /// How much of it. The furniture whose variable it goes by is what was picked for either side.
    pub amount: Operand,
    /// The furniture that stands for whatever is like it.
    pub models: Picks,
}

impl ContractKind {
    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> i16 {
        match self {
            Self::Payment | Self::Bespoke => 0,
            Self::Trade => 1,
            Self::Reward => 2,
        }
    }
}

impl Layout {
    /// The one with this name.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "generic" => Some(Self::Generic),
            "games" => Some(Self::Games),
            _ => None,
        }
    }

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Games => "games",
        }
    }
}

impl Element {
    /// One side of a new contract, of which there are two.
    #[must_use]
    pub fn fresh(is_reward: bool) -> Self {
        Self {
            is_on: false,
            is_furniture: false,
            amount: Operand {
                number: 1,
                what: Subject {
                    holder: Holder::Room,
                    furni: Picks {
                        source: FurniSource::Selector,
                        items: Vec::new(),
                    },
                    users: UserSource::Selector,
                    ..Subject::default()
                },
                ..Operand::default()
            },
            models: Picks {
                source: if is_reward {
                    FurniSource::SecondPicks
                } else {
                    FurniSource::Picked
                },
                items: Vec::new(),
            },
        }
    }

    /// The nearest number of anything there can be on one side.
    #[must_use]
    pub fn number(number: i32) -> i32 {
        number.clamp(1, MOST_COINS)
    }
}

impl Contract {
    /// One that nobody has set yet.
    #[must_use]
    pub fn fresh(kind: ContractKind) -> Self {
        Self {
            kind,
            prices: Vec::new(),
            returns: Vec::new(),
            chests: Vec::new(),
            is_donation: false,
            request: String::new(),
            layout: Layout::Generic,
            earnings: Earnings::Games,
            is_shown: false,
            praise: String::new(),
            bespoke: None,
        }
    }

    /// As much of what people read as there is room for.
    #[must_use]
    pub fn request(text: &str) -> String {
        cut(text, LONGEST_REQUEST)
    }

    /// The same for what they read with what they get.
    #[must_use]
    pub fn praise(text: &str) -> String {
        cut(text, LONGEST_PRAISE)
    }

    /// Whether whoever deals by it gives whatever they like.
    #[must_use]
    pub fn takes_anything(&self) -> bool {
        self.kind == ContractKind::Payment && self.is_donation
    }

    /// Everything it says, one after the other: every way to pay, and then what is given for it.
    pub(super) fn clauses(&self) -> impl Iterator<Item = &Clause> {
        self.prices.iter().flatten().chain(&self.returns)
    }

    pub(super) fn clauses_mut(&mut self) -> impl Iterator<Item = &mut Clause> {
        let prices = self.prices.iter_mut().flatten();
        prices.chain(&mut self.returns)
    }

    /// Both sides of a bespoke contract as its form shows them, if that can show what it says. One from an older room may say
    /// more than fits on it.
    pub(super) fn elements(&self) -> Option<[Element; 2]> {
        if let Some(bespoke) = &self.bespoke {
            return Some((**bespoke).clone());
        }
        if self.kind != ContractKind::Bespoke || !self.chests.is_empty() {
            return None;
        }
        self.plain_elements()
    }

    /// The same for one that was set on the older form, whatever was picked for it.
    pub(crate) fn plain_elements(&self) -> Option<[Element; 2]> {
        let mut prices = self.prices.iter().filter(|price| !price.is_empty());
        let price = prices.next().map(Vec::as_slice).unwrap_or_default();
        if prices.next().is_some() {
            return None;
        }
        let side = |clauses: &[Clause], is_reward| {
            let mut element = Element::fresh(is_reward);
            match merged(clauses).as_slice() {
                [] => Some(element),
                [
                    Clause {
                        what: Good::Money(CREDITS),
                        amount,
                    },
                ] if *amount <= MOST_COINS => {
                    element.is_on = true;
                    element.amount.number = *amount;
                    Some(element)
                }
                _ => None,
            }
        };
        Some([side(price, false)?, side(&self.returns, true)?])
    }

    /// Whether a piece is one that was picked for it.
    pub(super) fn is_about(&self, id: ItemId) -> bool {
        let sides = self.bespoke.iter().flat_map(|sides| sides.iter());
        let mut models = sides.flat_map(|side| &side.models.items);
        self.chests.contains(&id) || models.any(|&model| model == id)
    }

    /// Forgets that a piece was picked for it.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.chests.retain(|&chest| chest != id);
        for side in self.bespoke.iter_mut().flat_map(|sides| sides.iter_mut()) {
            side.models.items.retain(|&model| model != id);
        }
    }
}

/// The same, with everything of one sort said once, in the order it is first.
fn merged(clauses: &[Clause]) -> Vec<Clause> {
    let mut merged: Vec<Clause> = Vec::new();
    for clause in clauses.iter().filter(|clause| clause.amount > 0) {
        match merged.iter_mut().find(|known| known.what == clause.what) {
            Some(known) => known.amount = known.amount.saturating_add(clause.amount),
            None => merged.push(clause.clone()),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::{Clause, Contract, ContractKind, Good};
    use crate::furniture::ItemId;

    fn coins(amount: i32) -> Clause {
        Clause {
            what: Good::Money(-1),
            amount,
        }
    }

    fn free_form() -> Contract {
        Contract {
            bespoke: None,
            ..Contract::fresh(ContractKind::Bespoke)
        }
    }

    #[test]
    fn an_older_contract_is_shown_as_far_as_the_form_goes() {
        let mut contract = free_form();
        contract.prices = vec![Vec::new(), vec![coins(3), coins(4)]];
        let sides = contract.elements();
        let shown = sides.map(|sides| sides.map(|side| (side.is_on, side.amount.number)));
        assert_eq!(shown, Some([(true, 7), (false, 1)]));

        contract.chests = vec![ItemId::new(5)];
        assert_eq!(contract.elements(), None);
        contract.chests.clear();
        contract.prices.push(vec![coins(1)]);
        assert_eq!(contract.elements(), None, "it cannot show two ways to pay");
    }

    #[test]
    fn what_people_read_has_an_end() {
        assert_eq!(Contract::request(&"è".repeat(70)).chars().count(), 60);
        assert_eq!(Contract::praise(&"x".repeat(300)).len(), 200);
    }
}
