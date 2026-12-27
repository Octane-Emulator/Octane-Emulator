//! What goes on before the door of a room: ringing its bell, and waiting in line while it is full.
//!
//! Whoever does either is at the front of the hotel, and [`waits_at`](crate::session::Guest::waits_at)
//! says for which room.

use std::time::Duration;

use polaris_game::Rights;
use polaris_game::room::packet::hotel_view;
use polaris_net::ConnectionId;

use super::rooms::{INVITED_FOR, Lookup};
use super::{Hotel, Moment};
use crate::command::packet::forward;
use crate::room::line::{Aim, Hall};
use crate::room::{RoomRecord, packet};
use crate::session::{DoorRequest, Invitation, Place};

/// How long after a place was held it is looked whether somebody came for it.
const GRACE: Duration = Duration::from_millis(100);

impl Hotel {
    /// A client asks something at the door of a room.
    pub(super) fn at_door(&mut self, id: ConnectionId, request: DoorRequest, now: Moment) {
        match request {
            DoorRequest::Answer { name, opens } => self.answer_bell(id, &name, opens, now),
            DoorRequest::SwitchLine(aim) => self.switch_line(id, aim, now),
        }
    }

    /// Somebody rings the bell of a room. Whoever has rights there hears it, if there is anybody.
    pub(super) fn ring(&mut self, id: ConnectionId, room: i32) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (user, name) = (guest.account.id, guest.account.name.clone());
        let doorkeepers = self.doorkeepers(room);
        if doorkeepers.is_empty() {
            self.tell(id, packet::nobody_answered(room));
            self.tell(id, hotel_view());
            return;
        }
        self.tell_each(doorkeepers, &packet::rings(&name));
        self.tell(id, packet::rings(""));
        if let Some(guest) = self.guest_mut(id) {
            guest.waits_at = Some(room);
        }
        if let Some(open) = self.open.get_mut(&room)
            && !open.ringers.contains(&user)
        {
            open.ringers.push(user);
        }
    }

    /// Those in a room who may answer its bell.
    fn doorkeepers(&self, room: i32) -> Vec<ConnectionId> {
        let mut people = self.people_in(room);
        people.retain(|&id| {
            let stay = self.guest(id).and_then(|guest| guest.stay());
            stay.is_some_and(|stay| stay.rights != Rights::None)
        });
        people
    }

    /// Those who have rung are turned away once there is nobody left in the room who may let them in.
    pub(super) fn watch_bell(&mut self, room: i32) {
        let has_ringers = self
            .open
            .get(&room)
            .is_some_and(|open| !open.ringers.is_empty());
        if !has_ringers || !self.doorkeepers(room).is_empty() {
            return;
        }
        let ringers = self.open.get_mut(&room).map(|open| &mut open.ringers);
        for user in ringers.map(std::mem::take).unwrap_or_default() {
            let Some(&id) = self.connections.get(&user) else {
                continue;
            };
            if let Some(guest) = self.guest_mut(id)
                && guest.waits_at == Some(room)
            {
                guest.waits_at = None;
                self.tell(id, packet::nobody_answered(room));
            }
        }
    }

    /// Somebody no longer waits for a room's bell to be answered, if they did, which everybody in it hears.
    pub(super) fn leave_bell(&mut self, id: ConnectionId, room: i32) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (user, name) = (guest.account.id, guest.account.name.clone());
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        open.ringers.retain(|&other| other != user);
        self.tell_each(self.people_in(room), &packet::doorbell_done(room, &name));
    }

    /// Somebody in a room answers its bell.
    fn answer_bell(&mut self, id: ConnectionId, name: &str, opens: bool, now: Moment) {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        let Some(room) = stay
            .filter(|stay| stay.rights != Rights::None)
            .map(|stay| stay.room)
        else {
            return;
        };
        let ringer = self.person(name).filter(|&ringer| {
            let guest = self.guest(ringer);
            guest.is_some_and(|guest| guest.waits_at == Some(room))
        });
        let Some(ringer) = ringer else {
            return;
        };
        self.leave_bell(ringer, room);
        let Some(guest) = self.guest_mut(ringer) else {
            return;
        };
        guest.waits_at = None;
        let user = guest.account.id;
        if !opens {
            self.tell(ringer, packet::nobody_answered(room));
            self.tell(ringer, hotel_view());
            if self.lines.leave(room, user) {
                self.tell_line(room, now);
            }
            return;
        }
        guest.invitation = now
            .instant
            .checked_add(INVITED_FOR)
            .map(|until| Invitation {
                room,
                until,
                is_by_bell: true,
            });
        self.next_lookup = self.next_lookup.wrapping_add(1);
        let number = self.next_lookup;
        if let Some(guest) = self.guest_mut(ringer) {
            guest.place = Place::OnTheWay { lookup: number };
        }
        self.tell(ringer, packet::doorbell_done(room, ""));
        let lookup = Lookup::Visit {
            number,
            password: String::new(),
        };
        self.look_up(ringer, room, lookup, now);
    }

    /// Somebody who stands at the door of a room no longer waits for another. They stay in line there.
    pub(super) fn wait_no_longer_elsewhere(&mut self, id: ConnectionId, room: i32) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        if let Some(other) = guest.waits_at.filter(|&other| other != room) {
            self.leave_bell(id, other);
            if !self.lines.is_waiting(other, user)
                && let Some(guest) = self.guest_mut(id)
            {
                guest.waits_at = None;
            }
        }
    }

    /// Somebody is let into a room, and waits for no other any more.
    pub(super) fn wait_no_longer(&mut self, id: ConnectionId, room: i32, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        if let Some(waited_at) = guest.waits_at.take() {
            self.leave_bell(id, waited_at);
        }
        for line in self.lines.leave_all(user, room) {
            self.tell_line(line, now);
            self.take_turn(line, now);
        }
    }

    /// Somebody goes back to the front of the hotel for good, and gives up whatever they waited for.
    pub(super) fn give_up_waiting(&mut self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let Some(room) = guest.waits_at.take() else {
            return;
        };
        self.leave_bell(id, room);
        if self.lines.leave(room, user) {
            self.tell_line(room, now);
        }
        self.tell(id, hotel_view());
    }

    /// Whether there is a place in a room for somebody, or they need none. Otherwise they are at the front of
    /// the hotel, in line for it.
    pub(super) fn finds_place(
        &mut self,
        id: ConnectionId,
        room: &RoomRecord,
        squeezes_in: bool,
        now: Moment,
    ) -> bool {
        let Some(guest) = self.guest(id) else {
            return false;
        };
        let user = guest.account.id;
        // It may have been changed since it was looked up.
        let hall = self.hall(room.id).unwrap_or(Hall {
            room: room.id,
            crowd: 0,
            max_users: room.max_users,
        });
        if squeezes_in || self.lines.has_place(hall, user, now.instant) {
            return true;
        }
        self.lines.join(room.id, user, Aim::Visit);
        if let Some(guest) = self.guest_mut(id) {
            guest.place = Place::Front;
            guest.waits_at = Some(room.id);
        }
        self.tell_line(room.id, now);
        self.tell(id, hotel_view());
        false
    }

    fn hall(&self, room: i32) -> Option<Hall> {
        let open = self.open.get(&room)?;
        Some(Hall {
            room,
            crowd: self.crowd(room),
            max_users: open.record.max_users,
        })
    }

    /// Somebody in line would rather watch, or go in after all.
    fn switch_line(&mut self, id: ConnectionId, aim: Aim, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        if let Some(room) = guest.waits_at
            && self.lines.switch(room, user, aim)
        {
            self.tell_line(room, now);
        }
    }

    /// Tells everybody in a line where in it they are.
    fn tell_line(&self, room: i32, now: Moment) {
        let positions = self.lines.positions(room, |user| {
            let guest = self.guest(*self.connections.get(&user)?)?;
            Some(guest.account.is_in_club(now.seconds()))
        });
        for position in positions {
            if let Some(&id) = self.connections.get(&position.user) {
                self.tell(id, packet::in_line(room, position));
            }
        }
    }

    /// There may be a place in a room: whoever is first in line is sent there.
    pub(super) fn take_turn(&mut self, room: i32, now: Moment) {
        let is_closing = self
            .open
            .get(&room)
            .is_some_and(|open| open.closing.is_some());
        if is_closing {
            return;
        }
        // One that nobody is in has a place, however few fit in.
        let hall = self.hall(room).unwrap_or(Hall {
            room,
            crowd: 0,
            max_users: 1,
        });
        let connections = &self.connections;
        let is_here = |user| connections.contains_key(&user);
        let Ok(next) = self.lines.next(hall, now.instant, is_here) else {
            return;
        };
        if let Some((user, aim)) = next
            && let Some(&id) = self.connections.get(&user)
        {
            if let Some(guest) = self.guest_mut(id) {
                guest.waits_at = None;
                // They come right back.
                guest.last_asked = None;
            }
            if aim == Aim::Watch {
                self.tell(id, packet::no_longer_watches(room));
            }
            self.tell(id, forward(room));
            self.look_after_place(room, now);
        }
        self.tell_line(room, now);
    }

    /// Has it looked, once a place is held for nobody any more, whether it is still free.
    pub(super) fn look_after_place(&mut self, room: i32, now: Moment) {
        let after = self.house.holds_places_for.saturating_add(GRACE);
        if let Some(at) = now.instant.checked_add(after) {
            self.turns.push_back((at, room));
        }
    }

    /// The places held for those who never came go to the next.
    pub(super) fn take_turns(&mut self, now: Moment) {
        while let Some(&(at, room)) = self.turns.front()
            && at <= now.instant
        {
            self.turns.pop_front();
            self.take_turn(room, now);
        }
    }

    /// A room is gone, and the line before it.
    pub(super) fn end_line(&mut self, room: i32) {
        for user in self.lines.end(room) {
            if let Some(&id) = self.connections.get(&user)
                && let Some(guest) = self.guest_mut(id)
                && guest.waits_at == Some(room)
            {
                guest.waits_at = None;
            }
        }
    }
}
