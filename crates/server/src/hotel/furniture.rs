//! The furniture people have, and what they do with what is in their room.

use std::sync::Arc;

use polaris_game::furniture::packet as room_packet;
use polaris_game::furniture::placing::Refusal;
use polaris_game::furniture::{Mount, Nature};
use polaris_game::{Command, Dimming, Entry, Item, ItemId, Placement, Rights, VisitId};
use polaris_net::ConnectionId;

use super::{Hotel, Moment};
use crate::furniture::packet;
use crate::room::occupant::Occupant;
use crate::session::{FurnitureRequest, Session};

impl Hotel {
    /// A client wants to know what furniture somebody has.
    pub(super) fn list_furniture(&mut self, id: ConnectionId, now: Moment) {
        self.read_belongings_again(id, now);
        self.show_furniture(id);
    }

    pub(super) fn show_furniture(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let packets = session
            .guest()
            .and_then(|guest| guest.furniture.list())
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
        let kept = guest.furniture.get(item);
        if kept.is_some_and(|item| item.definition.kind.nature == Nature::Note) {
            // The client asks for that in another way.
            return;
        }
        let Some(sent) = guest.furniture.send(item, visit) else {
            return;
        };
        let fits = match at {
            Placement::Floor(..) => sent.definition.mount == Mount::Floor,
            Placement::Wall(_) => sent.definition.mount == Mount::Wall,
        };
        if fits {
            self.tell_room(room, Command::Place(visit, Box::new(sent), at));
        } else {
            guest.furniture.keep(item);
        }
    }

    /// Somebody does something in the room they are in.
    pub(super) fn act(&self, id: ConnectionId, command: impl FnOnce(VisitId) -> Command<Occupant>) {
        if let Some((room, visit)) = self.whereabouts(id) {
            self.tell_room(room, command(visit));
        }
    }

    /// A client asks something of a piece of furniture other than to use it.
    pub(super) fn with_furniture(
        &mut self,
        id: ConnectionId,
        request: FurnitureRequest,
        now: Moment,
    ) {
        match request {
            FurnitureRequest::Handle(item, how) => {
                self.act(id, |visit| Command::Handle(visit, item, how));
            }
            FurnitureRequest::Relink(one, other) => {
                self.act(id, |visit| Command::Relink(visit, one, other));
            }
            FurnitureRequest::Dim(dimming) => self.dim(id, dimming, now),
            request => self.with_note(id, request, now),
        }
    }

    /// Somebody does something with the dimmer of the room they are in.
    pub(super) fn dim(&self, id: ConnectionId, dimming: Dimming, now: Moment) {
        let Dimming::Set(light, _) = &dimming else {
            self.act(id, |visit| Command::Dim(visit, dimming));
            return;
        };
        let Some((guest, stay)) = self
            .guest(id)
            .and_then(|guest| Some((guest, guest.stay()?)))
        else {
            return;
        };
        // Only whoever may set it is held to what they ask.
        let may_set = self.open.get(&stay.room).is_some_and(|open| {
            let rights = stay.standing.rights(&open.record, &guest.account.rank);
            rights != Rights::None
        });
        if !may_set {
            return;
        }
        match light.fault(self.house.lights_in_any_colour) {
            Some(fault) => self.report_words(id, fault, now),
            None => self.act(id, |visit| Command::Dim(visit, dimming)),
        }
    }

    /// Something has become of a copy in a room.
    pub(super) fn furniture_entered(&mut self, entry: Entry) {
        match entry {
            Entry::Placed(_, record) => {
                if let Some(session) = self.session_of(record.owner) {
                    let known = session.guest().and_then(|guest| {
                        let shown = guest.furniture.get(record.id).map(Item::shown_id);
                        guest.furniture.remove(record.id);
                        shown
                    });
                    session.send(packet::item_removed(
                        known.unwrap_or_else(|| record.id.get()),
                    ));
                }
            }
            Entry::Refused(visit, item) => {
                // Whoever has left meanwhile has everything back already.
                if let Some(id) = self.visits.get(&visit).map(|visit| visit.id)
                    && let Some(guest) = self.guest_mut(id)
                {
                    guest.furniture.keep(item);
                }
            }
            Entry::Changed(_)
            | Entry::Awake(..)
            | Entry::Met(..)
            | Entry::Wired(..)
            | Entry::Lit(_)
            | Entry::Boarded(..)
            | Entry::Hopped(..)
            | Entry::Discarded(_)
            | Entry::TouchedPole(_)
            | Entry::Departed(_)
            | Entry::Relinked(..)
            | Entry::Bot(_)
            | Entry::Pet(_) => {}
            Entry::Unwrapped(gift) => self.unwrap(&gift),
            Entry::GivenUp(_, item) => self.given_up(*item),
            Entry::PickedUp(visit, item) => self.picked_up(visit, *item),
            Entry::Cleared(items) => self.given_back(items),
        }
    }

    /// A copy is out of a room, and back with its owner.
    fn picked_up(&mut self, visit: VisitId, item: Item) {
        let owner = item.owner.id;
        let taker = self.visits.get(&visit).map(|visit| visit.id);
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
            guest.furniture.add(item);
        }
    }

    /// Everything somebody had in a room is out of it, and back with them.
    pub(super) fn given_back(&mut self, items: Vec<Item>) {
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
                guest.furniture.add(item);
            }
        }
    }

    pub(super) fn session_of(&mut self, user: i32) -> Option<&mut Session> {
        let id = self.connections.get(&user)?;
        self.sessions.get_mut(id)
    }
}
