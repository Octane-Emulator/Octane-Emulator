//! What people want with their Links and networks, and what becomes of it.

use std::collections::BTreeMap;

use polaris_game::{ItemId, LinkWish};

use super::{Endpoint, Network, Networks};
use crate::store::{Store, StoreError};

/// The longest name of a network, in the client's units.
const LONGEST_NAME: usize = 255;

/// How many Links on a network somebody is shown.
const MOST_LISTED: usize = 200;

/// What it was that somebody wanted, by the client's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// To set a Link.
    Connect = 1,
    /// To have a new network.
    Found = 2,
    /// To call one something else.
    Rename = 3,
    /// To do away with one.
    Dissolve = 4,
    /// To see what is on one.
    List = 5,
}

/// Why somebody cannot have what they want, by the client's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The Link is not theirs, or they have no rights where it is.
    NotTheirs = 1,
    /// There is no such network of theirs.
    NoNetwork = 2,
    /// What was typed is no name.
    Name = 3,
    /// They call another network that.
    Taken = 4,
    /// Another of their Links in the room is on it.
    Crowded = 5,
    /// What was sent for the number of a network is none.
    Number = 6,
    /// The Link is gone.
    Gone = 7,
    /// They have as many networks as they may.
    TooMany = 8,
}

/// A network as its owner is shown it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkView {
    /// The network.
    pub network: Network,
    /// How many Links are on it.
    pub links: usize,
    /// Whether one of them is in the room they are in.
    pub is_here: bool,
}

/// A Link as whoever wants to see what is on a network is shown it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedLink {
    /// How it is set.
    pub endpoint: Endpoint,
    /// What its room is called.
    pub room_name: String,
}

/// What the client is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// How a Link is set, and all networks there are.
    Shown {
        /// The network it is on.
        network: Option<i32>,
        /// Whether it hears itself.
        hears_itself: bool,
        /// All networks.
        networks: Vec<NetworkView>,
    },
    /// It is done.
    Done {
        /// What is.
        what: Operation,
        /// How the Link is set, if it was that: the network it is on, and whether it hears itself.
        set: Option<(Option<i32>, bool)>,
        /// The network that is gone, if one is.
        dissolved: Option<i32>,
        /// The networks that are not what they were.
        networks: Vec<NetworkView>,
    },
    /// What is on a network.
    Listed(i32, Vec<ListedLink>),
    /// It cannot be done.
    Refused(Operation, Code),
}

/// What has become of a wish: what the client is told, and all networks of theirs as they are then, if that is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Granted {
    /// What the client is told.
    pub answer: Answer,
    /// All their networks.
    pub networks: Option<Networks>,
}

/// Whose wish it is, and where they are.
#[derive(Debug, Clone, Copy)]
pub struct Wisher {
    /// The user.
    pub user: i32,
    /// The room they are in.
    pub room: i32,
    /// The Link it is about.
    pub link: ItemId,
    /// How many networks they may have.
    pub most: usize,
}

impl Operation {
    /// What somebody wants, unless it is only to see how a Link is set.
    #[must_use]
    pub const fn of(wish: &LinkWish) -> Option<Self> {
        Some(match wish {
            LinkWish::Show => return None,
            LinkWish::Connect(..) => Self::Connect,
            LinkWish::Found(_) => Self::Found,
            LinkWish::Rename(..) => Self::Rename,
            LinkWish::Dissolve(_) => Self::Dissolve,
            LinkWish::List(_) => Self::List,
        })
    }
}

impl Networks {
    fn view(&self, network: &Network, room: i32) -> NetworkView {
        let on_it = self.links.iter();
        let on_it = on_it.filter(|own| own.network == Some(network.id));
        NetworkView {
            network: network.clone(),
            links: on_it.clone().count(),
            is_here: on_it.clone().any(|own| own.room == room),
        }
    }

    /// Whether they call another network that already, `but` being the one that is to be called so. Capitals make no
    /// difference.
    fn has_another(&self, name: &str, but: Option<i32>) -> bool {
        let name = name.to_lowercase();
        let mut others = self.all.iter().filter(|other| Some(other.id) != but);
        others.any(|other| other.name.to_lowercase() == name)
    }
}

/// Sees to what somebody wants with a Link of theirs that is in the room they are in.
///
/// Whatever goes wrong with the database the client is told in the words it has, which say something else.
#[must_use]
pub fn grant(store: &dyn Store, by: Wisher, wish: &LinkWish) -> Granted {
    let known = store.networks_of(by.user);
    let known = known.inspect_err(|error| tracing::error!(user = by.user, %error, "networks"));
    let Some(what) = Operation::of(wish) else {
        return show(by, known.ok());
    };
    let refuse = |why, networks| Granted {
        answer: Answer::Refused(what, why),
        networks,
    };
    let asker = Asker { store, by, wish };
    // What was typed is looked at first.
    if let Err(why) = asker.check() {
        return refuse(why, known.ok());
    }
    let Ok(mut networks) = known else {
        return refuse(Code::NoNetwork, None);
    };
    match asker.carry_out(&mut networks) {
        Ok(answer) => Granted {
            answer,
            networks: Some(networks),
        },
        Err(why) => refuse(why, Some(networks)),
    }
}

fn show(by: Wisher, networks: Option<Networks>) -> Granted {
    let none = Networks::default();
    let known = networks.as_ref().unwrap_or(&none);
    let own = known.endpoint(by.link).copied();
    let views = known.all.iter().map(|network| known.view(network, by.room));
    Granted {
        answer: Answer::Shown {
            // One that is on a network there is not is on none.
            network: own
                .and_then(|own| own.network)
                .filter(|&id| known.network(id).is_some()),
            hears_itself: own.is_some_and(|own| own.hears_itself),
            networks: views.collect(),
        },
        // Where the database has not answered, nothing is known, and not that there are none.
        networks,
    }
}

/// Somebody who wants something.
struct Asker<'a> {
    store: &'a dyn Store,
    by: Wisher,
    wish: &'a LinkWish,
}

impl Asker<'_> {
    /// Whether what was sent can be what it is to be.
    fn check(&self) -> Result<(), Code> {
        match self.wish {
            LinkWish::Show => Ok(()),
            LinkWish::Connect(network, _) => number(network).map(drop),
            LinkWish::Found(name) => named(name),
            LinkWish::Rename(network, name) => some(network).and_then(|_| named(name)),
            LinkWish::Dissolve(network) | LinkWish::List(network) => some(network).map(drop),
        }
    }

    fn carry_out(&self, networks: &mut Networks) -> Result<Answer, Code> {
        match self.wish {
            LinkWish::Show => Err(Code::Gone),
            LinkWish::Connect(network, hears_itself) => {
                let network = Some(number(network)?).filter(|&id| id > 0);
                self.connect(networks, network, *hears_itself)
            }
            LinkWish::Found(name) => self.found(networks, name),
            LinkWish::Rename(network, name) => self.rename(networks, some(network)?, name),
            LinkWish::Dissolve(network) => self.dissolve(networks, some(network)?),
            LinkWish::List(network) => self.list(networks, some(network)?),
        }
    }

    /// Notes what the database has against something, for which there is a number of the client's.
    fn written<T>(written: Result<T, StoreError>, otherwise: Code) -> Result<T, Code> {
        written.map_err(|error| {
            tracing::error!(%error, "what somebody wants with a Link cannot be written down");
            otherwise
        })
    }

    fn connect(
        &self,
        networks: &mut Networks,
        network: Option<i32>,
        hears_itself: bool,
    ) -> Result<Answer, Code> {
        let Wisher { room, link, .. } = self.by;
        if let Some(id) = network {
            networks.network(id).ok_or(Code::NoNetwork)?;
            let mut others = networks.links.iter().filter(|other| other.link != link);
            if others.any(|other| other.network == network && other.room == room) {
                return Err(Code::Crowded);
            }
        }
        let set = Endpoint {
            link,
            network,
            room,
            hears_itself,
            // Whether they are is read again when it is written down.
            is_trusted: false,
        };
        let was = networks.endpoint(link).and_then(|own| own.network);
        *networks = Self::written(self.store.connect_link(self.by.user, &set), Code::Gone)?;

        let changed = [was, network.filter(|_| network != was)].into_iter();
        let changed = changed.flatten().filter_map(|id| networks.network(id));
        Ok(Answer::Done {
            what: Operation::Connect,
            set: Some((network, hears_itself)),
            dissolved: None,
            networks: changed
                .map(|changed| networks.view(changed, room))
                .collect(),
        })
    }

    fn found(&self, networks: &mut Networks, name: &str) -> Result<Answer, Code> {
        if networks.has_another(name, None) {
            return Err(Code::Taken);
        }
        if networks.all.len() >= self.by.most {
            return Err(Code::TooMany);
        }
        let founded = self.store.found_network(self.by.user, name);
        let network = Network {
            id: Self::written(founded, Code::TooMany)?,
            name: name.to_owned(),
        };
        networks.all.push(network.clone());
        Ok(self.changed(networks, Operation::Found, &network))
    }

    fn rename(&self, networks: &mut Networks, id: i32, name: &str) -> Result<Answer, Code> {
        let mut own = networks.all.iter();
        let place = own.position(|network| network.id == id);
        let place = place.ok_or(Code::NoNetwork)?;
        if networks.has_another(name, Some(id)) {
            return Err(Code::Taken);
        }
        Self::written(self.store.rename_network(id, name), Code::NoNetwork)?;
        let network = networks.all.get_mut(place).ok_or(Code::NoNetwork)?;
        name.clone_into(&mut network.name);
        let network = network.clone();
        Ok(self.changed(networks, Operation::Rename, &network))
    }

    /// One network is not what it was.
    fn changed(&self, networks: &Networks, what: Operation, network: &Network) -> Answer {
        Answer::Done {
            what,
            set: None,
            dissolved: None,
            networks: vec![networks.view(network, self.by.room)],
        }
    }

    fn dissolve(&self, networks: &mut Networks, id: i32) -> Result<Answer, Code> {
        networks.network(id).ok_or(Code::NoNetwork)?;
        Self::written(self.store.dissolve_network(id), Code::NoNetwork)?;
        networks.all.retain(|network| network.id != id);
        for own in &mut networks.links {
            if own.network == Some(id) {
                own.network = None;
            }
        }
        Ok(Answer::Done {
            what: Operation::Dissolve,
            set: None,
            dissolved: Some(id),
            networks: Vec::new(),
        })
    }

    fn list(&self, networks: &Networks, id: i32) -> Result<Answer, Code> {
        networks.network(id).ok_or(Code::NoNetwork)?;
        let on_it = networks.links.iter();
        let mut on_it: Vec<Endpoint> = on_it
            .filter(|own| own.network == Some(id))
            .copied()
            .collect();
        on_it.sort_by_key(|own| (own.room, own.link));
        on_it.truncate(MOST_LISTED);
        let mut rooms: Vec<i32> = on_it.iter().map(|own| own.room).collect();
        rooms.dedup();
        // Without their names it is still worth showing.
        let names: BTreeMap<i32, String> = rooms
            .into_iter()
            .filter_map(|room| match self.store.room_name(room) {
                Ok(name) => Some((room, name?)),
                Err(error) => {
                    tracing::error!(room, %error, "what a room is called is not known");
                    None
                }
            })
            .collect();
        let listed = on_it.into_iter().map(|endpoint| ListedLink {
            endpoint,
            room_name: names.get(&endpoint.room).cloned().unwrap_or_default(),
        });
        Ok(Answer::Listed(id, listed.collect()))
    }
}

/// The number of a network that was sent, or zero for none.
fn number(sent: &str) -> Result<i32, Code> {
    let is_number = (1..=10).contains(&sent.len()) && sent.bytes().all(|b| b.is_ascii_digit());
    let number = sent.parse().ok().filter(|_| is_number);
    number.ok_or(Code::Number)
}

/// The same where there has to be one.
fn some(sent: &str) -> Result<i32, Code> {
    number(sent).and_then(|id| if id > 0 { Ok(id) } else { Err(Code::Number) })
}

/// Whether something can be the name of a network: anything that is more than space.
fn named(name: &str) -> Result<(), Code> {
    let is_space = |letter: char| matches!(letter, ' ' | '\t'..='\r');
    if name.chars().all(is_space) || name.encode_utf16().count() > LONGEST_NAME {
        return Err(Code::Name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Code, named, number, some};

    #[test]
    fn a_number_is_digits_and_nothing_else() {
        assert_eq!(number("007"), Ok(7));
        assert_eq!(number("0"), Ok(0));
        assert_eq!(some("0"), Err(Code::Number));
        for wrong in ["", "+7", "-1", " 7", "2147483648", "00000000007"] {
            assert_eq!(number(wrong), Err(Code::Number), "{wrong:?}");
        }
    }

    #[test]
    fn a_name_is_more_than_space() {
        assert_eq!(named(" a "), Ok(()));
        assert_eq!(
            named("\u{a0}"),
            Ok(()),
            "the client has something against it"
        );
        assert_eq!(named(" \t"), Err(Code::Name));
        assert_eq!(named(""), Err(Code::Name));
        assert_eq!(named(&"é".repeat(255)), Ok(()));
        assert_eq!(named(&"é".repeat(256)), Err(Code::Name));
    }
}
