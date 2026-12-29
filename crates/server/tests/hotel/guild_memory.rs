//! The questions about groups, answered from memory.

use polaris_server::guild::badge::Part;
use polaris_server::guild::records::{GuildRecords, Made};
use polaris_server::guild::{Candidate, Charter, Guild, Leaf, Member, Tie};
use polaris_server::purse::{Booked, Currency};
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};

fn member(tables: &Tables, guild: i32, user: i32) -> Option<Member> {
    let &(tie, since) = tables.ties.get(&(guild, user))?;
    Some(Member {
        user,
        name: format!("user-{user}"),
        figure: "hd-180-1".to_owned(),
        since,
        tie,
    })
}

pub(crate) fn guild(tables: &Tables, id: i32) -> Option<Guild> {
    let guild = tables.guilds.get(&id)?;
    let count = |which: fn(Tie) -> bool| {
        let ties = tables
            .ties
            .iter()
            .filter(|&(&(of, _), &(tie, _))| of == id && which(tie));
        i32::try_from(ties.count()).unwrap()
    };
    Some(Guild {
        room_name: tables.rooms.get(&guild.room)?.name.clone(),
        owner_name: format!("user-{}", guild.owner),
        members: count(|tie| tie.rank().is_some()),
        asking: count(|tie| tie == Tie::Asking),
        ..guild.clone()
    })
}

impl GuildRecords for Memory {
    fn guild_parts(&self) -> Result<Vec<Part>, StoreError> {
        Ok(self.tables()?.guild_parts.clone())
    }

    fn guild_badges(&self) -> Result<Vec<String>, StoreError> {
        let badges = self
            .tables()?
            .guilds
            .values()
            .map(|guild| guild.badge.clone())
            .collect();
        Ok(badges)
    }

    fn guild(&self, id: i32) -> Result<Option<Guild>, StoreError> {
        Ok(guild(&*self.tables()?, id))
    }

    fn guilds(&self, guilds: &[i32]) -> Result<Vec<Guild>, StoreError> {
        let tables = self.tables()?;
        Ok(guilds.iter().filter_map(|&id| guild(&tables, id)).collect())
    }

    fn guilds_of(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        let ties = tables.ties.iter();
        let ties = ties.filter(|&(&(_, of), &(tie, _))| of == user && tie.rank().is_some());
        Ok(ties.map(|(&(guild, _), _)| guild).collect())
    }

    fn guilds_owned_by(&self, owner: i32) -> Result<Vec<Guild>, StoreError> {
        let tables = self.tables()?;
        let guilds = tables.guilds.values().filter(|guild| guild.owner == owner);
        let mut guilds: Vec<i32> = guilds.map(|guild| guild.id).collect();
        guilds.sort_unstable();
        Ok(guilds
            .into_iter()
            .filter_map(|id| guild(&tables, id))
            .collect())
    }

    fn count_guilds_of(&self, user: i32) -> Result<i32, StoreError> {
        Ok(i32::try_from(self.guilds_of(user)?.len()).unwrap())
    }

    fn tie(&self, guild: i32, user: i32) -> Result<Option<Member>, StoreError> {
        let tables = self.tables()?;
        if tables.out_of_reach.contains(&user) {
            return Err(StoreError::Panicked);
        }
        Ok(member(&tables, guild, user))
    }

    fn guild_members(&self, guild: i32, leaf: &Leaf) -> Result<(Vec<Member>, i32), StoreError> {
        let tables = self.tables()?;
        let is_on = |tie: Tie| match leaf.level {
            1 => tie.runs(),
            2 => tie == Tie::Asking,
            3 => tie == Tie::Blocked,
            _ => tie.rank().is_some(),
        };
        let users = tables.ties.keys().filter(|&&(of, _)| of == guild);
        let mut members: Vec<Member> = users
            .filter_map(|&(_, user)| member(&tables, guild, user))
            .filter(|member| is_on(member.tie) && member.name.contains(&leaf.query))
            .collect();
        members.sort_by_key(|member| (member.tie, member.since));
        let count = i32::try_from(members.len()).unwrap();
        let from = usize::try_from(leaf.page * 14).unwrap();
        Ok((members.into_iter().skip(from).take(14).collect(), count))
    }

    fn asking(&self, guild: i32, most: i32) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        let ties = tables.ties.iter();
        let ties = ties.filter(|&(&(of, _), &(tie, _))| of == guild && tie == Tie::Asking);
        let users = ties.map(|(&(_, user), _)| user);
        Ok(users.take(usize::try_from(most).unwrap()).collect())
    }

    fn rooms_without_guild(&self, owner: i32) -> Result<Vec<Candidate>, StoreError> {
        let tables = self.tables()?;
        let rooms = tables.rooms.values();
        let mut rooms: Vec<Candidate> = rooms
            .filter(|room| room.owner_id == owner && room.group.is_none())
            .map(|room| Candidate {
                id: room.id,
                name: room.name.clone(),
                has_right_holders: tables
                    .standings
                    .iter()
                    .any(|(&(at, _), standing)| at == room.id && standing.has_rights),
            })
            .collect();
        rooms.sort_by_key(|room| std::cmp::Reverse(room.id));
        Ok(rooms)
    }

    fn guild_of_room(&self, room: i32) -> Result<Option<(i32, i32)>, StoreError> {
        let tables = self.tables()?;
        let room = tables.rooms.get(&room);
        Ok(room.map(|room| {
            let guild = room.group.as_ref().map_or(0, |group| group.id);
            (room.owner_id, guild)
        }))
    }

    fn found_guild(&self, charter: &Charter, now: i64) -> Result<Option<Made>, StoreError> {
        let mut tables = self.tables()?;
        if charter.price > 100 {
            return Ok(None);
        }
        let id = tables.guilds.keys().max().map_or(1, |last| last + 1);
        tables.guilds.insert(
            id,
            Guild {
                id,
                name: charter.name.clone(),
                description: charter.description.clone(),
                room: charter.room,
                owner: charter.user,
                colours: charter.colours,
                badge: charter.badge.clone(),
                made: now,
                ..Guild::default()
            },
        );
        tables.ties.insert((id, charter.user), (Tie::Owner, now));
        let made = guild(&tables, id).unwrap();
        tables.rooms.get_mut(&charter.room).unwrap().group = Some(made.of_room());
        let paid = (charter.price > 0).then_some((
            Currency::CREDITS,
            -charter.price,
            Booked {
                after: 100 - charter.price,
                line: 1,
            },
        ));
        Ok(Some((made, paid.into_iter().collect())))
    }

    fn set_guild(&self, guild: &Guild) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        if let Some(room) = tables.rooms.get_mut(&guild.room) {
            room.group = Some(guild.of_room());
        }
        tables.guilds.insert(guild.id, guild.clone());
        Ok(())
    }

    fn enter_guild(&self, guild: i32, user: i32, tie: Tie, now: i64) -> Result<(), StoreError> {
        self.tables()?.ties.insert((guild, user), (tie, now));
        Ok(())
    }

    fn let_into_guild(&self, guild: i32, user: i32, _now: i64) -> Result<bool, StoreError> {
        self.change_tie(guild, user, Tie::Asking, Tie::Member)
    }

    fn change_tie(&self, guild: i32, user: i32, from: Tie, to: Tie) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let tie = tables.ties.get_mut(&(guild, user));
        Ok(tie
            .filter(|(tie, _)| *tie == from)
            .map(|(tie, _)| *tie = to)
            .is_some())
    }

    fn leave_guild(&self, guild: i32, user: i32, was: Tie) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let is_that = tables
            .ties
            .get(&(guild, user))
            .is_some_and(|(tie, _)| *tie == was);
        if is_that {
            tables.ties.remove(&(guild, user));
        }
        Ok(is_that)
    }

    fn wear_guild(&self, user: i32, guild: i32) -> Result<(), StoreError> {
        self.tables()?.worn.insert(user, guild);
        Ok(())
    }

    fn delete_guild(&self, guild: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.guilds.remove(&guild);
        tables.ties.retain(|&(of, _), _| of != guild);
        tables.invitations.retain(|asked| asked.guild != guild);
        for room in tables.rooms.values_mut() {
            if room.group.as_ref().is_some_and(|group| group.id == guild) {
                room.group = None;
            }
        }
        Ok(())
    }

    fn clear_forum(&self, guild: i32) -> Result<(), StoreError> {
        self.tables()?
            .book
            .push(format!("the forum of {guild} is gone"));
        Ok(())
    }

    fn count_furniture(&self, room: i32, user: i32) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        let items = tables.furniture.values();
        let count = items.filter(|item| item.place.room == room && item.owner == user);
        Ok(i32::try_from(count.count()).unwrap())
    }

    fn is_in_room(&self, item: i32, room: i32) -> Result<bool, StoreError> {
        let tables = self.tables()?;
        Ok(tables
            .furniture
            .get(&item)
            .is_some_and(|item| item.place.room == room))
    }

    fn is_in_club(&self, user: i32, now: i64) -> Result<bool, StoreError> {
        let tables = self.tables()?;
        let membership = tables.memberships.get(&user);
        Ok(membership.is_some_and(|membership| membership.runs(now)))
    }
}
