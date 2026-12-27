//! Links, and the networks their owners have them on.
//!
//! A Link is a piece of furniture that wired sends things through. Whoever owns it says which network it is on, and
//! whatever goes through it comes out of all others on that network, in whichever rooms they are. It can hear itself as
//! well. A room has no more than one Link of a network.
//!
//! All of that is in tables of its own, as nothing about it is written down with the furniture. The hotel remembers
//! the [`Networks`] of everybody a Link of whom is in a room that is or was open, to know where something goes.

mod packet;
pub(crate) mod table;
mod wish;

pub use packet::{answered, dissolved, refused};
pub use wish::{Answer, Code, Granted, ListedLink, NetworkView, Operation, Wisher, grant};

use std::collections::BTreeSet;

use polaris_game::furniture::Nature;
use polaris_game::{Arrangement, ItemId};

/// Something may come out of this many Links for each that it goes through.
const MOST_RECEIVERS: usize = 50;

/// All the networks and Links of somebody.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Networks {
    /// The networks, by their numbers.
    pub all: Vec<Network>,
    /// The Links they have set, by theirs.
    pub links: Vec<Endpoint>,
}

/// A network somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// Its number.
    pub id: i32,
    /// What its owner calls it.
    pub name: String,
}

/// How a Link is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endpoint {
    /// The Link.
    pub link: ItemId,
    /// The network it is on, if it is on one.
    pub network: Option<i32>,
    /// The room it was in when it was set.
    pub room: i32,
    /// Whether what goes through it comes out of it too.
    pub hears_itself: bool,
    /// Whether its owner owns that room, or was given rights there. Nothing goes through it otherwise, or comes out.
    pub is_trusted: bool,
}

/// Whose the Links in a room are.
pub(crate) fn owners(arrangement: &Arrangement) -> BTreeSet<i32> {
    let links = arrangement.floor_items().map(|floor| &floor.item);
    let links = links.filter(|item| item.definition.kind.nature == Nature::Link);
    links.map(|link| link.owner.id).collect()
}

impl Networks {
    /// How a Link is set, if it is.
    #[must_use]
    pub fn endpoint(&self, link: ItemId) -> Option<&Endpoint> {
        self.links.iter().find(|endpoint| endpoint.link == link)
    }

    /// The network with a number.
    #[must_use]
    pub fn network(&self, id: i32) -> Option<&Network> {
        self.all.iter().find(|network| network.id == id)
    }

    /// Where something comes out that goes through a Link: out of itself first, if it hears itself, and then out of the
    /// others on its network, by their numbers.
    fn heard_by(&self, link: ItemId) -> impl Iterator<Item = &Endpoint> {
        let own = self.endpoint(link);
        let itself = own.filter(|own| own.hears_itself);
        let network = own.and_then(|own| own.network);
        let network = network.filter(|&id| self.network(id).is_some());
        let others = self.links.iter().filter(move |other| {
            let is_elsewhere = own.is_some_and(|own| own.room != other.room);
            network.is_some() && other.network == network && other.link != link && is_elsewhere
        });
        itself.into_iter().chain(others)
    }

    /// The Links something is to be delivered to that goes through another.
    #[must_use]
    pub fn receivers(&self, link: ItemId) -> Vec<Endpoint> {
        let receivers = self.heard_by(link).take(MOST_RECEIVERS);
        receivers
            .filter(|other| other.is_trusted)
            .copied()
            .collect()
    }

    /// The Links in a room that something can go through, and that anything hears.
    #[must_use]
    pub fn heard_in(&self, room: i32) -> Vec<ItemId> {
        let here = self.links.iter();
        let here = here.filter(|own| own.room == room && own.is_trusted);
        let heard = here.filter(|own| self.heard_by(own.link).next().is_some());
        heard.map(|own| own.link).collect()
    }

    /// The rooms there are Links in, each once.
    #[must_use]
    pub fn rooms(&self) -> Vec<i32> {
        let mut rooms: Vec<i32> = self.links.iter().map(|own| own.room).collect();
        rooms.sort_unstable();
        rooms.dedup();
        rooms
    }
}

#[cfg(test)]
mod tests {
    use polaris_game::ItemId;

    use super::{Endpoint, Network, Networks};

    fn endpoint(link: i32, network: i32, room: i32) -> Endpoint {
        Endpoint {
            link: ItemId::new(link),
            network: Some(network).filter(|&network| network > 0),
            room,
            hears_itself: false,
            is_trusted: true,
        }
    }

    fn networks(links: Vec<Endpoint>) -> Networks {
        let all = [1, 2].map(|id| Network {
            id,
            name: format!("net {id}"),
        });
        Networks {
            all: all.to_vec(),
            links,
        }
    }

    fn reached(networks: &Networks, link: i32) -> Vec<i32> {
        let receivers = networks.receivers(ItemId::new(link)).into_iter();
        receivers.map(|other| other.link.get()).collect()
    }

    #[test]
    fn what_goes_through_a_link_comes_out_of_the_others_on_its_network() {
        let networks = networks(vec![
            endpoint(10, 1, 1),
            endpoint(20, 1, 2),
            endpoint(30, 1, 3),
            endpoint(40, 2, 4),
            endpoint(50, 0, 5),
            endpoint(60, 9, 6),
            endpoint(70, 9, 7),
        ]);
        assert_eq!(reached(&networks, 10), [20, 30]);
        assert_eq!(reached(&networks, 40), [0; 0], "it is alone");
        assert_eq!(reached(&networks, 50), [0; 0], "it is on none");
        assert_eq!(reached(&networks, 60), [0; 0], "there is no such network");
        assert_eq!(reached(&networks, 99), [0; 0], "nobody has set it");
        assert_eq!(networks.heard_in(1), [ItemId::new(10)]);
        assert_eq!(networks.heard_in(4), []);
    }

    #[test]
    fn nothing_comes_out_of_another_link_in_the_same_room() {
        let networks = networks(vec![
            endpoint(10, 1, 1),
            endpoint(11, 1, 1),
            endpoint(20, 1, 2),
        ]);
        assert_eq!(reached(&networks, 10), [20]);
    }

    #[test]
    fn a_link_can_hear_itself_without_a_network() {
        let itself = Endpoint {
            hears_itself: true,
            ..endpoint(10, 0, 1)
        };
        let networks = networks(vec![itself]);
        assert_eq!(reached(&networks, 10), [10]);
        assert_eq!(networks.heard_in(1), [ItemId::new(10)]);
    }

    #[test]
    fn nothing_comes_out_where_its_owner_has_no_rights() {
        let untrusted = Endpoint {
            is_trusted: false,
            ..endpoint(20, 1, 2)
        };
        let networks = networks(vec![endpoint(10, 1, 1), untrusted]);
        assert_eq!(reached(&networks, 10), [0; 0]);
        assert_eq!(
            networks.heard_in(1),
            [ItemId::new(10)],
            "it lights up all the same"
        );
        assert_eq!(networks.heard_in(2), [], "nor does anything go in");
    }
}
