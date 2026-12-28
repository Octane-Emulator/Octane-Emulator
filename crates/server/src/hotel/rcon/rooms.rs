//! What is done with rooms because a website asks for it, and the calls for help it passes on.

use super::super::entrance::key;
use super::super::moderation::WATCH;
use super::super::tickets::file;
use super::super::{Hotel, Moment};
use super::is_somebody;
use crate::moderation::{Kind, Ticket};
use crate::rcon::order::Report;
use crate::rcon::{Outcome, Reply, Waiting};

impl Hotel {
    /// Brings somebody to a room, whose door lets them in.
    pub(super) fn bring_to(&self, by: Waiting, user: i32, room: i32) {
        if self.here(user).is_none() {
            return by.tell(Reply::new(Outcome::NoUser, ""));
        }
        let is_gone = self.deleted.contains(&room);
        let no_room = || Reply::new(Outcome::NoRoom, "");
        self.ask_for_site(
            by,
            (key(user), no_room()),
            move |store| {
                let name = if is_gone {
                    None
                } else {
                    store.room_name(room)?
                };
                Ok(name.map(drop).ok_or_else(no_room))
            },
            move |hotel, (), now| {
                if let Some(id) = hotel.here(user) {
                    hotel.send_to(id, room, now);
                }
                Reply::done()
            },
        );
    }

    pub(super) fn give_rights_for(&self, by: Waiting, user: i32, room: i32) {
        let is_here = self.here(user).is_some();
        let is_gone = self.deleted.contains(&room);
        let open = self.open.get(&room);
        // The room hears of it by the name the owner knows them by, who has to be in the hotel.
        let owner = open.map(|open| open.record.owner_id);
        let owner = owner.filter(|&owner| self.here(owner).is_some());
        self.ask_for_site(
            by,
            (key(room), Reply::no_room()),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                let whose = if is_gone { None } else { store.owner_of(room)? };
                let Some(whose) = whose else {
                    return Ok(Err(Reply::no_room()));
                };
                if whose == user {
                    return Ok(Err(Reply::refused("user owns the room")));
                }
                let holders = store.right_holders(room)?;
                if holders.iter().any(|&(holder, _)| holder == user) {
                    return Ok(Err(Reply::refused("user already has rights")));
                }
                store.give_rights(room, user)?;
                let name = owner.map(|owner| store.friend(owner, user)).transpose()?;
                Ok(Ok(name.flatten()))
            },
            move |hotel, name, now| {
                hotel.rights_given(room, user, name, now);
                Reply::done_to(is_here)
            },
        );
    }

    /// Has a room be somebody else's. Everybody in it is shown out, and it is another room when it opens again.
    pub(super) fn hand_over_for(&self, by: Waiting, room: i32, user: i32) {
        let is_gone = self.deleted.contains(&room);
        self.ask_for_site(
            by,
            (key(room), Reply::failed()),
            move |store| {
                let Some(owner) = store.subject(user)? else {
                    return Ok(Err(Reply::nobody()));
                };
                let before = if is_gone { None } else { store.owner_of(room)? };
                let Some(before) = before else {
                    return Ok(Err(Reply::no_room()));
                };
                store.hand_over_room(room, user, &owner.name)?;
                Ok(Ok((before, owner.name)))
            },
            move |hotel, (before, name), now| {
                if let Some(open) = hotel.open.get_mut(&room) {
                    open.record.owner_id = user;
                    open.record.owner_name = name;
                }
                for owner in [before, user] {
                    hotel.look_at_networks_again(owner);
                }
                hotel.has_changed_hands(room, now);
                hotel.close_room(room, false);
                Reply::new(Outcome::Done, "updated room owner")
            },
        );
    }

    /// Passes on that somebody calls for help. They are asked nothing, and hear nothing of it until it is seen to.
    pub(super) fn report_for(&self, by: Waiting, report: Report, now: Moment) {
        let Report {
            sender,
            reported,
            room,
            text,
        } = report;
        let is_gone = self.deleted.contains(&room);
        let mut ticket = Ticket::new(Kind::NORMAL, sender, reported, now.seconds());
        ticket.room = room;
        ticket.text = text;
        self.ask_for_site(
            by,
            (WATCH, Reply::failed()),
            move |store| {
                if !is_somebody(store, ticket.sender.0) || !is_somebody(store, ticket.reported.0) {
                    return Ok(Err(Reply::nobody()));
                }
                if room > 0 && (is_gone || store.owner_of(room)?.is_none()) {
                    return Ok(Err(Reply::no_room()));
                }
                Ok(Ok(file(store, ticket)))
            },
            |hotel, ticket, now| {
                hotel.tell_watch(&ticket, now);
                hotel.watch.tickets.insert(ticket.id, ticket);
                Reply::done()
            },
        );
    }
}
