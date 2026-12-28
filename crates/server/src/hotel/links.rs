//! Links: where what goes through one comes out, and who has them on which network.
//!
//! Whatever is written down about them is asked for and written under one key with where furniture is, so that nobody
//! hears of a Link that has been taken away since.

use std::collections::{BTreeSet, HashMap};

use polaris_game::furniture::Nature;
use polaris_game::{
    Delivery, Item, ItemId, LinkStanding, LinkWish, Shipment, VisitId, WiredCommand,
};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message};
use crate::link::{self, Answer, Code, Granted, Networks, Operation, Wisher};
use crate::store::StoreError;

/// What the hotel knows of Links.
#[derive(Debug, Default)]
pub(super) struct Switchboard {
    /// The networks and Links of people, by their numbers.
    networks: HashMap<i32, Networks>,
    /// Which Link the window was last opened for that people have, and in which room. Nobody says when they close it.
    windows: HashMap<i32, (i32, ItemId)>,
}

/// Somebody who wants something with a Link.
#[derive(Debug, Clone, Copy)]
pub struct LinkAsker {
    /// Their connection.
    id: ConnectionId,
    /// Who they are.
    user: i32,
    /// The room they were in.
    room: i32,
    /// The Link.
    link: ItemId,
}

impl Hotel {
    /// Somebody wants something with a Link in the room they are in, who may have it or not.
    pub(super) fn link_wished(
        &mut self,
        room: i32,
        visit: VisitId,
        link: ItemId,
        wish: LinkWish,
        standing: LinkStanding,
    ) {
        let id = self.visits.get(&visit).map(|visit| visit.id);
        let guest = id.and_then(|id| Some((id, self.guest(id)?)));
        let Some((id, user)) = guest.map(|(id, guest)| (id, guest.account.id)) else {
            return;
        };
        let why = match standing {
            LinkStanding::Theirs => None,
            LinkStanding::NotTheirs => Some(Code::NotTheirs),
            LinkStanding::Gone => Some(Code::Gone),
        };
        if let Some(why) = why {
            // Whoever only wants to look is told nothing.
            if let Some(what) = Operation::of(&wish) {
                self.tell(id, link::refused(room, link, what, why));
            }
            return;
        }
        if wish == LinkWish::Show {
            self.switchboard.windows.insert(user, (room, link));
        }
        let by = Wisher {
            user,
            room,
            link,
            most: self.house.wired.networks,
        };
        let asker = LinkAsker {
            id,
            user,
            room,
            link,
        };
        self.desk.ask(
            MOVABLES,
            move |store| Ok(Box::new(link::grant(store, by, &wish))),
            move |granted| Message::WishGranted(asker, granted),
        );
    }

    /// What somebody wanted with a Link has been seen to.
    pub(super) fn wish_granted(
        &mut self,
        by: LinkAsker,
        granted: Result<Box<Granted>, StoreError>,
    ) {
        let LinkAsker {
            id,
            user,
            room,
            link,
        } = by;
        let Ok(granted) = granted else {
            return;
        };
        let Granted { answer, networks } = *granted;
        if let Some(networks) = networks {
            self.know_networks(user, networks);
        }
        // They may have gone, and somebody else be on their connection.
        if self.guest(id).is_none_or(|guest| guest.account.id != user) {
            return;
        }
        self.tell(id, link::answered(room, link, &answer));
        if let Answer::Done {
            dissolved: Some(network),
            ..
        } = answer
            && let Some(&(room, open)) = self.switchboard.windows.get(&user)
            && open != link
        {
            self.tell(id, link::dissolved(room, open, network));
        }
    }

    /// The networks and Links of somebody are these. Every room they have a Link in, or had, hears which of those there
    /// anything hears.
    pub(super) fn know_networks(&mut self, user: i32, networks: Networks) {
        let mut rooms: BTreeSet<i32> = networks.rooms().into_iter().collect();
        if let Some(before) = self.switchboard.networks.get(&user) {
            if *before == networks {
                return;
            }
            rooms.extend(before.rooms());
        }
        for room in rooms {
            self.tell_room(
                room,
                WiredCommand::ConnectLinks(user, networks.heard_in(room)).into(),
            );
        }
        self.switchboard.networks.insert(user, networks);
    }

    /// Tells a room that has just opened which of the Links in it anything hears.
    pub(super) fn connect_room(&self, room: i32) {
        for (&user, networks) in &self.switchboard.networks {
            let heard = networks.heard_in(room);
            if !heard.is_empty() {
                self.tell_room(room, WiredCommand::ConnectLinks(user, heard).into());
            }
        }
    }

    /// Something may have changed about the Links of somebody, if they have any that matter.
    pub(super) fn look_at_networks_again(&self, user: i32) {
        if self.switchboard.networks.contains_key(&user) {
            self.desk.ask(
                MOVABLES,
                move |store| store.networks_of(user),
                move |networks| Message::NetworksRead { user, networks },
            );
        }
    }

    pub(super) fn networks_read(&mut self, user: i32, networks: Result<Networks, StoreError>) {
        match networks {
            Ok(networks) => self.know_networks(user, networks),
            Err(error) => tracing::error!(user, %error, "networks could not be read again"),
        }
    }

    /// These are out of a room. Those that are Links are on no network any more.
    pub(super) fn links_taken<'a>(&self, items: impl IntoIterator<Item = &'a Item>) {
        let links = items.into_iter();
        let links = links.filter(|item| item.definition.kind.nature == Nature::Link);
        let owners: BTreeSet<i32> = links.map(|link| link.owner.id).collect();
        for owner in owners {
            self.look_at_networks_again(owner);
        }
    }

    /// Something has gone through a Link, and comes out of whatever hears that. In a room that is not open nothing hears
    /// anything, and there is nobody to tell later.
    pub(super) fn send_on(&self, from: i32, shipment: &Shipment) {
        let Some(networks) = self.switchboard.networks.get(&shipment.owner) else {
            return;
        };
        for receiver in networks.receivers(shipment.link) {
            let delivery = Delivery {
                link: receiver.link,
                shipment: shipment.clone(),
                from,
            };
            self.tell_room(
                receiver.room,
                WiredCommand::Deliver(Box::new(delivery)).into(),
            );
        }
    }
}
