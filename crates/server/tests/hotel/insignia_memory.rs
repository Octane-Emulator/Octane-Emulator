//! Badges as they are kept without a database.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use polaris_server::achievement::Worn;
use polaris_server::insignia::records::InsigniaRecords;
use polaris_server::insignia::{Insignia, Outcome, wear};
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};

fn of(tables: &Tables, user: i32) -> Vec<Insignia> {
    let badges = tables.badges.iter().zip(1..);
    let own = badges.filter(|((owner, _), _)| *owner == user);
    own.map(|((_, code), id)| Insignia {
        id,
        code: code.clone(),
        slot: tables.pinned.get(&id).copied().unwrap_or(0),
        owners: owners(tables, code),
    })
    .collect()
}

fn owners(tables: &Tables, code: &str) -> i32 {
    let badges = tables.badges.iter().filter(|(_, other)| other == code);
    badges.count().try_into().unwrap()
}

impl InsigniaRecords for Memory {
    fn insignia(&self, user: i32) -> Result<Vec<Insignia>, StoreError> {
        Ok(of(&*self.tables()?, user))
    }

    fn insignia_worn(&self, user: i32) -> Result<Vec<Worn>, StoreError> {
        let mut own = of(&*self.tables()?, user);
        own.retain(|badge| badge.slot > 0);
        own.sort_by_key(|badge| badge.slot);
        let worn = |badge: Insignia| Worn {
            slot: badge.slot,
            code: badge.code,
            owners: badge.owners,
        };
        Ok(own.into_iter().map(worn).collect())
    }

    fn wear_insignia(&self, user: i32, choice: &[(i32, String)]) -> Result<Outcome, StoreError> {
        let mut tables = self.tables()?;
        let mut own = of(&tables, user);
        let outcome = wear(&mut own, choice);
        for badge in own {
            tables.pinned.insert(badge.id, badge.slot);
        }
        Ok(outcome)
    }

    fn insignia_of(&self, user: i32, code: &str) -> Result<(i32, i32), StoreError> {
        let tables = self.tables()?;
        let own = of(&tables, user);
        let own = own.iter().find(|badge| badge.code == code);
        Ok((own.map_or(0, |badge| badge.id), owners(&tables, code)))
    }

    fn most_decorated(&self) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        let mut people: Vec<(usize, i32)> = Vec::new();
        for user in tables.ranks_of.keys() {
            let codes: BTreeSet<_> = of(&tables, *user)
                .into_iter()
                .map(|badge| badge.code)
                .collect();
            people.push((codes.len(), *user));
        }
        people.retain(|(count, _)| *count > 0);
        people.sort_by_key(|(count, user)| (Reverse(*count), *user));
        Ok(people.into_iter().map(|(_, user)| user).collect())
    }

    fn strip_insignia(&self, user: i32, codes: &[String]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables
            .badges
            .retain(|(owner, code)| *owner != user || !codes.contains(code));
        Ok(())
    }
}
