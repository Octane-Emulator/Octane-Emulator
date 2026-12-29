//! Habbicons, as they are kept without a database.

use std::collections::BTreeMap;

use polaris_server::habbicon::records::HabbiconRecords;
use polaris_server::habbicon::{Album, Change, Collection, Deed, Found, Plan, Refusal, Standing};
use polaris_server::purse::{Currency, Verdict};
use polaris_server::store::{Store as _, StoreError};

use crate::memory::{Memory, Tables};

/// What is kept of them.
#[derive(Debug, Default)]
pub(crate) struct Habbicons {
    /// Those there are.
    pub(crate) icons: Vec<Found>,
    /// The collections they are in.
    pub(crate) collections: Vec<Collection>,
    /// How people stand with them, and whether that is news to them, by their number and that of the habbicon.
    pub(crate) had: BTreeMap<(i32, i32), (Standing, bool)>,
    /// Which were used by whom, the first one first.
    pub(crate) used: Vec<(i32, i32)>,
}

impl Tables {
    pub(crate) fn album_of(&self, user: i32) -> Album {
        let icons = self.habbicons.icons.iter().map(|found| {
            let had = self.habbicons.had.get(&(user, found.icon.id));
            Found {
                kept: had.map(|had| had.0),
                is_unseen: had.is_some_and(|had| had.1),
                ..found.clone()
            }
        });
        let mut recent = Vec::new();
        for &(who, icon) in self.habbicons.used.iter().rev() {
            if who == user && !recent.contains(&icon) && recent.len() < 10 {
                recent.push(icon);
            }
        }
        Album::assemble(icons.collect(), self.habbicons.collections.clone(), recent)
    }

    fn carry_out(&mut self, user: i32, before: &Album, plan: &Plan) -> Change {
        for &icon in &plan.icons {
            self.keep(user, icon, plan.standing, plan.are_new);
        }
        let after = self.album_of(user);
        for icon in after.newly_earned(before) {
            self.keep(user, icon, Standing::Claimable, true);
        }
        Change {
            changed: after.since(before),
            album: self.album_of(user),
            paid: Vec::new(),
        }
    }

    fn keep(&mut self, user: i32, icon: i32, standing: Standing, is_new: bool) {
        let had = self.habbicons.had.entry((user, icon));
        let had = had.or_insert((standing, false));
        *had = (standing, had.1 || is_new);
    }

    pub(crate) fn use_habbicon(&mut self, user: i32, icon: i32) -> Option<Album> {
        let standing = self.album_of(user).icon(icon)?.standing;
        if !standing.is_owned() {
            return None;
        }
        self.keep(user, icon, standing, false);
        self.habbicons.used.push((user, icon));
        Some(self.album_of(user))
    }

    pub(crate) fn give_habbicon(
        &mut self,
        user: i32,
        icon: i32,
        is_sold: bool,
    ) -> Result<Change, Refusal> {
        let before = self.album_of(user);
        let plan = before.gift(icon, is_sold)?;
        Ok(self.carry_out(user, &before, &plan))
    }
}

impl HabbiconRecords for Memory {
    fn album(&self, user: i32) -> Result<Album, StoreError> {
        Ok(self.tables()?.album_of(user))
    }

    fn collect_icon(
        &self,
        user: i32,
        deed: Deed,
        id: i32,
    ) -> Result<Result<Change, Refusal>, StoreError> {
        let before = self.album(user)?;
        let plan = match before.plan(deed, id) {
            Ok(plan) => plan,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let bookings = plan.price.bookings(user, "habbicon");
        let lines = match self.book(&bookings)? {
            Verdict::Done(lines) => lines,
            Verdict::Refused(at) if bookings[at].currency == Currency::CREDITS => {
                return Ok(Err(Refusal::TooFewCredits));
            }
            Verdict::Refused(_) => return Ok(Err(Refusal::TooFewPoints)),
        };
        let paid = bookings.iter().zip(lines);
        let paid = paid.map(|(booking, line)| (booking.currency, booking.amount, line));
        let change = self.tables()?.carry_out(user, &before, &plan);
        Ok(Ok(Change {
            paid: paid.collect(),
            ..change
        }))
    }

    fn give_icon(&self, user: i32, id: i32) -> Result<Result<Change, Refusal>, StoreError> {
        Ok(self.tables()?.give_habbicon(user, id, false))
    }

    fn use_icon(&self, user: i32, id: i32, _: i64) -> Result<Option<Album>, StoreError> {
        Ok(self.tables()?.use_habbicon(user, id))
    }

    fn have_seen_icons(&self, user: i32, ids: &[i32]) -> Result<(), StoreError> {
        for ((who, icon), had) in &mut self.tables()?.habbicons.had {
            if *who == user && (ids.is_empty() || ids.contains(icon)) {
                had.1 = false;
            }
        }
        Ok(())
    }
}
