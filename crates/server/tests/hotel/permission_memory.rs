//! Who may do what, in memory.

use octane_server::permission::records::{OwnChange, PermissionRecords, RankChanges};
use octane_server::permission::{Deed, Loan, Own};
use octane_server::store::StoreError;

use crate::memory::Memory;

impl PermissionRecords for Memory {
    fn own_permissions(&self, users: &[i32], now: i64) -> Result<Vec<(i32, Own)>, StoreError> {
        let tables = self.tables()?;
        let own = tables.own_permissions.iter();
        let own = own.filter(|(user, own)| users.contains(user) && own.counts(now));
        Ok(own.cloned().collect())
    }

    fn change_own_permission(&self, change: &OwnChange) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let all = &mut tables.own_permissions;
        let was = all.len();
        all.retain(|(user, own)| (*user, &own.key) != (change.user, &change.key));
        let is_gone = all.len() < was;
        all.extend(change.own.iter().map(|own| (change.user, own.clone())));
        if !is_gone && change.own.is_none() {
            return Ok(false);
        }
        let after = change.own.as_ref().map(|own| own.value().to_string());
        tables.permission_deeds.push(Deed {
            at: 0,
            by: change.by.1.clone(),
            to_rank: false,
            target: change.user,
            subject: change.key.clone(),
            before: "-".to_owned(),
            after: after.unwrap_or_else(|| "-".to_owned()),
            via: change.via.clone(),
        });
        Ok(true)
    }

    fn note_rank_changes(&self, all: &RankChanges) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let deeds = all.changes.iter().map(|change| Deed {
            at: 0,
            by: all.by.1.clone(),
            to_rank: true,
            target: change.rank,
            subject: change.key.clone(),
            before: change.before.clone(),
            after: change.after.clone(),
            via: all.via.to_owned(),
        });
        tables.permission_deeds.extend(deeds);
        Ok(())
    }

    fn permission_deeds(&self, user: Option<i32>, most: i32) -> Result<Vec<Deed>, StoreError> {
        let tables = self.tables()?;
        let deeds = tables.permission_deeds.iter().rev();
        let deeds = deeds.filter(|deed| user.is_none_or(|user| deed.target == user));
        Ok(deeds.take(most.try_into().unwrap()).cloned().collect())
    }

    fn rank_on_loan(&self, user: i32) -> Result<Option<Loan>, StoreError> {
        let tables = self.tables()?;
        Ok(tables
            .temporary_ranks
            .get(&user)
            .map(|&(until, then)| Loan {
                rank: tables.ranks_of[&user],
                then,
                until,
                reason: String::new(),
            }))
    }
}
