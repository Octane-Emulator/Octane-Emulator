//! What a website's gifts ask, without a database.

use polaris_server::achievement::Achievement;
use polaris_server::club::{Club, Membership};
use polaris_server::effect::Owned;
use polaris_server::furniture::StoredItem;
use polaris_server::guild::Tie;
use polaris_server::pet::Fauna;
use polaris_server::purse::Currency;
use polaris_server::rcon::bounty::{BountyRecords, Entry, Lent};
use polaris_server::room::replica::{Kept, Replica};
use polaris_server::shop::{Good, NewBadge, Order, Outcome, Parcel, Receipt, Way};
use polaris_server::store::{Store as _, StoreError};

use crate::memory::Memory;

fn plain_copy(article: i32) -> Good {
    Good::Furniture {
        article,
        state: String::new(),
        badge: None,
        is_pair: false,
        is_hopper: false,
        guild: None,
    }
}

fn free_order(user: i32, goods: &[Good], now: i64) -> Order {
    Order {
        user,
        offer: 0,
        name: String::new(),
        amount: 1,
        way: Way::Mixed,
        goods: goods.to_vec(),
        is_single: false,
        credits: 0,
        points: 0,
        currency: Currency::CREDITS,
        is_spared: (false, false),
        is_free: true,
        edition: None,
        daily: None,
        rented_until: None,
        bubble: 0,
        unlocks: Vec::new(),
        now,
    }
}

impl Memory {
    /// Notes this down, and says whether it was not noted before.
    fn hand(&self, user: i32, what: &str) -> Result<bool, StoreError> {
        let line = format!("{user} gets {what}");
        let mut tables = self.tables()?;
        let is_new = !tables.book.contains(&line);
        tables.book.push(line);
        Ok(is_new)
    }
}

impl BountyRecords for Memory {
    fn give_badges(
        &self,
        user: i32,
        codes: &[String],
    ) -> Result<Vec<Option<NewBadge>>, StoreError> {
        let given = codes.iter().map(|code| {
            let is_new = self.hand(user, code)?;
            Ok(is_new.then(|| NewBadge {
                id: 70,
                code: code.clone(),
                owners: 1,
            }))
        });
        given.collect()
    }

    fn add_score(&self, user: i32, points: i32) -> Result<Option<i32>, StoreError> {
        let mut tables = self.tables()?;
        tables.praise.push((user, 0, points));
        let score = tables.achieved.scores.entry(user).or_insert(0);
        *score += points;
        Ok(Some(*score))
    }

    fn add_track_points(&self, user: i32, track: &str, points: i32) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        let kept = tables.tracks.points.entry((user, track.to_owned()));
        let kept = kept.or_default();
        kept.0 += points;
        Ok(kept.0)
    }

    fn add_spins(&self, user: i32, more: i32, (day, free): (i32, i32)) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.spins.entry(user).or_insert((day, free, 0)).2 += more;
        Ok(())
    }

    fn give_bubble(&self, user: i32, bubble: i32, _: i64) -> Result<bool, StoreError> {
        self.hand(user, &format!("bubble {bubble}"))
    }

    fn give_effects(
        &self,
        user: i32,
        (effect, lasts): (i32, i32),
        count: i32,
        is_here: bool,
    ) -> Result<Owned, StoreError> {
        self.hand(user, &format!("{count} effects {effect}, here: {is_here}"))?;
        Ok(Owned {
            effect,
            lasts,
            since: -1,
            total: count,
        })
    }

    fn give_recipe(&self, user: i32, recipe: i32) -> Result<bool, StoreError> {
        self.hand(user, &format!("recipe {recipe}"))
    }

    fn give_tokens(&self, user: i32, tokens: i32) -> Result<(), StoreError> {
        self.hand(user, &format!("{tokens} tokens")).map(drop)
    }

    fn hand_goods(
        &self,
        user: i32,
        goods: &[Good],
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let order = free_order(user, goods, now);
        let Outcome::Done(mut receipt) = self.buy(&order, fauna)? else {
            return Ok(None);
        };
        receipt.paid.clear();
        Ok(Some(*receipt))
    }

    fn kept(&self, user: i32) -> Result<(usize, usize), StoreError> {
        let pets = self.pets_of(user, &Fauna::default())?;
        Ok((pets.len(), self.bots_of(user)?.len()))
    }

    fn copy_room(&self, room: i32, owner: i32, name: &str) -> Result<Option<Replica>, StoreError> {
        let mut tables = self.tables()?;
        let Some(mut made) = tables.rooms.get(&room).cloned() else {
            return Ok(None);
        };
        made.id = tables.rooms.keys().max().unwrap() + 1;
        made.owner_id = owner;
        name.clone_into(&mut made.owner_name);
        let room = made.id;
        tables.rooms.insert(room, made);
        Ok(Some(Replica {
            room,
            pieces: 2,
            bots: 1,
        }))
    }

    fn keep_as_template(&self, room: i32) -> Result<Option<Kept>, StoreError> {
        let is_there = self.tables()?.rooms.contains_key(&room);
        Ok(is_there.then_some(Kept {
            template: 12,
            pieces: 3,
            left_out: 1,
        }))
    }

    fn put_in_guild(
        &self,
        guild: i32,
        user: i32,
        runs_it: bool,
        now: i64,
    ) -> Result<Entry, StoreError> {
        let mut tables = self.tables()?;
        let tie = tables.ties.get(&(guild, user)).map(|(tie, _)| *tie);
        let why = match tie {
            Some(Tie::Blocked) => "user is blocked from this group",
            Some(Tie::Owner | Tie::Admin) => "already a member",
            Some(Tie::Member) if !runs_it => "already a member",
            _ => {
                let tie = if runs_it { Tie::Admin } else { Tie::Member };
                tables.ties.insert((guild, user), (tie, now));
                return Ok(Entry::Made);
            }
        };
        Ok(Entry::Refused(why))
    }

    fn send_present(
        &self,
        article: Option<i32>,
        parcel: &Parcel,
    ) -> Result<Vec<StoredItem>, StoreError> {
        let goods: Vec<Good> = article.map(plain_copy).into_iter().collect();
        let order = free_order(parcel.to, &goods, 0);
        let Outcome::Done(receipt) = self.give(&order, parcel, &Fauna::default())? else {
            return Ok(Vec::new());
        };
        Ok(receipt.furniture)
    }

    fn lent_rank(&self, user: i32) -> Result<Option<Lent>, StoreError> {
        let tables = self.tables()?;
        let rank = tables.ranks_of.get(&user).copied().unwrap_or(1);
        let lent = tables.temporary_ranks.get(&user);
        Ok(lent.map(|&(until, then)| Lent { rank, then, until }))
    }

    fn counted_for(&self, user: i32, achievement: &Achievement) -> Result<(i32, i32), StoreError> {
        let achieved = &self.tables()?.achieved;
        let waits = achieved.waiting.get(&(user, achievement.id));
        let waits = waits.copied().unwrap_or(0);
        Ok((achieved.of(user, &achievement.name), waits))
    }

    fn give_clothing(&self, user: i32, cloth: i32) -> Result<Option<bool>, StoreError> {
        let is_known = self.tables()?.clothing.iter().any(|it| it.id == cloth);
        if !is_known {
            return Ok(None);
        }
        self.hand(user, &format!("cloth {cloth}")).map(Some)
    }

    fn settle_in(&self, _: i32) -> Result<(), StoreError> {
        Ok(())
    }

    fn shorten_club(
        &self,
        user: i32,
        _: Club,
        by: Option<i32>,
        now: i64,
    ) -> Result<Option<Membership>, StoreError> {
        let mut tables = self.tables()?;
        let membership = tables.memberships.get_mut(&user);
        Ok(membership.filter(|it| it.runs(now)).map(|membership| {
            let left = membership.left(now);
            membership.until -= by.map_or(left, |by| left.min(by.into()));
            *membership
        }))
    }
}
