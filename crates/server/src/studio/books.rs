//! What the studio asks of whatever keeps the shop, one step at a time. All steps of a job are taken
//! together, or none of them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::{Change, Edition, Group, OfferRecord, PageRecord, Problem, Side, Sort, Source};
use crate::shop::StoredOffer;
use crate::store::StoreError;

/// How often the shop was changed, and when it last was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    /// How many times.
    pub revision: i64,
    /// When, in milliseconds since 1970.
    pub at: i64,
}

/// What is known of something that was done before under the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    /// The changes that were made.
    pub group: i64,
    /// How many times the shop was changed after it.
    pub revision: i64,
    /// The mark of what was asked.
    pub fingerprint: String,
}

/// What offers are held against.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct References {
    /// The furniture there is.
    pub articles: HashSet<i32>,
    /// What can be paid with beside credits.
    pub currencies: HashSet<i32>,
    /// How many were sold of what there is an end to.
    pub sold: HashMap<i32, i32>,
}

/// Which offers are to be looked up: some by their number, and all on some pages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// Offers, by the shop they are in.
    pub offers: BTreeMap<Side, BTreeSet<i32>>,
    /// Pages, by the shop they are in.
    pub pages: BTreeMap<Side, BTreeSet<i32>>,
}

/// Whatever keeps the shop.
pub trait Books {
    /// How often the shop was changed. With `holds` nobody else can change it until this is over.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn state(&mut self, holds: bool) -> Result<State, StoreError>;

    /// All pages.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn pages(&mut self, holds: bool) -> Result<Vec<PageRecord>, StoreError>;

    /// All offers, or those within reach.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn offers(
        &mut self,
        reach: Option<&Reach>,
        holds: bool,
    ) -> Result<Vec<OfferRecord>, StoreError>;

    /// How many were sold of an offer in the shop everybody buys in.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn sold(&mut self, offer: i32) -> Result<i32, StoreError>;

    /// A number for something new.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not give one.
    fn next_number(&mut self, sort: Sort, side: Side) -> Result<i32, StoreError>;

    /// Writes down what a page is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_page(&mut self, page: &PageRecord) -> Result<(), StoreError>;

    /// Writes down what an offer is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_offer(&mut self, offer: &OfferRecord) -> Result<(), StoreError>;

    /// Has a page or an offer be no more, which it has to have been.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not there.
    fn drop_one(&mut self, sort: Sort, side: Side, number: i32) -> Result<(), StoreError>;

    /// Counts one more change, unless there were others.
    ///
    /// # Errors
    ///
    /// [`Problem::Conflict`] when there were.
    fn count_on(&mut self, from: i64) -> Result<(), Problem>;

    /// Writes down changes that were made, and gives them their number and time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn append(&mut self, group: Group) -> Result<Group, StoreError>;

    /// Writes down what somebody called something they did, and the mark of what they asked.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn name_group(
        &mut self,
        group: &Group,
        operation: &str,
        fingerprint: &str,
    ) -> Result<(), StoreError>;

    /// What somebody did before under a name.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn past(&mut self, operation: &str, actor: i32) -> Result<Option<Past>, StoreError>;

    /// Changes that were made together.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn group(&mut self, id: i64) -> Result<Option<Group>, StoreError>;

    /// Everything that was changed after some time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn changed_since(&mut self, revision: i64) -> Result<Vec<Change>, StoreError>;

    /// How many times there were changes, and some of them, the last first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn history(&mut self, from: i64, most: i64) -> Result<(i32, Vec<Group>), StoreError>;

    /// What an offer is to the shop in the hotel, unless it is gone. What is numbered of it is made as far as it
    /// is not there.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn shelved(
        &mut self,
        side: Side,
        offer: i32,
    ) -> Result<Option<(StoredOffer, Edition)>, StoreError>;

    /// What offers are held against.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn references(&mut self) -> Result<References, StoreError>;
}

impl Group {
    /// Changes that are still to be written down.
    pub(super) const fn new(
        revision: i64,
        actor: i32,
        summary: String,
        source: Source,
        changes: Vec<Change>,
    ) -> Self {
        Self {
            id: 0,
            revision,
            actor,
            name: String::new(),
            summary,
            source,
            at: 0,
            changes,
        }
    }
}
