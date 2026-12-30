//! Rooms and places in a guild that people are given because a website asks for it.

use super::super::guilds::GUILDS;
use super::super::ledger::MOVABLES;
use super::super::{Hotel, Moment};
use super::is_somebody;
use crate::bundle::{Sale, Sold, packet};
use crate::guild::Tie;
use crate::guild::invitation::affairs::withdraw;
use crate::purse::Currency;
use crate::rcon::bounty::Entry;
use crate::rcon::{Outcome, Reply, Waiting};
use crate::room::estate::packet::may_create;
use crate::shop::Wing;
use crate::store::{Store, StoreError};

/// How many rooms somebody may have.
#[derive(Debug, Clone)]
enum Most {
    /// So many, as is known of whoever is here.
    Known(i32),
    /// As many as this gives whoever is not: outside the club, in it, and for each rank.
    Asked(i32, i32, Vec<(i32, i32)>),
}

impl Most {
    fn of(&self, store: &dyn Store, user: i32, rank: i32, at: i64) -> Result<i32, StoreError> {
        Ok(match self {
            Self::Known(most) => *most,
            Self::Asked(outside, in_club, ranks) => {
                let most = if store.is_in_club(user, at)? {
                    *in_club
                } else {
                    *outside
                };
                let of_rank = ranks.iter().find(|(id, _)| *id == rank);
                of_rank.map_or(most, |&(_, of_rank)| most.max(of_rank))
            }
        })
    }
}

impl Hotel {
    fn most_rooms_of(&self, user: i32, now: Moment) -> Most {
        let care = &self.house.estate;
        let here = self.here(user).and_then(|id| self.guest(id));
        here.map_or_else(
            || {
                let ranks = self.ranks.iter().map(|rank| (rank.id, rank.most_rooms));
                Most::Asked(care.rooms, care.rooms_in_club, ranks.collect())
            },
            |guest| Most::Known(care.rooms_for(&guest.account, now.seconds())),
        )
    }

    /// Gives somebody the room that a page of the shop stands for.
    pub(super) fn send_room_of(&self, by: Waiting, user: i32, page: i32) {
        let room = self.shop.page(Wing::Normal, page);
        let room = room.map_or(0, |page| page.record.room);
        self.once_written_down(room, move |hotel, now| {
            hotel.send_written_room(by, user, page, now);
        });
    }

    fn send_written_room(&self, by: Waiting, user: i32, page: i32, now: Moment) {
        let sold = self.shop.page(Wing::Normal, page);
        let Some(sold) = sold.filter(|page| page.sells_room()) else {
            return by.tell(Reply::refused("not a room bundle page"));
        };
        let room = sold.record.room;
        let is_here = self.here(user).is_some();
        let is_gone = self.deleted.contains(&room);
        let most = self.most_rooms_of(user, now);
        let (has_bots, at) = (self.house.shop.rooms_have_bots, now.seconds());
        self.ask_for_site(
            by,
            (
                MOVABLES,
                Reply::new(Outcome::Failed, "failed to give room bundle"),
            ),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::nobody()));
                };
                let most = most.of(store, user, whom.rank, at)?;
                let sale = Sale {
                    user,
                    name: whom.name,
                    room,
                    most,
                    credits: 0,
                    points: 0,
                    currency: Currency::CREDITS,
                    is_spared_credits: true,
                    is_spared_points: true,
                    has_bots,
                    badges: Vec::new(),
                };
                // Whoever is here hears first that there is no such room, and whoever is not that they have too many.
                let is_known = !is_gone && store.owner_of(room)?.is_some();
                let sold = if !is_known && (is_here || store.count_rooms(user)? < most) {
                    Sold::NoRoom
                } else {
                    store.buy_room(&sale)?
                };
                Ok(Ok((sold, sale)))
            },
            move |hotel, (sold, sale), _| hotel.room_sent(page, &sold, &sale, is_here),
        );
    }

    fn room_sent(&self, page: i32, sold: &Sold, sale: &Sale, was_here: bool) -> Reply {
        let id = self.here(sale.user);
        match sold {
            Sold::Done { room, name, .. } => {
                if let Some(id) = id {
                    self.tell(id, packet::bought(page, *room, name, &sale.name));
                }
                Reply::done_to(was_here || id.is_some())
            }
            Sold::TooMany(count) => {
                if let Some(id) = id.filter(|_| was_here) {
                    self.tell(id, may_create(*count, sale.most));
                }
                Reply::refused("room bundle could not be given (room limit?)")
            }
            Sold::TooPoor | Sold::NoRoom => Reply::refused("room bundle could not be given"),
        }
    }

    /// Gives somebody a room of their own that is like this one. The website hears the number of it.
    pub(super) fn copy_room_for(&self, by: Waiting, user: i32, room: i32) {
        self.once_written_down(room, move |hotel, now| {
            hotel.copy_written_room(by, user, room, now);
        });
    }

    fn copy_written_room(&self, by: Waiting, user: i32, room: i32, now: Moment) {
        let is_here = self.here(user).is_some();
        let is_gone = self.deleted.contains(&room);
        let most = self.most_rooms_of(user, now);
        let at = now.seconds();
        self.ask_for_site(
            by,
            (MOVABLES, Reply::new(Outcome::Failed, "failed to give room")),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::nobody()));
                };
                if is_gone || store.owner_of(room)?.is_none() {
                    return Ok(Err(Reply::no_room()));
                }
                let most = most.of(store, user, whom.rank, at)?;
                let count = store.count_rooms(user)?;
                if count >= most {
                    return Ok(Ok(Err((count, most))));
                }
                let made = store.copy_room(room, user, &whom.name)?;
                Ok(made.map(|made| Ok(made.room)).ok_or_else(Reply::no_room))
            },
            move |hotel, made, _| {
                let id = hotel.here(user);
                match made {
                    Ok(made) if id.is_some() => Reply::new(Outcome::Done, made.to_string()),
                    Ok(made) => Reply::new(Outcome::Done, format!("offline:{made}")),
                    Err((count, most)) => {
                        if let Some(id) = id.filter(|_| is_here) {
                            hotel.tell(id, may_create(count, most));
                        }
                        Reply::refused("room limit reached")
                    }
                }
            },
        );
    }

    /// Has somebody be in a guild, or run it, whoever may come in otherwise.
    pub(super) fn admit_for(
        &self,
        by: Waiting,
        user: i32,
        (guild, runs_it): (i32, bool),
        now: Moment,
    ) {
        let is_here = self.here(user).is_some();
        let at = now.seconds();
        self.ask_for_site(
            by,
            (
                GUILDS,
                Reply::new(Outcome::Failed, "failed to give group membership"),
            ),
            move |store| {
                let Some(guild) = store.guild(guild)? else {
                    return Ok(Err(Reply::refused("group not found")));
                };
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                if guild.owner == user {
                    return Ok(Err(Reply::refused("already a member")));
                }
                if let Entry::Refused(why) = store.put_in_guild(guild.id, user, runs_it, at)? {
                    return Ok(Err(Reply::refused(why)));
                }
                let withdrawn = withdraw(store, guild.id, user).unwrap_or_else(|error| {
                    tracing::error!(user, %error, "an invitation is not taken back");
                    None
                });
                let guild = store.guild(guild.id)?.unwrap_or(guild);
                Ok(Ok((guild, withdrawn)))
            },
            move |hotel, (guild, withdrawn), now| {
                hotel.tell_withdrawn(withdrawn);
                let tie = if runs_it { Tie::Admin } else { Tie::Member };
                hotel.is_let_in_as(user, &guild, tie, now);
                Reply::done_to(is_here || hotel.here(user).is_some())
            },
        );
    }
}
