//! Looking rooms up, and seeing to them.

use std::sync::Arc;

use polaris_game::Command;
use polaris_net::ConnectionId;

use super::super::entrance::key;
use super::super::{Hotel, Moment};
use super::{Act, Answer, FAILED, Guard, INVALID, NO_ROOM, Operator, TOO_HIGH, Task};
use crate::housekeeping::{
    Bustle, LONGEST_NAME, Premises, Target, fits, normal, on_one_line, packet, seconds, tags,
};
use crate::room::regime::packet::room_muted;
use crate::room::{Access, RoomRecord, estate};
use crate::session::{RoomWish, Tags};
use crate::store::{Store, StoreError};

/// How many rooms are shown at once at most.
const MOST_FOUND: i32 = 50;
/// How long the name of a room may be.
const LONGEST_ROOM_NAME: usize = 50;
/// And what is said of it.
const LONGEST_DESCRIPTION: usize = 250;
/// How many people may fit in one.
const MAX_USERS: std::ops::RangeInclusive<i32> = 1..=200;
/// The ways to say who may trade in one.
const TRADE_MODES: std::ops::RangeInclusive<i32> = 0..=2;

/// Nobody, for looking up a room as nobody sees it.
const NOBODY: i32 = 0;

fn premises(store: &dyn Store, room: i32, now: i64) -> Result<Option<Premises>, StoreError> {
    let Some((record, _)) = store.room(room, NOBODY, now)? else {
        return Ok(None);
    };
    Ok(Some(Premises {
        room: record,
        made: store.room_made(room)?,
    }))
}

/// A room somebody may do something to: they have to stand above its owner.
fn manageable(store: &dyn Store, guard: Guard, room: i32, now: i64) -> Answer<RoomRecord> {
    let Some((record, _)) = store.room(room, NOBODY, now)? else {
        return Ok(Err(NO_ROOM));
    };
    Ok(if guard.may_target(store, record.owner_id)? {
        Ok(record)
    } else {
        Err(TOO_HIGH)
    })
}

impl Hotel {
    fn bustle(&self, room: i32) -> Bustle {
        match self.open.get(&room) {
            Some(open) => Bustle {
                people: self.crowd(room),
                is_muted: open.is_muted,
            },
            None => Bustle {
                people: 0,
                is_muted: self.office.mutes.contains_key(&room),
            },
        }
    }

    pub(super) fn find_premises(&self, id: ConnectionId, room: i32, now: Moment) {
        if room <= 0 || self.deleted.contains(&room) {
            return self.tell(id, packet::room(None));
        }
        let at = now.seconds();
        self.ask_then(
            key(room),
            move |store| premises(store, room, at),
            move |hotel, found, _| {
                let found = found.unwrap_or_else(|error| {
                    tracing::error!(room, %error, "a room could not be looked up");
                    None
                });
                let found = found.as_ref().map(|found| (found, hotel.bustle(room)));
                hotel.tell(id, packet::room(found));
            },
        );
    }

    pub(super) fn search_premises(
        &self,
        id: ConnectionId,
        name: &str,
        is_whole: bool,
        most: i32,
        now: Moment,
    ) {
        let name = normal(name).to_owned();
        if name.is_empty() || !fits(&name, LONGEST_NAME) {
            return self.tell(id, packet::rooms(&[]));
        }
        let (most, at) = (most.clamp(1, MOST_FOUND), now.seconds());
        self.ask_then(
            id.get(),
            move |store| {
                let mut found = Vec::new();
                for room in store.rooms_called(&name, is_whole, most)? {
                    found.extend(premises(store, room, at)?);
                }
                Ok(found)
            },
            move |hotel, found: Result<Vec<Premises>, _>, _| {
                let found = found.unwrap_or_else(|error| {
                    tracing::error!(%error, "rooms could not be looked for");
                    Vec::new()
                });
                let there = found
                    .into_iter()
                    .filter(|found| !hotel.deleted.contains(&found.room.id));
                let rooms: Vec<(Premises, Bustle)> = there
                    .map(|found| {
                        let bustle = hotel.bustle(found.room.id);
                        (found, bustle)
                    })
                    .collect();
                hotel.tell(id, packet::rooms(&rooms));
            },
        );
    }

    /// Why nothing can be done to a room, as far as that is known without looking it up.
    fn fault_of(&self, room: i32) -> Option<&'static str> {
        if room <= 0 {
            Some(INVALID)
        } else {
            self.deleted.contains(&room).then_some(NO_ROOM)
        }
    }

    /// Has a room be open to everybody, or to those who ring.
    pub(super) fn open_up(&self, by: Operator, room: i32, is_open: bool, now: Moment) {
        let action = if is_open { "room.open" } else { "room.close" };
        if let Some(why) = self.fault_of(room) {
            return self.refuse_act(&by, action, why);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        self.have_done(
            Task::new(by, action, key(room)),
            move |store| {
                let mut record = match manageable(store, guard, room, at)? {
                    Ok(record) => record,
                    Err(why) => return Ok(Err(why)),
                };
                record.access = if is_open {
                    Access::Open
                } else {
                    Access::Doorbell
                };
                store.set_room(&record)?;
                Ok(Ok(record))
            },
            move |hotel, _, record, _| {
                hotel.revise(&record);
                let detail = format!("roomId={room} open={is_open}");
                Act::new(Target::Room(room), detail).labelled(&record.name)
            },
        );
    }

    /// Has nobody but those with rights speak in a room for a while, or everybody again.
    pub(super) fn mute_premises(&self, by: Operator, room: i32, minutes: i32, now: Moment) {
        const ACTION: &str = "room.mute";
        let fault = if minutes < 0 { Some(INVALID) } else { None };
        if let Some(why) = fault.or_else(|| self.fault_of(room)) {
            return self.refuse_act(&by, ACTION, why);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        self.have_done(
            Task::new(by, ACTION, key(room)),
            move |store| manageable(store, guard, room, at),
            move |hotel, _, record, now| {
                let is_muted = minutes > 0;
                if is_muted {
                    let until = now.seconds().saturating_add(seconds(minutes, 60).into());
                    hotel.office.mutes.insert(room, until);
                } else {
                    hotel.office.mutes.remove(&room);
                }
                // Nobody in it is told: they find out when they say something.
                if let Some(open) = hotel.open.get_mut(&room) {
                    open.is_muted = is_muted;
                }
                let detail = format!("roomId={room} minutes={minutes} muted={is_muted}");
                Act::new(Target::Room(room), detail).labelled(&record.name)
            },
        );
    }

    /// Lets everybody speak again in the rooms that have been muted for long enough.
    pub(super) fn lift_room_mutes(&mut self, now: Moment) {
        let mutes = self.office.mutes.iter();
        let over: Vec<i32> = mutes
            .filter(|&(_, &until)| until <= now.seconds())
            .map(|(&room, _)| room)
            .collect();
        for room in over {
            self.office.mutes.remove(&room);
            let Some(open) = self.open.get_mut(&room) else {
                continue;
            };
            if std::mem::take(&mut open.is_muted) {
                self.tell_each(self.people_in(room), &room_muted(false));
            }
        }
    }

    /// Gives everything in a room back to its owners, if anybody is in it. In one nobody is in there is
    /// nothing, as far as the window knows.
    pub(super) fn empty_premises(&self, by: Operator, room: i32, now: Moment) {
        const ACTION: &str = "room.kick_all";
        if let Some(why) = self.fault_of(room) {
            return self.refuse_act(&by, ACTION, why);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        self.have_done(
            Task::new(by, ACTION, key(room)),
            move |store| manageable(store, guard, room, at),
            move |hotel, _, record, _| {
                if hotel.is_open(room) {
                    hotel.tell_room(room, Command::ReturnAll);
                }
                Act::new(Target::Room(room), format!("roomId={room}")).labelled(&record.name)
            },
        );
    }

    /// Has a room be somebody else's.
    pub(super) fn hand_over_room(&self, by: Operator, room: i32, to: i32, now: Moment) {
        const ACTION: &str = "room.transfer";
        let fault = if to <= 0 { Some(INVALID) } else { None };
        if let Some(why) = fault.or_else(|| self.fault_of(room)) {
            return self.refuse_act(&by, ACTION, why);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        self.have_done(
            Task::new(by, ACTION, key(room)),
            move |store| {
                let mut record = match manageable(store, guard, room, at)? {
                    Ok(record) => record,
                    Err(why) => return Ok(Err(why)),
                };
                if !guard.may_target(store, to)? {
                    return Ok(Err(TOO_HIGH));
                }
                let Some(owner) = store.subject(to)? else {
                    return Ok(Err("housekeeping.error.new_owner_not_found"));
                };
                if !store.hand_over_room(room, to, &owner.name)? {
                    return Ok(Err(NO_ROOM));
                }
                let before = std::mem::replace(&mut record.owner_id, to);
                record.owner_name = owner.name;
                Ok(Ok((record, before)))
            },
            move |hotel, _, (record, before), now| {
                hotel.revise(&record);
                for user in [before, to] {
                    hotel.look_at_networks_again(user);
                }
                hotel.has_changed_hands(room, now);
                for id in hotel.people_in(room) {
                    if let Some(guest) = hotel.guest_mut(id) {
                        let is_theirs = guest.account.id == to;
                        if let Some(stay) = guest.stay_mut() {
                            stay.standing.is_owner = is_theirs;
                        }
                    }
                    hotel.refresh_rights(id, now);
                }
                let detail = format!("roomId={room} newOwner={}", record.owner_name);
                Act::new(Target::Room(room), detail).labelled(&record.name)
            },
        );
    }

    /// Has a room be no more. That is done once everybody is out of it.
    pub(super) fn tear_down(&self, by: Operator, room: i32, now: Moment) {
        const ACTION: &str = "room.delete";
        if let Some(why) = self.fault_of(room) {
            return self.refuse_act(&by, ACTION, why);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        self.ask_then(
            key(room),
            move |store| manageable(store, guard, room, at),
            move |hotel, record, now| {
                let record = match record {
                    Ok(Ok(record)) => record,
                    Ok(Err(why)) => return hotel.refuse_act(&by, ACTION, why),
                    Err(error) => {
                        tracing::error!(room, %error, "it could not be looked up");
                        return hotel.refuse_act(&by, ACTION, FAILED);
                    }
                };
                if !hotel.deleted.insert(room) {
                    return hotel.refuse_act(&by, ACTION, NO_ROOM);
                }
                let detail = format!("roomId={room} owner={}", record.owner_name);
                let act = Act::new(Target::Room(room), detail).labelled(&record.name);
                hotel.office.deleting.insert(room, (by, act));
                if hotel.is_open(room) {
                    hotel.close_room(room, false);
                } else {
                    hotel.stop_room(room);
                    hotel.clear_away(room, now);
                }
            },
        );
    }

    /// A room is gone, or could not be deleted. Whoever wanted that from the window is told.
    pub(in crate::hotel) fn torn_down(&mut self, room: i32, is_gone: bool, now: Moment) {
        const ACTION: &str = "room.delete";
        self.office.mutes.remove(&room);
        let Some((by, act)) = self.office.deleting.remove(&room) else {
            return;
        };
        if is_gone {
            self.finish_act(&by, ACTION, &act, now);
        } else {
            self.refuse_act(&by, ACTION, FAILED);
        }
    }

    /// Sets a room.
    pub(super) fn set_premises(&self, by: Operator, wish: &RoomWish, now: Moment) {
        const ACTION: &str = "room.settings";
        let room = wish.room;
        let name = wish.name.as_deref().map(normal);
        let description = wish.description.as_deref().map(normal);
        let chosen = match &wish.tags {
            Tags::Same => Some(None),
            Tags::These(these) => tags(these).map(Some),
            Tags::TooMany => None,
        };
        let is_sound = room > 0
            && name.is_none_or(|name| !name.is_empty() && fits(name, LONGEST_ROOM_NAME))
            && description.is_none_or(|text| fits(text, LONGEST_DESCRIPTION))
            && wish.max_users.is_none_or(|most| MAX_USERS.contains(&most))
            && wish.trade_mode.is_none_or(|it| TRADE_MODES.contains(&it));
        let Some(chosen) = chosen.filter(|_| is_sound) else {
            return self.refuse_act(&by, ACTION, INVALID);
        };
        let directory = Arc::clone(&self.directory);
        let is_one = |category| directory.categories.iter().any(|it| it.id == category);
        if !wish.category.is_none_or(is_one) {
            return self.refuse_act(&by, ACTION, "housekeeping.error.invalid_category");
        }
        if let Some(why) = self.fault_of(room) {
            return self.refuse_act(&by, ACTION, why);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        let name = name.map(str::to_owned);
        let description = description.map(str::to_owned);
        let (max_users, category, trade_mode) = (wish.max_users, wish.category, wish.trade_mode);
        self.have_done(
            Task::new(by, ACTION, key(room)),
            move |store| {
                let mut record = match manageable(store, guard, room, at)? {
                    Ok(record) => record,
                    Err(why) => return Ok(Err(why)),
                };
                let before = record.max_users;
                // What nothing is said of stays as it is.
                record.name = name.unwrap_or(record.name);
                record.description = description.unwrap_or(record.description);
                record.max_users = max_users.unwrap_or(record.max_users);
                record.category = category.unwrap_or(record.category);
                record.trade_mode = trade_mode.unwrap_or(record.trade_mode);
                record.tags = chosen.unwrap_or(record.tags);
                let more_fit_in = record.max_users > before;
                store.set_room(&record)?;
                Ok(Ok((record, more_fit_in)))
            },
            move |hotel, _, (record, more_fit_in), now| {
                hotel.revise(&record);
                let changed = estate::packet::changed(room);
                hotel.tell_each(hotel.people_in(room), &changed);
                if more_fit_in {
                    hotel.take_turn(room, now);
                }
                let detail = format!(
                    "roomId={room} name={} usersMax={} category={} tradeMode={}",
                    on_one_line(&record.name),
                    record.max_users,
                    record.category,
                    record.trade_mode
                );
                Act::new(Target::Room(room), detail).labelled(&record.name)
            },
        );
    }
}
