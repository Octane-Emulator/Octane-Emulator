//! What people have, and what they do with what is in their room.
//!
//! What stands in a room is the room's own. It says what has become of it by its [`Ledger`], which
//! is where the hotel hears of anything that is to be written down.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use polaris_game::furniture::Mount;
use polaris_game::furniture::packet as room_packet;
use polaris_game::furniture::placing::Refusal;
use polaris_game::{Command, Entry, Item, ItemId, Ledger, Placement, VisitId};
use polaris_net::ConnectionId;

use super::{Hotel, Message, Moment};
use crate::furniture::packet;
use crate::room::occupant::Occupant;
use crate::session::Session;
use crate::store::{Desk, StoreError};

/// The key at the desk for everything about furniture. It is one for all of it: a copy goes from
/// hand to hand and from room to room, and whoever looks it up next has to find it where it was last
/// put.
pub(super) const FURNITURE: u64 = u64::MAX;

/// Passes on to the hotel what becomes of the furniture in a room.
#[derive(Debug)]
pub(super) struct Books {
    room: i32,
    hotel: Sender<Message>,
}

impl Books {
    pub(super) const fn new(room: i32, hotel: Sender<Message>) -> Self {
        Self { room, hotel }
    }
}

impl Ledger for Books {
    fn enter(&self, entry: Entry) {
        let room = self.room;
        // The hotel closes after its rooms, and hears them out.
        drop(self.hotel.send(Message::Furniture { room, entry }));
    }
}

impl Hotel {
    /// Has somebody's inventory read.
    pub(super) fn read_inventory(&self, id: ConnectionId, user: i32, now: Moment) {
        let catalogue = Arc::clone(&self.catalogue);
        self.desk.ask(
            FURNITURE,
            move |store| Ok(catalogue.items(store.furniture_of(user)?, now.seconds())),
            move |items| Message::InventoryRead { id, items },
        );
    }

    /// Somebody's inventory has been read.
    pub(super) fn inventory_read(
        &mut self,
        id: ConnectionId,
        items: Result<Vec<Item>, StoreError>,
    ) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        match items {
            Ok(items) => {
                if guest.inventory.fill(items) {
                    self.show_inventory(id);
                }
            }
            Err(error) => {
                tracing::error!(user = guest.account.id, %error, "an inventory could not be read");
                guest.inventory.lose();
            }
        }
    }

    /// A client wants to know what somebody has.
    pub(super) fn list_inventory(&mut self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let user = guest.account.id;
        // It could not be read before, and may be now.
        if guest.inventory.is_to_be_read_again() {
            self.read_inventory(id, user, now);
        }
        self.show_inventory(id);
    }

    fn show_inventory(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let packets = session
            .guest()
            .and_then(|guest| guest.inventory.list())
            .map(|items| packet::inventory(&items, &self.catalogue));
        match packets {
            Some(Ok(packets)) => packets
                .into_iter()
                .for_each(|packet| session.send(Ok(packet))),
            Some(Err(error)) => session.send(Err(error)),
            None => {}
        }
    }

    /// Somebody puts something they have in the room they are in.
    pub(super) fn place(&mut self, id: ConnectionId, item: ItemId, at: Option<Placement>) {
        let inside = self.whereabouts(id);
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some((room, visit)) = inside else {
            if session.guest().is_some() {
                session.send(room_packet::refusal(Refusal::NoRights));
            }
            return;
        };
        let Some(at) = at else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let Some(sent) = guest.inventory.send(item, visit) else {
            return;
        };
        let fits = match at {
            Placement::Floor(..) => sent.definition.mount == Mount::Floor,
            Placement::Wall(_) => sent.definition.mount == Mount::Wall,
        };
        if fits {
            self.tell_room(room, Command::Place(visit, Box::new(sent), at));
        } else {
            guest.inventory.keep(item);
        }
    }

    /// Somebody does something in the room they are in.
    pub(super) fn act(&self, id: ConnectionId, command: impl FnOnce(VisitId) -> Command<Occupant>) {
        if let Some((room, visit)) = self.whereabouts(id) {
            self.tell_room(room, command(visit));
        }
    }

    /// Something has become of a copy in a room.
    pub(super) fn furniture(&mut self, room: i32, entry: Entry) {
        write_down(&self.desk, room, &entry);
        match entry {
            Entry::Placed(_, record) => {
                if let Some(session) = self.session_of(record.owner) {
                    session.send(packet::item_removed(record.id));
                    if let Some(guest) = session.guest() {
                        guest.inventory.remove(record.id);
                    }
                }
            }
            Entry::Refused(visit, item) => {
                // Whoever has left meanwhile has everything back already.
                if let Some(&(id, _)) = self.visits.get(&visit)
                    && let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest)
                {
                    guest.inventory.keep(item);
                }
            }
            Entry::Changed(_) => {}
            Entry::PickedUp(visit, item) => self.picked_up(visit, *item),
            Entry::Cleared(items) => self.given_back(items),
        }
    }

    /// A copy is out of a room, and back with its owner.
    fn picked_up(&mut self, visit: VisitId, item: Item) {
        let owner = item.owner.id;
        let taker = self.visits.get(&visit).map(|&(id, _)| id);
        let took_it_themselves = taker == self.connections.get(&owner).copied();
        let catalogue = Arc::clone(&self.catalogue);
        let Some(session) = self.session_of(owner) else {
            return;
        };

        session.send(packet::items_are_new([item.id].into_iter()));
        session.send(match catalogue.article(item.definition.id) {
            Some(article) if took_it_themselves => packet::item_changed(&item, article),
            _ => packet::out_of_date(),
        });
        if let Some(guest) = session.guest() {
            guest.inventory.add(item);
        }
    }

    /// Everything somebody had in a room is out of it, and back with them.
    fn given_back(&mut self, items: Vec<Item>) {
        let Some(owner) = items.first().map(|item| item.owner.id) else {
            return;
        };
        let Some(session) = self.session_of(owner) else {
            return;
        };
        session.send(packet::items_are_new(items.iter().map(|item| item.id)));
        session.send(packet::out_of_date());
        if let Some(guest) = session.guest() {
            for item in items {
                guest.inventory.add(item);
            }
        }
    }

    pub(super) fn session_of(&mut self, user: i32) -> Option<&mut Session> {
        let id = self.connections.get(&user)?;
        self.sessions.get_mut(id)
    }
}

/// Has the database take down what has become of a copy.
pub(super) fn write_down(desk: &Desk, room: i32, entry: &Entry) {
    match entry {
        Entry::Placed(_, record) | Entry::Changed(record) => {
            let record = record.clone();
            desk.note(FURNITURE, "where furniture is", move |store| {
                store.put(room, &record)
            });
        }
        Entry::PickedUp(_, item) => {
            let item = item.clone();
            desk.note(FURNITURE, "whose furniture is", move |store| {
                store.put_away(&item)
            });
        }
        Entry::Cleared(items) => {
            let items = items.clone();
            desk.note(FURNITURE, "whose furniture is", move |store| {
                items.iter().try_for_each(|item| store.put_away(item))
            });
        }
        Entry::Refused(..) => {}
    }
}
