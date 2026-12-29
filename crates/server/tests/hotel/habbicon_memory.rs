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
    /// How people stand with them, whether that is news to them, and when they last used them.
    pub(crate) kept: BTreeMap<(i32, i32), (Standing, bool, i64)>,
}

impl Tables {
    pub(crate) fn album_of(&self, user: i32) -> Album {
        let kept = &self.habbicons.kept;
        let icons = self.habbicons.icons.iter().map(|found| {
            let kept = kept.get(&(user, found.icon.id));
            Found {
                kept: kept.map(|kept| kept.0),
                is_unseen: kept.is_some_and(|kept| kept.1),
                ..found.clone()
            }
        });
        let held = kept
            .iter()
            .filter(|((who, _), kept)| *who == user && kept.2 > 0);
        let mut held: Vec<_> = held.map(|((_, icon), kept)| (kept.2, *icon)).collect();
        held.sort_unstable();
        let recent = held.into_iter().rev().map(|(_, icon)| icon).collect();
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
        let nothing = (standing, false, 0);
        let kept = self.habbicons.kept.entry((user, icon)).or_insert(nothing);
        (kept.0, kept.1) = (standing, kept.1 || is_new);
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
        let bookings = plan.price.bookings(user);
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

    fn use_icon(&self, user: i32, id: i32, millis: i64) -> Result<Option<Album>, StoreError> {
        let mut tables = self.tables()?;
        let before = tables.album_of(user);
        let standing = before.icon(id).map(|icon| icon.standing);
        let Some(standing) = standing.filter(|standing| standing.is_owned()) else {
            return Ok(None);
        };
        tables.keep(user, id, standing, false);
        let last = tables.habbicons.kept.values().map(|kept| kept.2).max();
        if let Some(kept) = tables.habbicons.kept.get_mut(&(user, id)) {
            kept.2 = millis.max(last.unwrap_or_default() + 1);
        }
        Ok(Some(tables.album_of(user)))
    }

    fn have_seen_icons(&self, user: i32, ids: &[i32]) -> Result<(), StoreError> {
        for ((who, icon), kept) in &mut self.tables()?.habbicons.kept {
            if *who == user && (ids.is_empty() || ids.contains(icon)) {
                kept.1 = false;
            }
        }
        Ok(())
    }
}
