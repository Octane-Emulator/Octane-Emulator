//! Treasure hunts, kept without a database.

use std::collections::BTreeSet;

use polaris_server::pet::Fauna;
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::shop::Receipt;
use polaris_server::store::StoreError;
use polaris_server::treasure::records::{Find, TreasureRecords};
use polaris_server::treasure::{Hunts, Trail};

use crate::memory::Memory;

/// What there is of them.
#[derive(Debug, Default)]
pub(crate) struct Chest {
    pub(crate) hunts: Hunts,
    /// Who has found what of which hunt.
    pub(crate) found: BTreeSet<(i32, i32, i32)>,
}

impl TreasureRecords for Memory {
    fn hunts(&self) -> Result<Hunts, StoreError> {
        Ok(self.tables()?.treasure.hunts.clone())
    }

    fn find_treasure(
        &self,
        find: &Find,
        fauna: &Fauna,
        now: i64,
    ) -> Result<(Trail, Option<Receipt>), StoreError> {
        let user = find.present.user;
        let mut tables = self.tables()?;
        let found = &mut tables.treasure.found;
        let is_new = found.insert((find.hunt, user, find.item));
        let of_theirs = |&&(hunt, whose, _): &&(i32, i32, i32)| (hunt, whose) == (find.hunt, user);
        let found = i32::try_from(found.iter().filter(of_theirs).count()).unwrap();
        drop(tables);
        let is_over = found >= find.pieces;
        let receipt = if is_new && is_over {
            self.hand_goods(user, &find.present.goods, fauna, now)?
        } else {
            None
        };
        Ok((Trail { found, is_over }, receipt))
    }
}
