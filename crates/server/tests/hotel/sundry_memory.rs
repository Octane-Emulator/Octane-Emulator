//! Small things that have little to do with each other, as they are kept without a database.

use std::collections::{BTreeMap, BTreeSet};

use polaris_server::pet::Fauna;
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::shop::{Good, Receipt};
use polaris_server::store::StoreError;
use polaris_server::sundry::records::{Claim, SundryRecords};
use polaris_server::sundry::{Discord, Look, Outcome, RoomWith};

use crate::memory::Memory;

/// The looks there are, what is had for nothing and by whom, and what Discord may know.
#[derive(Debug, Default)]
pub(crate) struct Sundry {
    pub(crate) looks: Vec<Look>,
    /// What there is behind each of them.
    pub(crate) free: BTreeMap<&'static str, Vec<Good>>,
    pub(crate) had: BTreeSet<(i32, String)>,
    pub(crate) discord: BTreeMap<i32, Discord>,
}

impl SundryRecords for Memory {
    fn first_looks(&self) -> Result<Vec<Look>, StoreError> {
        Ok(self.tables()?.sundry.looks.clone())
    }

    fn discord_of(&self, user: i32) -> Result<Discord, StoreError> {
        let kept = self.tables()?.sundry.discord.get(&user).copied();
        Ok(kept.unwrap_or_default())
    }

    fn keep_discord(&self, user: i32, discord: &Discord) -> Result<(), StoreError> {
        self.tables()?.sundry.discord.insert(user, *discord);
        Ok(())
    }

    fn rooms_with(&self, user: i32) -> Result<Vec<RoomWith>, StoreError> {
        let tables = self.tables()?;
        let mut counts: BTreeMap<i32, i32> = BTreeMap::new();
        let items = tables.furniture.values();
        for item in items.filter(|item| item.owner == user && item.place.room > 0) {
            *counts.entry(item.place.room).or_default() += 1;
        }
        let rooms = counts.into_iter().map(|(room, count)| RoomWith {
            room,
            name: tables.rooms[&room].name.clone(),
            owner: tables.rooms[&room].owner_name.clone(),
            count,
        });
        Ok(rooms.collect())
    }

    fn much_in(&self, user: i32, room: i32) -> Result<i32, StoreError> {
        let rooms = self.rooms_with(user)?;
        let found = rooms.into_iter().find(|with| with.room == room);
        Ok(found.map_or(0, |with| with.count))
    }

    fn has_claimed(&self, user: i32, name: &str) -> Result<bool, StoreError> {
        let sundry = &self.tables()?.sundry;
        let is_had = sundry.had.contains(&(user, name.to_owned()));
        Ok(is_had || !sundry.free.contains_key(name))
    }

    fn claim(
        &self,
        claim: &Claim,
        _: &dyn Fn(i32) -> bool,
        fauna: &Fauna,
    ) -> Result<(Outcome, Receipt), StoreError> {
        let goods = {
            let sundry = &mut self.tables()?.sundry;
            let Some(goods) = sundry.free.get(claim.name.as_str()).cloned() else {
                return Ok((Outcome::Unavailable, Receipt::default()));
            };
            if !sundry.had.insert((claim.user, claim.name.clone())) {
                return Ok((Outcome::Had, Receipt::default()));
            }
            goods
        };
        let receipt = self.hand_goods(claim.user, &goods, fauna, claim.now)?;
        Ok((Outcome::Claimed, receipt.unwrap_or_default()))
    }

    fn is_numbered(&self, _: i32) -> Result<bool, StoreError> {
        Ok(false)
    }
}
