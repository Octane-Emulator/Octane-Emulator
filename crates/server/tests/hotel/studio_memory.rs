//! The shop as those who change it see it, as it is kept without a database.

use std::collections::BTreeMap;

use polaris_server::shop::StoredOffer;
use polaris_server::store::StoreError;
use polaris_server::studio::records::StudioRecords;
use polaris_server::studio::{
    Actor, Books, Change, Done, Edition, Group, Job, OfferRecord, PageRecord, Past, Problem, Reach,
    References, Side, Sort, State, carry_out,
};

use crate::memory::Memory;

/// Everything there is in the shop, and what was changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Catalogue {
    pub(crate) revision: i64,
    pub(crate) pages: BTreeMap<(Side, i32), PageRecord>,
    pub(crate) offers: BTreeMap<(Side, i32), OfferRecord>,
    pub(crate) groups: Vec<Group>,
    pub(crate) named: Vec<(String, i32, Past)>,
    pub(crate) references: References,
    /// Whether somebody asked for something.
    pub(crate) asked: usize,
}

fn next<T>(all: &BTreeMap<(Side, i32), T>, side: Side) -> i32 {
    let of_it = all.keys().filter(|key| key.0 == side);
    of_it.map(|key| key.1).max().unwrap_or(0) + 1
}

impl Books for Catalogue {
    fn state(&mut self, _: bool) -> Result<State, StoreError> {
        Ok(State {
            revision: self.revision,
            at: 0,
        })
    }

    fn pages(&mut self, _: bool) -> Result<Vec<PageRecord>, StoreError> {
        Ok(self.pages.values().cloned().collect())
    }

    fn offers(&mut self, _: Option<&Reach>, _: bool) -> Result<Vec<OfferRecord>, StoreError> {
        Ok(self.offers.values().cloned().collect())
    }

    fn sold(&mut self, offer: i32) -> Result<i32, StoreError> {
        Ok(self.references.sold.get(&offer).copied().unwrap_or(0))
    }

    fn next_number(&mut self, sort: Sort, side: Side) -> Result<i32, StoreError> {
        Ok(match sort {
            Sort::Page => next(&self.pages, side),
            Sort::Offer => next(&self.offers, side),
        })
    }

    fn keep_page(&mut self, page: &PageRecord) -> Result<(), StoreError> {
        self.pages.insert((page.side, page.id), page.clone());
        Ok(())
    }

    fn keep_offer(&mut self, offer: &OfferRecord) -> Result<(), StoreError> {
        self.offers.insert((offer.side, offer.id), offer.clone());
        Ok(())
    }

    fn drop_one(&mut self, sort: Sort, side: Side, number: i32) -> Result<(), StoreError> {
        match sort {
            Sort::Page => drop(self.pages.remove(&(side, number))),
            Sort::Offer => drop(self.offers.remove(&(side, number))),
        }
        Ok(())
    }

    fn count_on(&mut self, from: i64) -> Result<(), Problem> {
        assert_eq!(self.revision, from);
        self.revision += 1;
        Ok(())
    }

    fn append(&mut self, mut group: Group) -> Result<Group, StoreError> {
        group.id = i64::try_from(self.groups.len()).unwrap() + 1;
        self.groups.push(group.clone());
        Ok(group)
    }

    fn name_group(&mut self, group: &Group, name: &str, mark: &str) -> Result<(), StoreError> {
        let past = Past {
            group: group.id,
            revision: group.revision,
            fingerprint: mark.to_owned(),
        };
        self.named.push((name.to_owned(), group.actor, past));
        Ok(())
    }

    fn past(&mut self, operation: &str, actor: i32) -> Result<Option<Past>, StoreError> {
        let mut named = self.named.iter();
        let found = named.find(|(name, by, _)| name == operation && *by == actor);
        Ok(found.map(|(_, _, past)| past.clone()))
    }

    fn group(&mut self, id: i64) -> Result<Option<Group>, StoreError> {
        Ok(self.groups.iter().find(|group| group.id == id).cloned())
    }

    fn changed_since(&mut self, revision: i64) -> Result<Vec<Change>, StoreError> {
        let later = self.groups.iter().filter(|group| group.revision > revision);
        Ok(later.flat_map(|group| group.changes.clone()).collect())
    }

    fn history(&mut self, from: i64, most: i64) -> Result<(i32, Vec<Group>), StoreError> {
        let (from, most) = (
            usize::try_from(from).unwrap(),
            usize::try_from(most).unwrap(),
        );
        let some = self.groups.iter().rev().skip(from).take(most);
        let total = i32::try_from(self.groups.len()).unwrap();
        Ok((total, some.cloned().collect()))
    }

    fn shelved(
        &mut self,
        side: Side,
        id: i32,
    ) -> Result<Option<(StoredOffer, Edition)>, StoreError> {
        let Some(offer) = self.offers.get(&(side, id)) else {
            return Ok(None);
        };
        let draft = offer.draft.clone();
        let edition = Edition {
            total: draft.edition,
            left: Vec::new(),
            new: (1..=draft.edition).collect(),
        };
        let record = StoredOffer {
            id,
            contents: draft.contents.unwrap_or_default(),
            page: draft.page,
            name: draft.name.unwrap_or_default(),
            credits: draft.credits,
            points: draft.points,
            currency: draft.currency,
            amount: draft.amount,
            edition: draft.edition,
            details: draft.details.unwrap_or_default(),
            is_for_the_club: draft.is_for_the_club,
            is_cheaper_by_the_dozen: draft.is_cheaper_by_the_dozen,
            finds: draft.finds,
            position: draft.position,
            ..StoredOffer::default()
        };
        Ok(Some((record, edition)))
    }

    fn references(&mut self) -> Result<References, StoreError> {
        Ok(self.references.clone())
    }
}

impl StudioRecords for Memory {
    fn see_to_shop(&self, actor: &Actor, job: &Job) -> Result<Done, StoreError> {
        let mut tables = self.tables()?;
        tables.studio.asked += 1;
        // Nothing of what does not come off is kept.
        let mut books = tables.studio.clone();
        Ok(match carry_out(&mut books, actor, job) {
            Ok(done) => {
                tables.studio = books;
                done
            }
            Err(answer) => Done {
                answer,
                restock: Vec::new(),
            },
        })
    }
}
