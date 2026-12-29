//! What people have on loan, as it is kept without a database.

use std::collections::BTreeMap;

use polaris_server::club::Membership;
use polaris_server::furniture::StoredItem;
use polaris_server::lending::records::LoanRecords;
use polaris_server::lending::{Allotment, Builder, Front, Loan, Looked};
use polaris_server::room::Access;
use polaris_server::sample;
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};

/// Which piece is for whom and in which room, and how open rooms were.
#[derive(Debug, Default)]
pub(crate) struct Loans {
    pub(crate) items: BTreeMap<i32, (i32, i32)>,
    pub(crate) before: BTreeMap<i32, Access>,
    pub(crate) left: Vec<i32>,
    /// How people stand with the club.
    pub(crate) builders: BTreeMap<i32, (Membership, Allotment)>,
}

fn standing(tables: &Tables, user: i32) -> (Membership, Allotment) {
    let kept = tables.loans.builders.get(&user).copied();
    kept.unwrap_or_default()
}

fn look_over(tables: &mut Tables, room: i32, now: i64) -> Option<Looked> {
    let has_loans = tables.loans.items.values().any(|&(_, of)| of == room);
    let owner = tables.rooms.get(&room)?.owner_id;
    let is_member = standing(tables, owner).0.runs(now);
    let before = tables.loans.before.get(&room).copied();
    let record = tables.rooms.get_mut(&room)?;
    let front = Front {
        access: record.access,
        before: before.unwrap_or(Access::Open),
        is_hidden: record.is_locked_for_loans,
    };
    let (front, turn) = front.turned(has_loans, is_member);
    (record.access, record.is_locked_for_loans) = (front.access, front.is_hidden);
    tables.loans.before.insert(room, front.before);
    Some(Looked {
        room,
        owner,
        front,
        turn,
    })
}

impl LoanRecords for Memory {
    fn builder(&self, user: i32, now: i64) -> Result<Builder, StoreError> {
        let tables = self.tables()?;
        let placed = tables.loans.items.values().filter(|&&(of, _)| of == user);
        let (membership, allotment) = standing(&tables, user);
        Ok(Builder {
            placed: i32::try_from(placed.count()).unwrap(),
            is_member: membership.runs(now),
            allotment,
        })
    }

    fn head_of_guild(&self, guild: i32) -> Result<Option<i32>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.guilds.get(&guild).map(|guild| guild.owner))
    }

    fn lend(&self, loan: &Loan) -> Result<Option<StoredItem>, StoreError> {
        let mut tables = self.tables()?;
        let id = tables.furniture.keys().last().map_or(1, |last| last + 1);
        let item = StoredItem {
            article: loan.article,
            state: loan.state.clone(),
            borrower: Some(loan.borrower),
            ..sample::stored(id, loan.borrower)
        };
        tables.furniture.insert(id, item.clone());
        tables.loans.items.insert(id, (loan.borrower, loan.room));
        Ok(Some(item))
    }

    fn end_loan(&self, item: i32) -> Result<Option<i32>, StoreError> {
        let mut tables = self.tables()?;
        let ended = tables.loans.items.remove(&item);
        if ended.is_some() {
            tables.furniture.remove(&item);
        }
        Ok(ended.map(|(borrower, _)| borrower))
    }

    fn end_loose_loans(&self, _: i32) -> Result<(), StoreError> {
        Ok(())
    }

    fn look_over(&self, room: i32, now: i64) -> Result<Option<Looked>, StoreError> {
        Ok(look_over(&mut *self.tables()?, room, now))
    }

    fn look_over_rooms_of(&self, owner: i32, now: i64) -> Result<Vec<Looked>, StoreError> {
        let mut tables = self.tables()?;
        let rooms = tables.rooms.values().filter(|room| room.owner_id == owner);
        let rooms: Vec<i32> = rooms.map(|room| room.id).collect();
        Ok(rooms
            .into_iter()
            .filter_map(|room| look_over(&mut tables, room, now))
            .collect())
    }

    fn has_loans_in_rooms_of(&self, owner: i32) -> Result<bool, StoreError> {
        let tables = self.tables()?;
        let mut rooms = tables.loans.items.values().map(|&(_, room)| room);
        Ok(rooms.any(|room| {
            tables
                .rooms
                .get(&room)
                .is_some_and(|room| room.owner_id == owner)
        }))
    }

    fn leave_builders(&self, user: i32, _: i64) -> Result<(), StoreError> {
        self.tables()?.loans.left.push(user);
        Ok(())
    }
}
