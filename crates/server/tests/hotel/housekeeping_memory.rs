//! The questions of the staff's own window, answered from memory.

use polaris_server::club::Membership;
use polaris_server::housekeeping::records::{
    HousekeepingRecords, Permission, Permissions, RankChange,
};
use polaris_server::housekeeping::{Citizen, LogLine, Sheet, Tallies};
use polaris_server::shop::NewBadge;
use polaris_server::store::StoreError;
use polaris_server::wired::api::Enough;

use crate::memory::{Memory, Tables};

impl Memory {
    fn jot(&self, what: String) -> Result<(), StoreError> {
        self.tables()?.watch_book.push(what);
        Ok(())
    }
}

impl Tables {
    /// Who holds this permission: everybody of these ranks.
    pub(crate) fn permit(&mut self, name: &str, ranks: &[i32]) {
        self.permissions.push(Permission {
            name: name.to_owned(),
            comment: String::new(),
            most: 2,
            ranks: ranks.iter().map(|&rank| (rank, 1)).collect(),
        });
    }
}

impl HousekeepingRecords for Memory {
    fn deeds(&self, most: i32) -> Result<Vec<LogLine>, StoreError> {
        self.jot(format!("reads {most} of the log"))?;
        Ok(vec![LogLine::default()])
    }

    fn citizen(&self, user: i32, _: i64) -> Result<Option<Citizen>, StoreError> {
        Ok(self.tables()?.ranks_of.get(&user).map(|&rank| Citizen {
            id: user,
            name: format!("user-{user}"),
            rank,
            mail: "somebody@example.com".to_owned(),
            address: "10.1.2.3".to_owned(),
            may_trade: true,
            ..Citizen::default()
        }))
    }

    fn tallies(&self, _: i64) -> Result<Tallies, StoreError> {
        drop(self.tables()?);
        Ok(Tallies {
            users: 40,
            rooms: 30,
            tickets: 2,
            bans: 1,
        })
    }

    fn sheet(
        &self,
        sheet: Sheet,
        target: i32,
        _: i64,
    ) -> Result<Option<Vec<Vec<String>>>, StoreError> {
        let tables = self.tables()?;
        let rank = tables.ranks_of.get(&target);
        if sheet == Sheet::Private {
            return Ok(rank.map(|rank| {
                let row = ["10.1.2.3", "10.1.2.4", "somebody@example.com"].map(str::to_owned);
                let mut row = row.to_vec();
                row.push(rank.to_string());
                vec![row]
            }));
        }
        let row = sheet.columns().iter().enumerate();
        let row = row.map(|(index, name)| match *name {
            "ip" => "10.1.2.3".to_owned(),
            _ => index.to_string(),
        });
        Ok(Some(vec![row.collect()]))
    }

    fn rooms_called(&self, name: &str, is_whole: bool, most: i32) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        let rooms = tables.rooms.values().filter(|room| {
            if is_whole {
                room.name == name
            } else {
                room.name.starts_with(name)
            }
        });
        let mut rooms: Vec<i32> = rooms.map(|room| room.id).collect();
        rooms.sort_unstable();
        rooms.truncate(most.try_into().unwrap());
        Ok(rooms)
    }

    fn room_made(&self, _: i32) -> Result<i64, StoreError> {
        Ok(500)
    }

    fn hand_over_room(&self, room: i32, user: i32, name: &str) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let Some(room) = tables.rooms.get_mut(&room) else {
            return Ok(false);
        };
        (room.owner_id, room.owner_name) = (user, name.to_owned());
        Ok(true)
    }

    fn give_items(
        &self,
        user: i32,
        article: i32,
        count: i32,
    ) -> Result<Result<(), Enough>, StoreError> {
        self.jot(format!("{user} gets {count} of {article}"))
            .map(Ok)
    }

    fn end_club(&self, user: i32, now: i64) -> Result<Membership, StoreError> {
        let mut tables = self.tables()?;
        let membership = tables.memberships.entry(user).or_default();
        membership.until = membership.until.min(now);
        Ok(*membership)
    }

    fn forbid_trading(&self, user: i32, reason: &str, until: i64) -> Result<bool, StoreError> {
        let is_there = self.tables()?.ranks_of.contains_key(&user);
        if is_there {
            let is_later = until > crate::people::now();
            self.jot(format!("{user} may not trade: {reason}, {is_later}"))?;
        }
        Ok(is_there)
    }

    fn set_password(&self, user: i32, hash: &str) -> Result<bool, StoreError> {
        let is_there = self.tables()?.ranks_of.contains_key(&user);
        self.jot(format!("{user} {hash}"))?;
        Ok(is_there)
    }

    fn rank_to_return_to(&self, user: i32) -> Result<Option<i32>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.temporary_ranks.get(&user).map(|&(_, then)| then))
    }

    fn set_rank(&self, change: &RankChange) -> Result<Option<NewBadge>, StoreError> {
        let mut tables = self.tables()?;
        tables.ranks_of.insert(change.user, change.rank);
        match &change.term {
            Some(term) => {
                let term = (term.until, term.then);
                tables.temporary_ranks.insert(change.user, term);
            }
            None => {
                tables.temporary_ranks.remove(&change.user);
            }
        }
        let badge = change.badges.as_ref().map(|(_, new)| new.clone());
        Ok(badge.filter(|new| !new.is_empty()).map(|code| NewBadge {
            id: 77,
            code,
            owners: 1,
        }))
    }

    fn ranks_over(&self, now: i64) -> Result<Vec<(i32, i32)>, StoreError> {
        let tables = self.tables()?;
        let terms = tables.temporary_ranks.iter();
        Ok(terms
            .filter(|&(_, &(until, _))| until <= now)
            .map(|(&user, &(_, then))| (user, then))
            .collect())
    }

    fn permissions(&self) -> Result<Permissions, StoreError> {
        let tables = self.tables()?;
        let ranks = tables.ranks.iter().map(|rank| (rank.id, rank.name.clone()));
        Ok((ranks.collect(), tables.permissions.clone()))
    }

    fn permission(&self, name: &str) -> Result<Option<Permission>, StoreError> {
        let tables = self.tables()?;
        let mut all = tables.permissions.iter();
        Ok(all.find(|permission| permission.name == name).cloned())
    }

    fn count_ranked(&self, ranks: &[i32], except: i32) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        let users = tables.ranks_of.iter();
        let count = users.filter(|&(&user, rank)| user != except && ranks.contains(rank));
        Ok(count.count().try_into().unwrap())
    }

    fn set_permission(&self, name: &str, rank: i32, value: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let mut all = tables.permissions.iter_mut();
        let permission = all.find(|permission| permission.name == name).unwrap();
        permission.ranks.retain(|&(other, _)| other != rank);
        permission.ranks.push((rank, value));
        Ok(())
    }

    fn banned_by(&self, ban: i32, _: i64) -> Result<Option<i32>, StoreError> {
        drop(self.tables()?);
        // Each user has the ban with a hundred more than their own number.
        Ok(Some(ban - 100).filter(|user| *user > 0))
    }

    fn revoke_ban(&self, ban: i32, _: i64) -> Result<bool, StoreError> {
        self.jot(format!("ban {ban} is lifted"))?;
        Ok(true)
    }

    fn add_note(&self, user: i32, by: (i32, &str), text: &str, _: i64) -> Result<(), StoreError> {
        self.jot(format!("{} notes about {user}: {text}", by.1))
    }

    fn drop_note(&self, note: i32, _: i32, by: Option<i32>) -> Result<bool, StoreError> {
        drop(self.tables()?);
        // Each member of the staff has written the note with their own number.
        Ok(by.map_or(note > 0, |by| note == by))
    }

    fn add_word(&self, word: &str, replacement: &str) -> Result<(), StoreError> {
        self.jot(format!("{word} is read as {replacement}"))
    }

    fn coin_word(
        &self,
        word: &str,
        replacement: &str,
        is_for_prefixes: bool,
    ) -> Result<(), StoreError> {
        if word == "known" {
            return Err(StoreError::Panicked);
        }
        self.jot(format!("{word} is {replacement}, {is_for_prefixes}"))
    }

    fn drop_word(&self, word: &str) -> Result<bool, StoreError> {
        self.jot(format!("{word} may be said"))?;
        Ok(word == "known")
    }

    fn keep_settings(&self, settings: &[(&'static str, String)]) -> Result<(), StoreError> {
        for (name, value) in settings {
            self.jot(format!("{name}={value}"))?;
        }
        Ok(())
    }
}
