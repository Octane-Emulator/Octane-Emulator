//! What a room is set to.

use octane_game::furniture::Owner;
use octane_game::room::Revision;
use octane_game::{Command, Rights};
use octane_net::ConnectionId;

use super::creator::Regulations;
use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::house::House;
use crate::room::packet::thickness;
use crate::room::settings::{Bylaws, Fault, Revised, SettingsForm, packet};
use crate::room::{RoomRecord, Standing, estate};
use crate::store::StoreError;

/// Something about a room that is different once it has been written down.
#[derive(Debug)]
pub enum Change {
    /// What it is listed under.
    Listing {
        /// Which room.
        room: i32,
        /// Under which category.
        category: i32,
        /// Who may trade in it.
        trade_mode: i32,
    },
    /// Everything its owner can set in its window.
    Settings(Box<Revised>),
    /// Who may do what with its wired boxes, and by which clocks they go.
    Wired(Regulations),
}

impl Hotel {
    /// Shows somebody how a room is set, which has been looked up, if they have rights in it.
    pub(super) fn show_settings(&self, id: ConnectionId, room: &RoomRecord, standing: Standing) {
        if self.has_rights_in(id, room, standing) {
            self.tell(id, packet::settings(room));
        }
    }

    /// Somebody sets a room, which has been looked up, like this.
    pub(super) fn set_room(
        &self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        form: &SettingsForm,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        if standing.rights(room, &account.rank) != Rights::Owner {
            return;
        }
        let bylaws = Bylaws {
            directory: &self.directory,
            reserved_tags: &self.house.reserved_tags,
            now: now.seconds(),
        };
        let revised = form.apply(room, account, bylaws, |text| self.cleaned(id, text));
        match revised {
            Ok(revised) => {
                if revised.has_to_choose {
                    tracing::info!(
                        user = account.id,
                        room = room.id,
                        category = form.category,
                        "wants a room under a category that is not theirs to choose"
                    );
                }
                // Only one there is can be somebody else's to choose.
                let mut categories = self.directory.categories.iter();
                if let Some(category) = categories
                    .find(|category| category.id == form.category)
                    .filter(|_| revised.has_to_choose)
                {
                    let about = [("%category%", category.caption.as_str())];
                    let text = "scripter.warning.roomsettings.category.permission";
                    self.report_forgery(id, text, &about, now);
                }
                let written = revised.room.clone();
                self.change_room(id, Change::Settings(Box::new(revised)), move |store| {
                    store.set_room(&written)
                });
            }
            Err(Fault::Forged) => {
                tracing::warn!(
                    user = account.id,
                    room = room.id,
                    "sets a room to what it cannot be"
                );
            }
            Err(Fault::Told(why, about)) => self.tell(id, packet::refused(room.id, why, &about)),
        }
    }

    /// Has a change to a room written down. Nobody hears of it before that: their clients ask at once
    /// what the room is like now, and are told what is written down.
    pub(super) fn change_room(
        &self,
        id: ConnectionId,
        change: Change,
        write: impl FnOnce(&dyn crate::store::Store) -> Result<(), StoreError> + Send + 'static,
    ) {
        let room = match &change {
            Change::Listing { room, .. } => *room,
            Change::Settings(revised) => revised.room.id,
            Change::Wired(rules) => rules.room,
        };
        self.desk
            .ask(key(room), write, move |written| Message::RoomChanged {
                id,
                change,
                written,
            });
    }

    /// A change to a room has been written down, if it could be.
    pub(super) fn room_changed(
        &mut self,
        id: ConnectionId,
        change: Change,
        written: Result<(), StoreError>,
        now: Moment,
    ) {
        if let Err(error) = written {
            tracing::error!(%error, "a room could not be changed");
            if matches!(change, Change::Wired(_)) {
                // The menu waits for what is so now.
                self.show_wired_rules(id);
            }
            return;
        }
        match change {
            Change::Wired(rules) => self.wired_rules_changed(&rules),
            Change::Listing {
                room,
                category,
                trade_mode,
            } => {
                self.reclassify(room, category, trade_mode);
                self.tell_each(self.people_in(room), &estate::packet::changed(room));
                self.tell(id, estate::packet::saved(room));
            }
            Change::Settings(revised) => {
                let room = &revised.room;
                let more_fit_in = self
                    .open
                    .get(&room.id)
                    .is_some_and(|open| open.record.max_users < room.max_users);
                self.revise(room);
                let people = self.people_in(room.id);
                for told in [
                    thickness(room),
                    packet::chat(room),
                    estate::packet::changed(room.id),
                ] {
                    self.tell_each(people.iter().copied(), &told);
                }
                self.tell(id, estate::packet::saved(room.id));
                if more_fit_in {
                    self.take_turn(room.id, now);
                }
                if revised.has_to_choose {
                    self.tell(id, packet::choose_category());
                }
            }
        }
    }

    /// Has a room be as it is set now, for those who are in it and those at its door.
    pub(super) fn revise(&mut self, room: &RoomRecord) {
        for session in self.sessions.values_mut() {
            if let Some(guest) = session.guest() {
                guest.place.revise(room);
            }
        }
        if self.revise_open(room) {
            let revision = Box::new(revision(room, &self.house));
            self.tell_room(room.id, Command::Revise(revision));
        }
    }
}

fn revision(room: &RoomRecord, house: &House) -> Revision {
    Revision {
        owner: Owner {
            id: room.owner_id,
            name: room.owner_name.as_str().into(),
        },
        name: room.name.clone(),
        allows_walkthrough: room.allows_walkthrough,
        allows_underpass: room.allows_underpass,
        leave_by_door: house.lets_out_by_door(room),
        idling: house.idling_in(room),
        hearing_distance: room.chat.distance,
        welcomes_pets: room.allows_pets,
        silences_pets: room.silences_pets,
    }
}
