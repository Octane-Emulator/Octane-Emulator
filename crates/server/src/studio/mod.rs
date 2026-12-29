//! Changing the shop from within the hotel.
//!
//! Whoever may do so changes pages and offers one at a time, or a whole lot of them as SQL. Every change is
//! written down with what was there before, so that it can be taken back, and a change that brings a fault
//! into the shop is not made.
//!
//! What the database has is changed at once. What people in the hotel see of it follows for offers; most of
//! a page only when the shop is read again.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::shop::{StoredOffer, Wing};
use crate::store::StoreError;

mod books;
pub mod html;
mod json;
mod judge;
mod overhaul;
pub mod packet;
mod record;
pub mod records;
mod sql;
pub(crate) mod table;
mod wire;
mod wish;
mod work;

pub use books::{Books, Past, Reach, References, State};
pub use judge::Fault;
pub use record::{OfferDraft, OfferRecord, PageDraft, PageRecord};
pub use wire::{MOST_PIECES, unpacked};
pub use wish::{Wish, WrittenOffer, WrittenPage, considered};
pub use work::{Answer, Document, Done, Saved, carry_out};

/// The most signs in what an operation is called.
pub const LONGEST_OPERATION: usize = 96;

/// Which of the two shops something is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Side {
    /// The one everybody buys in.
    #[serde(rename = "NORMAL")]
    Normal,
    /// The one builders have things on loan from.
    #[serde(rename = "BUILDER")]
    Builders,
}

impl Side {
    /// Both of them.
    pub const BOTH: [Self; 2] = [Self::Normal, Self::Builders];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Builders => "BUILDER",
        }
    }

    /// The same for the shop as people see it.
    #[must_use]
    pub const fn wing(self) -> Wing {
        match self {
            Self::Normal => Wing::Normal,
            Self::Builders => Wing::Builders,
        }
    }
}

/// What a change is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Sort {
    /// A page.
    Page,
    /// Something that is sold on one.
    Offer,
}

impl Sort {
    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Page => "PAGE",
            Self::Offer => "OFFER",
        }
    }
}

/// What is done to something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Deed {
    /// It is made.
    Create,
    /// It is changed.
    Update,
    /// It is no more.
    Delete,
    /// It has another place.
    Move,
}

impl Deed {
    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Create => "CREATE",
            Self::Update => "UPDATE",
            Self::Delete => "DELETE",
            Self::Move => "MOVE",
        }
    }
}

/// How a change came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Somebody made it by hand.
    Hand,
    /// It was in SQL.
    Sql,
    /// It takes another back.
    Undo,
    /// Something this server does not make, but an older version did.
    Other(&'static str),
}

impl Source {
    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hand => "UI",
            Self::Sql => "SQL",
            Self::Undo => "UNDO",
            Self::Other(name) => name,
        }
    }

    /// The one that is called this.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "UI" => Self::Hand,
            "SQL" => Self::Sql,
            "UNDO" => Self::Undo,
            "JSONC" => Self::Other("JSONC"),
            "RESTORE" => Self::Other("RESTORE"),
            _ => return None,
        })
    }
}

/// What one page or offer was and is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Always 0; the emulator writes it.
    #[serde(default)]
    pub id: i64,
    /// What it is of.
    #[serde(rename = "entityType")]
    pub sort: Sort,
    /// Which shop that is in.
    #[serde(rename = "catalogType")]
    pub side: Side,
    /// Its number.
    #[serde(rename = "entityId")]
    pub number: i32,
    /// What is done to it.
    #[serde(rename = "operation")]
    pub deed: Deed,
    /// What it was, if it was there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_json: Option<String>,
    /// What it is from now on, unless it is no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_json: Option<String>,
}

/// Changes that were made together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Its number.
    pub id: i64,
    /// The how many-eth it is.
    pub revision: i64,
    /// Who made them.
    pub actor: i32,
    /// What that person is called.
    pub name: String,
    /// What they said it was for.
    pub summary: String,
    /// How it came about.
    pub source: Source,
    /// When, in milliseconds since 1970.
    pub at: i64,
    /// What was changed.
    pub changes: Vec<Change>,
}

/// Why something is not done.
#[derive(Debug, thiserror::Error)]
pub enum Problem {
    /// It cannot be, for what it is.
    #[error("{0}")]
    Refused(Cow<'static, str>),
    /// Somebody else was first.
    #[error("{0}")]
    Conflict(String),
    /// The database does not go along.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Problem {
    fn refused(why: impl Into<Cow<'static, str>>) -> Self {
        Self::Refused(why.into())
    }

    fn outdated(revision: i64) -> Self {
        Self::Conflict(format!(
            "Catalog draft 1 is no longer at revision {revision}"
        ))
    }
}

/// What everything that changes the shop comes with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// The number of the shop they have before them, which is told back.
    pub draft: i32,
    /// How many changes there were when they last looked.
    pub revision: i32,
    /// What it is for.
    pub summary: String,
    /// What they call this, or nothing.
    pub operation: String,
}

/// Something about a page or an offer that is changed by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Patch {
    /// The picture in front of a page.
    Icon(i32),
    /// The two pictures on a page.
    Images(String, String),
    /// Whether a page can be opened.
    Enabled(bool),
    /// Whether a page is in the list.
    Visible(bool),
    /// The place of an offer on its page.
    Position(i32),
}

/// Something that somebody has done to the shop. A side that is `None` is both, which nothing can be in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// A new page.
    CreatePage(Option<Side>, Box<PageDraft>),
    /// Another content for a page.
    SavePage(Box<PageRecord>),
    /// A page is to go.
    DeletePage(Side, i32),
    /// A page goes under another, at a place among those there.
    MovePage {
        /// Which shop it is in.
        side: Side,
        /// The page.
        page: i32,
        /// Under which it comes.
        parent: i32,
        /// Before how many others.
        at: i32,
    },
    /// Something new on a page.
    CreateOffer(Option<Side>, Box<OfferDraft>),
    /// Another content for an offer. Last is of how many it is, as they typed it.
    SaveOffer(Option<Side>, i32, Box<OfferDraft>, i32),
    /// An offer is to go. It may not when numbered ones were sold, even in the other shop.
    DeleteOffer(Option<Side>, i32),
    /// One thing about a page or an offer.
    Patch(Side, i32, Patch),
    /// Other places for offers of one page.
    Reorder(Option<Side>, Vec<(i32, i32)>),
}

/// Something about the shop that somebody asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// What is on a page.
    Page(Side, i32),
    /// What is in an offer.
    Offer(Side, i32),
    /// All pages, to begin with.
    Session,
    /// What was changed: from which on, and how many.
    History(i64, i64),
    /// What is wrong with the shop.
    Judge {
        /// What they call the question.
        operation: String,
    },
    /// All of it, as SQL.
    Export {
        /// What they call the question.
        operation: String,
        /// How many changes there were when they last looked.
        revision: i32,
        /// What it is to be written as.
        format: String,
    },
    /// What a document would change.
    Try {
        /// What they call the question.
        operation: String,
        /// What it is written as.
        format: String,
        /// The document.
        document: String,
    },
}

/// Something that is done with all of the shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overhaul {
    /// Changes are taken back.
    Undo {
        /// What they call this.
        operation: String,
        /// How many changes there were when they last looked.
        revision: i32,
        /// Which changes.
        group: i32,
    },
    /// What a document says is done.
    Apply {
        /// What they call this.
        operation: String,
        /// What it is written as.
        format: String,
        /// The document.
        document: String,
        /// The mark of what it changes, which they were told when they tried it.
        fingerprint: String,
        /// What it is for.
        summary: String,
    },
}

/// Everything the database is asked for the studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// One of the changes, and what it comes with.
    Task(Task, Envelope),
    /// A question.
    Query(Query),
    /// Many changes at once.
    Overhaul(Overhaul),
}

/// Who does it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    /// Their number.
    pub id: i32,
    /// What they are called.
    pub name: String,
}

/// What the shop in the hotel is to know after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restock {
    /// Whether a page is in the list, and can be opened.
    Page {
        /// Which shop it is in.
        side: Side,
        /// The page.
        page: i32,
        /// Whether it is in the list.
        is_visible: bool,
        /// Whether it can be opened.
        is_enabled: bool,
    },
    /// What an offer is from now on.
    Offer {
        /// Which shop it is in.
        side: Side,
        /// The offer.
        offer: i32,
        /// What it is, unless it is gone.
        record: Option<Box<StoredOffer>>,
        /// The numbered ones of it that are there.
        edition: Edition,
    },
}

/// What there is of an offer that there is an end to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edition {
    /// How many were ever made.
    pub total: i32,
    /// Those nobody has.
    pub left: Vec<i32>,
    /// Those that were made just now.
    pub new: Vec<i32>,
}

/// The whole shop as the database has it, or as much of it as is needed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stock {
    /// How many times it was changed.
    pub revision: i64,
    /// Its pages.
    pub pages: BTreeMap<(Side, i32), PageRecord>,
    /// What it sells.
    pub offers: BTreeMap<(Side, i32), OfferRecord>,
}

impl Stock {
    /// Puts a change into it.
    fn apply(&mut self, change: &Change) -> Result<(), Problem> {
        let key = (change.side, change.number);
        let mismatch =
            || Problem::refused("Catalog change payload identity does not match its target");
        match (change.sort, change.after_json.as_deref()) {
            (Sort::Page, None) => {
                self.pages.remove(&key);
            }
            (Sort::Offer, None) => {
                self.offers.remove(&key);
            }
            (Sort::Page, Some(after)) => {
                let page: PageRecord = json::read(after)?;
                if (page.side, page.id) != key {
                    return Err(mismatch());
                }
                self.pages.insert(key, page);
            }
            (Sort::Offer, Some(after)) => {
                let offer: OfferRecord = json::read(after)?;
                if (offer.side, offer.id) != key {
                    return Err(mismatch());
                }
                self.offers.insert(key, offer);
            }
        }
        Ok(())
    }
}
