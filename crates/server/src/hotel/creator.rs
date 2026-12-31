//! The creator tools: a menu in which whoever may see what boxes are set to looks after the wired of a room.
//!
//! What there is to see of the wired itself the room shows. The hotel knows who may do what with it, by which clocks it goes and
//! how somebody likes the menu, and it is the hotel that closes the room and opens it again.

use octane_game::{Command, WiredCommand};
use octane_net::ConnectionId;

use super::settings::Change;
use super::{Hotel, Moment};
use crate::account::Menu;
use crate::command::packet::alert;
use crate::effect::packet::follow;
use crate::room::RoomRecord;
use crate::session::Session;
use crate::wired::{Access, Masks, packet, place_of};

/// Opens the menu of whoever may see what is in it, and tells all others that they may not.
const OPEN: &str = "wired-tools/show";
const CLOSED: &str = "wired-tools/invalid";

/// Whoever holds this hears when wired is stopped in a room.
const HEARS_OF_ABUSE: &str = "acc_modtool_room_info";

/// What everybody in a room reads when its wired is stopped, and what staff do.
const STOPPED: &str = "Wired execution has been temporarily disabled in this room due to abuse detection. \
    It will resume in %minutes% minutes.";
const STOPPED_THERE: &str = "Room: %roomname%\nOwner: %owner%\nBanned for %minutes% minutes.";

/// Who may do what with the boxes in a room from now on, and by which clocks they go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regulations {
    /// Which room.
    pub room: i32,
    /// Who may do what.
    pub masks: Masks,
    /// The name of a place, or nothing for the clocks of the hotel.
    pub timezone: String,
}

impl Regulations {
    /// Has a room be so.
    pub(crate) fn hold_in(&self, record: &mut RoomRecord) {
        if record.id == self.room {
            record.wired = Some(self.masks);
            record.timezone.clone_from(&self.timezone);
        }
    }
}

impl Hotel {
    /// Has the client of somebody open the menu, if they may see what is in it.
    pub(super) fn open_creator_tools(&self, id: ConnectionId) {
        let may_look = self
            .wired_access(id)
            .is_some_and(|(access, _)| access.inspect);
        self.tell(id, follow(if may_look { OPEN } else { CLOSED }));
    }

    /// What somebody may do with the boxes in the room they are in, and whether it is theirs.
    pub(super) fn wired_access(&self, id: ConnectionId) -> Option<(Access, bool)> {
        let guest = self.guest(id)?;
        let stay = guest.stay()?;
        let record = &self.open.get(&stay.room)?.record;
        let rights = stay.standing.rights(record, &guest.account.rank);
        Some(self.house.wired.access(record, stay.standing, rights))
    }

    /// Whether somebody may set the boxes in the room they are in.
    pub(super) fn may_set_boxes(&self, id: ConnectionId) -> bool {
        self.wired_access(id)
            .is_some_and(|(access, _)| access.modify)
    }

    /// Tells somebody who may do what with the boxes in the room they are in.
    pub(super) fn show_wired_rules(&self, id: ConnectionId) {
        let (Some((access, is_owner)), Some((room, _))) =
            (self.wired_access(id), self.whereabouts(id))
        else {
            return;
        };
        if let Some(open) = self.open.get(&room) {
            let record = &open.record;
            let masks = self.house.wired.masks(record);
            let rules = packet::rules(room, masks, access, is_owner, &record.timezone);
            self.tell(id, rules);
        }
    }

    /// Somebody says who may do what with the boxes in their room, and by which clocks they go if those are to be others.
    pub(super) fn set_wired_rules(&self, id: ConnectionId, masks: Masks, timezone: Option<&str>) {
        let is_theirs = self.wired_access(id).is_some_and(|(_, is_owner)| is_owner);
        let room = self.whereabouts(id).map(|(room, _)| room);
        let Some(open) = room.and_then(|room| self.open.get(&room)) else {
            return;
        };
        if !is_theirs {
            return self.show_wired_rules(id);
        }
        let timezone = timezone.unwrap_or(&open.record.timezone);
        let rules = Regulations {
            room: open.record.id,
            masks: masks.chosen(),
            timezone: place_of(timezone).to_owned(),
        };
        let written = rules.clone();
        self.change_room(id, Change::Wired(rules), move |store| {
            store.set_wired_rules(written.room, written.masks, &written.timezone)
        });
    }

    /// It is written down who may do what with the boxes in a room. Everybody in it hears what they may do now.
    pub(super) fn wired_rules_changed(&mut self, rules: &Regulations) {
        for session in self.sessions.values_mut() {
            if let Some(guest) = session.guest() {
                guest.place.hold_to(rules);
            }
        }
        let Some(open) = self.open.get_mut(&rules.room) else {
            return;
        };
        rules.hold_in(&mut open.record);
        let zone = self.wired_zone(&rules.timezone);
        self.tell_room(rules.room, WiredCommand::KeepTime(zone).into());
        for there in self.people_in(rules.room) {
            self.entitle_anew(there);
            self.show_wired_rules(there);
        }
    }

    /// Lets the room somebody is in know what they may do there with its boxes.
    pub(super) fn entitle_anew(&self, id: ConnectionId) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let Some(stay) = guest.stay() else {
            return;
        };
        if let Some(open) = self.open.get(&stay.room) {
            let care = &self.house.wired;
            let pass = care.pass(&open.record, stay.standing, &guest.account);
            self.tell_room(stay.room, Command::Entitle(stay.visit, stay.rights, pass));
        }
    }

    /// Somebody has the room closed and opened again, with everything in it as it was when it opened if it `rolls_back`.
    /// Whoever sets its boxes may do the one, and only its owner the other.
    pub(super) fn reopen_room(&mut self, id: ConnectionId, rolls_back: bool) {
        let Some((access, is_owner)) = self.wired_access(id) else {
            return;
        };
        let may = if rolls_back { is_owner } else { access.modify };
        let Some((room, _)) = self.whereabouts(id).filter(|_| may) else {
            return;
        };
        if rolls_back {
            self.tell_room(room, WiredCommand::RollBack.into());
        }
        self.close_room(room, true);
    }

    /// Somebody likes the menu another way.
    pub(super) fn keep_menu(&mut self, id: ConnectionId, menu: &Menu, now: Moment) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let (user, was_testing) = (guest.account.id, guest.account.preferences.tries_rooms);
        let likes = &mut guest.account.preferences;
        likes.no_wired_whispers = menu.mutes_whispers;
        likes.wired_menu = menu.text();
        likes.tries_rooms = menu.tries_rooms;
        let (text, is_muted) = (likes.wired_menu.clone(), menu.mutes_whispers);
        self.desk.note(
            super::entrance::key(user),
            "how somebody likes the creator tools",
            move |store| store.keep_menu(user, &text, is_muted),
        );
        self.prick_ears(id);
        if was_testing != menu.tries_rooms {
            self.refresh_rights(id, now);
        }
    }

    /// Wired has been stopped in a room for so many minutes. Everybody there hears of it, and staff do wherever they are.
    pub(super) fn wired_stopped(&self, room: i32, minutes: u32) {
        let Some(record) = self.open.get(&room).map(|open| &open.record) else {
            return;
        };
        tracing::warn!(room, minutes, "its wired had too much to do and is stopped");
        let minutes = minutes.to_string();
        let text = self.texts.say("wired.abuse.room.alert", STOPPED);
        let text = text.replace("%minutes%", &minutes);
        self.tell_each(self.people_in(room), &alert(&text));
        let message = self
            .texts
            .say("wired.abuse.staff.message", STOPPED_THERE)
            .replace("%roomname%", &record.name)
            .replace("%owner%", &record.owner_name)
            .replace("%minutes%", &minutes);
        let title = self
            .texts
            .say("wired.abuse.staff.title", "Wired Abuse Detected");
        let link = self.texts.say("wired.abuse.staff.link", "Go to Room");
        self.tell_holders(
            HEARS_OF_ABUSE,
            &packet::stopped(room, &title, &message, &link),
        );
    }
}
