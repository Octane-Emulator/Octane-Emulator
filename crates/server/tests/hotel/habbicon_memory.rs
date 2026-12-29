//! Habbicons, without a database.

use std::collections::BTreeMap;

use polaris_server::habbicon::records::HabbiconRecords;
use polaris_server::habbicon::{
    Album, Change, Deed, Plan, Refusal, State, StoredCollection, StoredHabbicon,
};
use polaris_server::purse::{Currency, Verdict};
use polaris_server::shop;
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};

/// The habbicons there are, and who has which.
#[derive(Debug, Default)]
pub(crate) struct Habbicons {
    pub(crate) all: Vec<StoredHabbicon>,
    pub(crate) collections: Vec<StoredCollection>,
    /// How people stand with which, and whether they have not looked at it since, by their number and that of the habbicon.
    pub(crate) had: BTreeMap<(i32, i32), (State, bool)>,
    /// Which were used by whom, the first one first.
    pub(crate) used: Vec<(i32, i32)>,
}

impl Habbicons {
    pub(crate) fn album(&self, user: i32) -> Album {
        let of_theirs = |one: &StoredHabbicon| StoredHabbicon {
            had: self.had.get(&(user, one.id)).copied(),
            ..one.clone()
        };
        let mut recent = Vec::new();
        for &(_, used) in self.used.iter().rev().filter(|(who, _)| *who == user) {
            if !recent.contains(&used) && recent.len() < 10 {
                recent.push(used);
            }
        }
        let all = self.all.iter().map(of_theirs).collect();
        Album::new(all, self.collections.clone(), recent)
    }

    pub(crate) fn use_one(&mut self, user: i32, habbicon: i32) -> Option<Album> {
        let state = self.album(user).get(habbicon)?.state;
        if !state.is_owned() {
            return None;
        }
        self.keep(user, (habbicon, state, false));
        self.used.push((user, habbicon));
        Some(self.album(user))
    }

    fn keep(&mut self, user: i32, (id, state, is_new): (i32, State, bool)) {
        let had = self.had.entry((user, id)).or_insert((state, false));
        *had = (state, had.1 || is_new);
    }
}

impl Tables {
    fn change_habbicons(
        &mut self,
        user: i32,
        plan: impl FnOnce(&Album) -> Result<Plan, Refusal>,
    ) -> Result<Change, Refusal> {
        let before = self.habbicons.album(user);
        let Plan { price, kept } = plan(&before)?;
        let bookings = price.bookings(user, "habbicon");
        let paid = match self.book_money(&bookings) {
            Verdict::Done(lines) => lines,
            Verdict::Refused(which) => {
                return Err(match bookings[which].currency {
                    Currency::CREDITS => Refusal::TooFewCredits,
                    _ => Refusal::TooFewPoints,
                });
            }
        };
        let paid = bookings.iter().zip(paid);
        for one in kept {
            self.habbicons.keep(user, one);
        }
        let changed = self.habbicons.album(user).changed_since(&before);
        for &(id, state) in &changed {
            if state == State::Claimable {
                self.habbicons.keep(user, (id, state, true));
            }
        }
        Ok(Change {
            album: self.habbicons.album(user),
            changed,
            paid: paid
                .map(|(part, line)| (part.currency, part.amount, line))
                .collect(),
        })
    }

    pub(crate) fn give_habbicon(&mut self, user: i32, habbicon: i32) -> Result<Change, Refusal> {
        self.change_habbicons(user, |album| match album.get(habbicon) {
            None => Err(Refusal::Impossible),
            Some(one) if one.state.is_collected() => Err(Refusal::Already),
            Some(_) => Ok(Plan {
                kept: vec![(habbicon, State::Owned, true)],
                ..Plan::default()
            }),
        })
    }

    pub(crate) fn unsaleable(&self, user: i32, habbicon: i32) -> Option<shop::Refusal> {
        let state = self
            .habbicons
            .album(user)
            .get(habbicon)
            .map(|one| one.state);
        match state {
            Some(State::NotOwned) => None,
            Some(state) if state.is_collected() => Some(shop::Refusal::HasHabbicon),
            _ => Some(shop::Refusal::Impossible),
        }
    }
}

impl HabbiconRecords for Memory {
    fn habbicons(&self, user: i32) -> Result<Album, StoreError> {
        Ok(self.tables()?.habbicons.album(user))
    }

    fn change_habbicons(
        &self,
        user: i32,
        deed: Deed,
    ) -> Result<Result<Change, Refusal>, StoreError> {
        let mut tables = self.tables()?;
        Ok(tables.change_habbicons(user, |album| album.plan(deed)))
    }

    fn give_habbicon(
        &self,
        user: i32,
        habbicon: i32,
    ) -> Result<Result<Change, Refusal>, StoreError> {
        Ok(self.tables()?.give_habbicon(user, habbicon))
    }

    fn use_habbicon(
        &self,
        user: i32,
        habbicon: i32,
        _now: i64,
    ) -> Result<Option<Album>, StoreError> {
        Ok(self.tables()?.habbicons.use_one(user, habbicon))
    }

    fn see_habbicons(&self, user: i32, which: Option<&[i32]>) -> Result<(), StoreError> {
        let habbicons = &mut self.tables()?.habbicons;
        for (&(who, id), had) in &mut habbicons.had {
            if who == user && which.is_none_or(|which| which.contains(&id)) {
                had.1 = false;
            }
        }
        Ok(())
    }
}
