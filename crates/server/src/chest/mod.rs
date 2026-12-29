//! Chests: what is in them is in tables of its own, and what becomes of it is written down.
//!
//! What a [`Chest`](polaris_game::furniture::chest::Chest) is like is for `polaris-game` to know. Here is how one is
//! [kept](settings), what somebody [puts before it](counter) to have it put in, what [changes hands](exchange) when they deal by a
//! contract, and what there is to read of [all that went in and came out](ledger).

pub mod counter;
pub mod exchange;
pub mod ledger;
pub mod packet;
pub mod records;
pub mod settings;
pub(crate) mod table;

use polaris_game::ItemId;
use polaris_game::furniture::Limited;
use polaris_game::furniture::chest::{Keeps, Size};

use crate::earnings::{Category, EarningsCare};
use crate::furniture::StoredItem;
use crate::purse::{Booked, Booking, Currency};

/// What the hotel's settings say about chests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestCare {
    /// Whether only its owner may take something out of a chest that wired has no use for.
    pub is_for_its_owner: bool,
    /// Whether nobody can deal with chests by contracts whose owner may not trade.
    pub needs_trading_owner: bool,
    /// What it costs to make one larger by a step: credits, and diamonds.
    pub price: (i32, i32),
}

impl Default for ChestCare {
    fn default() -> Self {
        Self {
            is_for_its_owner: true,
            needs_trading_owner: false,
            price: (10, 10),
        }
    }
}

/// A chest as it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredChest {
    /// How often it has been made larger.
    pub level: i32,
    /// The coins in it.
    pub coins: i32,
    /// How it is set.
    pub settings: String,
    /// The furniture in it, the oldest first.
    pub furniture: Vec<StoredPiece>,
}

/// A piece of furniture in one, as it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPiece {
    /// Its number.
    pub id: i32,
    /// What it came in with.
    pub batch: i64,
    /// Which piece in the catalogue it is a copy of.
    pub article: i32,
    /// Its state.
    pub state: String,
    /// Which copy of a limited edition it is, if it is one.
    pub limited: Option<Limited>,
}

/// What never goes into a chest: what says what chests give, and what lets others in by the web.
const NEVER_KEPT: [&str; 5] = [
    "wf_contract_payment",
    "wf_contract_reward",
    "wf_contract_trade",
    "wf_xtra_custom_contract",
    "wf_xtra_var_web_api",
];

/// Whether something with this behaviour and this name may go into a chest.
#[must_use]
pub fn keeps(behaviour: &str, name: &str) -> bool {
    let is_barred = |is: &str| {
        NEVER_KEPT
            .iter()
            .any(|never| never.eq_ignore_ascii_case(is.trim()))
    };
    !is_barred(behaviour) && !is_barred(name)
}

/// How large a chest is, by the name of the piece of furniture that it is.
#[must_use]
pub fn size(keeps: Keeps, name: &str) -> Size {
    Size {
        keeps,
        is_starter: name.ends_with("_starter"),
    }
}

/// Something that is to be written down of a chest. If it has not been before, this is how it begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Which chest.
    pub chest: ItemId,
    /// What it is for.
    pub keeps: Keeps,
    /// How often it has been made larger.
    pub level: i32,
    /// How it is set.
    pub settings: String,
}

/// What somebody puts into a chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filling {
    /// The chest.
    pub page: Page,
    /// Who.
    pub user: i32,
    /// What, by its numbers. It is in no room, and theirs.
    pub items: Vec<i32>,
    /// How many coins go in, if it is a chest for coins. What they are the worth of is gone then.
    pub coins: i32,
    /// What it comes in with.
    pub batch: i64,
}

/// What somebody gets out of chests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emptying {
    /// Whose it is from now on.
    pub user: i32,
    /// What, and out of which chest.
    pub parts: Vec<Part>,
    /// How the coins among it become theirs.
    pub payment: Option<Payment>,
}

/// How coins out of a chest become somebody's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payment {
    /// They are booked, and in their purse at once.
    AtOnce(Booking),
    /// So many wait in this row of the window for what people have earned until they are collected.
    InWindow(Category, i32),
}

impl Payment {
    /// Coins that wired gives somebody. They wait in this row, if the hotel has it so.
    #[must_use]
    pub fn from_wired(user: i32, coins: i32, row: Category, care: &EarningsCare) -> Self {
        if care.waits(row) {
            Self::InWindow(row, coins)
        } else {
            let why = "economy.api.credits";
            Self::AtOnce(Booking::grant(user, Currency::CREDITS, coins, why))
        }
    }
}

/// What comes out of one chest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The chest.
    pub chest: ItemId,
    /// The furniture, by its numbers in there.
    pub items: Vec<i32>,
    /// The coins.
    pub coins: i32,
}

/// Everything that changes hands when somebody deals by a contract: all of it, or nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settlement {
    /// What goes into chests. All of it has to.
    pub fillings: Vec<Filling>,
    /// What comes out of them then, for whom.
    pub emptyings: Vec<Emptying>,
}

/// What has come of what somebody gets out of chests.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Emptied {
    /// The furniture that came out.
    pub items: Vec<StoredItem>,
    /// What the books say of the coins.
    pub line: Option<Booked>,
    /// The row they wait in instead, if they do.
    pub waits: Option<Category>,
}

/// A chest that somebody makes larger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enlarging {
    /// The chest, as it is from then on.
    pub page: Page,
    /// How often it had been made larger before.
    pub before: i32,
    /// What it costs.
    pub bookings: Vec<Booking>,
}

/// Something the owner of a chest is told once they are back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The chest.
    pub chest: ItemId,
    /// What happened, by the client's number for it.
    pub reason: i32,
    /// What it is called.
    pub name: String,
    /// Who did it.
    pub by: String,
    /// How much it was about.
    pub amount: i32,
    /// The room it was in, or 0 if there is no such room any more.
    pub room: i32,
}
