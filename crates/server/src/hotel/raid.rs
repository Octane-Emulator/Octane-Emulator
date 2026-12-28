//! Keeping raids out of rooms, for the hotel. See [`raid`](crate::raid).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use polaris_game::Rights;
use polaris_game::room::packet::hotel_view;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::command::packet::kicked;
use crate::raid::{Fate, Guard, Look, Saved, Summary, Trigger, Visitor, Watch, Wish, packet};
use crate::room::packet::{Refusal, refused};
use crate::room::regime::UNKICKABLE;
use crate::room::{RoomRecord, Standing};
use crate::session::{RaidRequest, Session};

/// The watch over a room.
#[derive(Debug, Default)]
struct Post {
    watch: Watch,
    /// The number of the raid there is, once the database has given it one.
    raid: Arc<AtomicI32>,
}

/// The watch over all rooms somebody has come to.
#[derive(Debug, Default)]
pub(super) struct Raids(HashMap<i32, Post>);

impl Hotel {
    /// A client asks something about it.
    pub(super) fn attend_raid(&mut self, id: ConnectionId, asked: &RaidRequest, now: Moment) {
        match *asked {
            RaidRequest::Look(room) => self.show_protection(id, room, now),
            RaidRequest::Protect(room, wish, is_meant) => {
                self.protect_room(id, room, wish, is_meant, now);
            }
        }
    }

    /// Whether a room is somebody's who is in it, if they are.
    fn runs_here(&self, id: ConnectionId, room: i32) -> Option<bool> {
        let stay = self.guest(id)?.stay()?;
        (stay.room == room).then_some(stay.rights == Rights::Owner)
    }

    fn show_protection(&mut self, id: ConnectionId, room: i32, now: Moment) {
        if !self.house.raids.is_on {
            return;
        }
        match self.runs_here(id, room) {
            Some(true) => {
                let look = self.look_at_protection(room, now);
                self.tell(id, packet::protection(room, &look));
            }
            Some(false) => self.tell(id, packet::may_protect(room, false)),
            None => {}
        }
    }

    fn look_at_protection(&mut self, room: i32, now: Moment) -> Look {
        let care = self.house.raids;
        let post = self.raids.0.entry(room).or_default();
        let (look, ended) = post.watch.look(now.millis, &care);
        self.raid_ended(room, ended);
        look
    }

    fn protect_room(
        &mut self,
        id: ConnectionId,
        room: i32,
        wish: Wish,
        is_meant: bool,
        now: Moment,
    ) {
        let runs = self.runs_here(id, room);
        let is_protected = self
            .raids
            .0
            .get(&room)
            .is_some_and(|post| post.watch.guard.is_on);
        let guard = wish.granted();
        let refused = if !self.house.raids.is_on {
            Some(Saved::Off)
        } else if runs.is_none() {
            Some(Saved::Elsewhere)
        } else if runs == Some(false) {
            Some(Saved::NotTheirs)
        } else if guard.is_none() {
            Some(Saved::Invalid)
        } else if wish.guard.is_on && !is_protected && !is_meant {
            Some(Saved::Unconfirmed)
        } else {
            None
        };
        if let (None, Some(guard)) = (refused, guard) {
            self.ask_then(
                key(room),
                move |store| store.protect(room, &guard, now.seconds()),
                move |hotel, kept, now| {
                    let what = match kept {
                        Ok(()) => {
                            hotel.raids.0.entry(room).or_default().watch.guard = guard;
                            Saved::Done
                        }
                        Err(error) => {
                            tracing::error!(room, %error, "it is not protected like that");
                            Saved::Failed
                        }
                    };
                    let look = hotel.look_at_protection(room, now);
                    hotel.tell(id, packet::saved(room, what, &look));
                },
            );
            return;
        }
        let look = if runs == Some(true) {
            self.look_at_protection(room, now)
        } else {
            Look::default()
        };
        self.tell(
            id,
            packet::saved(room, refused.unwrap_or(Saved::Invalid), &look),
        );
    }

    /// Puts a watch over a room, which goes by what it knows itself from then on.
    fn watch_over(&mut self, room: i32, guard: Option<(Guard, i32)>) {
        if let Some((guard, last_raid)) = guard {
            self.raids.0.entry(room).or_insert_with(|| Post {
                watch: Watch::new(guard, last_raid),
                raid: Arc::default(),
            });
        }
    }

    /// Whether somebody at the door of a room may come in, as far as raids are concerned. If not, they are told.
    pub(super) fn is_no_raider(
        &mut self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        guard: Option<(Guard, i32)>,
        now: Moment,
    ) -> bool {
        self.watch_over(room.id, guard);
        let care = self.house.raids;
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return false;
        };
        guest.is_first_visit = guest.been_in.insert(room.id);
        let is_first = guest.is_first_visit;
        if !care.is_on {
            return true;
        }
        let Some(visitor) = self.visitor(id, (room, standing), now) else {
            return false;
        };
        let mut post = self.raids.0.remove(&room.id).unwrap_or_default();
        let inside = |user| self.visitor_in(room, user, now);
        let upshot = post
            .watch
            .enter((visitor, is_first), inside, now.millis, &care);
        self.raids.0.insert(room.id, post);
        self.raid_ended(room.id, upshot.ended);
        self.raid_began(room, upshot.began, now);
        let bans = self.protection_of(room.id).bans;
        match upshot.fate {
            Fate::Admitted => {}
            Fate::KeptOut => self.tell(id, refused(Refusal::Raided)),
            Fate::ShownOut if bans => {
                self.ban_raider(room.id, visitor.user, now);
                self.tell(id, refused(Refusal::Banned));
            }
            Fate::ShownOut => {
                self.tell(id, kicked());
                self.tell(id, hotel_view());
            }
        }
        for user in upshot.shown_out {
            self.show_raider_out(room.id, user, now);
        }
        upshot.fate == Fate::Admitted
    }

    /// Whether what somebody says in a room is not to be heard, because they have been shown out for it.
    pub(super) fn raids_with_words(&mut self, id: ConnectionId, now: Moment) -> bool {
        let care = self.house.raids;
        if !care.is_on {
            return false;
        }
        let stay = self.guest(id).and_then(|guest| guest.stay());
        let Some((room, standing)) = stay.map(|stay| (stay.room, stay.standing)) else {
            return false;
        };
        let Some(record) = self.open.get(&room).map(|open| open.record.clone()) else {
            return false;
        };
        let speaker = self.visitor(id, (&record, standing), now);
        let (Some(speaker), Some(mut post)) = (speaker, self.raids.0.remove(&room)) else {
            return false;
        };
        let inside = |user| self.visitor_in(&record, user, now);
        let upshot = post.watch.say(speaker, inside, now.millis, &care);
        self.raids.0.insert(room, post);
        self.raid_ended(room, upshot.ended);
        self.raid_began(&record, upshot.began, now);
        for &user in &upshot.shown_out {
            self.show_raider_out(room, user, now);
        }
        upshot.shown_out.contains(&speaker.user)
    }

    /// A room has closed, and nobody watches over it any more.
    pub(super) fn watch_no_longer(&mut self, room: i32, now: Moment) {
        if let Some(post) = self.raids.0.remove(&room)
            && let Some(summary) = post.watch.close(now.millis)
        {
            self.write_down_end(room, post.raid, summary);
        }
    }

    fn protection_of(&self, room: i32) -> Guard {
        let post = self.raids.0.get(&room);
        post.map(|post| post.watch.guard).unwrap_or_default()
    }

    fn visitor(
        &self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        now: Moment,
    ) -> Option<Visitor> {
        let account = &self.guest(id)?.account;
        let is_trusted = account.rank.holds(UNKICKABLE)
            || standing.is_friend
            || standing.rights(room, &account.rank) != Rights::None;
        Some(Visitor {
            user: account.id,
            is_trusted,
            age: now.seconds().saturating_sub(account.joined),
        })
    }

    fn visitor_in(&self, room: &RoomRecord, user: i32, now: Moment) -> Option<Visitor> {
        let id = self.user_in(room.id, user)?;
        let standing = self.guest(id)?.stay()?.standing;
        self.visitor(id, (room, standing), now)
    }

    fn show_raider_out(&mut self, room: i32, user: i32, now: Moment) {
        if self.protection_of(room).bans {
            let until = self.ban_raider(room, user, now);
            self.banned_from_room(room, user, until);
        } else if let Some(id) = self.user_in(room, user) {
            self.tell(id, kicked());
            self.step_out(id);
            self.tell(id, hotel_view());
        }
    }

    /// Bans somebody from a room for as long as its owner has set, and says until when.
    fn ban_raider(&mut self, room: i32, user: i32, now: Moment) -> i64 {
        let lasts = self.protection_of(room).bans_for;
        let until = now.seconds().saturating_add(lasts.into());
        self.desk
            .note(key(room), "a ban from a room", move |store| {
                store.ban_from(room, user, until)
            });
        self.amendment(room, user, |of| of.banned_until = Some(until));
        until
    }

    fn raid_began(&mut self, room: &RoomRecord, by: Option<Trigger>, now: Moment) {
        let (Some(by), Some(post)) = (by, self.raids.0.get_mut(&room.id)) else {
            return;
        };
        let (guard, look) = (
            post.watch.guard,
            post.watch.shown(now.millis, &self.house.raids),
        );
        post.raid = Arc::default();
        let (number, id) = (Arc::clone(&post.raid), room.id);
        self.desk.note(key(id), "a raid", move |store| {
            let raid = store.raid_begins(id, &guard, by, now.seconds())?;
            number.store(raid, Ordering::Relaxed);
            Ok(())
        });
        tracing::info!(
            room = id,
            by = by.name(),
            is_protected = guard.is_on,
            "it is raided"
        );
        let Some(&owner) = self.connections.get(&room.owner_id) else {
            return;
        };
        self.tell(owner, packet::alarm(id, &room.name, guard.is_on));
        if self.runs_here(owner, id).is_some() {
            self.tell(owner, packet::protection(id, &look));
        }
    }

    fn raid_ended(&self, room: i32, summary: Option<Summary>) {
        if let (Some(summary), Some(post)) = (summary, self.raids.0.get(&room)) {
            self.write_down_end(room, Arc::clone(&post.raid), summary);
        }
    }

    /// What belongs to one room is written down in order, so the raid has its number by then.
    fn write_down_end(&self, room: i32, raid: Arc<AtomicI32>, summary: Summary) {
        self.desk
            .note(key(room), "the end of a raid", move |store| {
                match raid.load(Ordering::Relaxed) {
                    0 => Ok(()),
                    raid => store.raid_ends(raid, &summary),
                }
            });
    }
}
