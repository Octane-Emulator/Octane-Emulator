//! A database that is not one.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use polaris_game::furniture::wired::SharedId;
use polaris_game::furniture::{Record, Spot};
use polaris_game::room::bot::{Lodger, Serve};
use polaris_game::room::pet::{Lodging, Species};
use polaris_game::{
    Bot, BotId, Direction, Held, Item, ItemId, Keeper, Pet, PetId, Position, VariableEntry,
};
use polaris_server::account::{Account, Ban, Ranks};
use polaris_server::bot::Visitor;
use polaris_server::chat::{Bubble, Entry, Word};
use polaris_server::command;
use polaris_server::commons::{NeighbourRoom, SharedValue};
use polaris_server::furniture::{Article, StoredItem};
use polaris_server::link::{Endpoint, Network, Networks};
use polaris_server::navigator::{
    Directory, Event, ListedGroup, Listing, Seeker, Shelf, Shown, Window,
};
use polaris_server::pet::{Fauna, Whereabouts};
use polaris_server::room::estate::NewRoom;
use polaris_server::room::regime::Named;
use polaris_server::room::{Access, RoomRecord, Standing};
use polaris_server::sample;
use polaris_server::store::{Caller, Login, Store, StoreError};
use polaris_server::wired::Remembered;
use polaris_session::Ticket;

/// What is in it. A test says what it needs, and may change it while the hotel runs.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    pub(crate) tables: Mutex<Tables>,
}

#[derive(Debug, Default)]
pub(crate) struct Tables {
    /// Whose tickets there are.
    pub(crate) tickets: HashMap<String, Account>,
    pub(crate) bans: HashMap<i32, Ban>,
    pub(crate) banned_machines: HashSet<String>,
    pub(crate) rooms: HashMap<i32, RoomRecord>,
    /// What users are to rooms, by room and user. The rest are strangers.
    pub(crate) standings: HashMap<(i32, i32), Standing>,
    /// Rooms that take this long to find.
    pub(crate) slow: HashMap<i32, Duration>,
    /// What furniture there is.
    pub(crate) catalogue: Vec<Article>,
    /// Everybody's copies, by their numbers.
    pub(crate) furniture: BTreeMap<i32, StoredItem>,
    /// Rooms whose furniture takes this long to find.
    pub(crate) slow_to_furnish: HashMap<i32, Duration>,
    /// How long it takes to find what the rooms of somebody offer one another.
    pub(crate) slow_to_look_around: Duration,
    /// Everybody's networks of Links, and how those are set, by whose they are.
    pub(crate) networks: HashMap<i32, Networks>,
    /// The number of the last network anybody founded.
    pub(crate) last_network: i32,
    /// Everybody's bots, by their numbers, and the room each is in, or 0.
    pub(crate) bots: BTreeMap<BotId, (i32, Lodger)>,
    /// Everybody's pets, by their numbers, and the room each is in, or 0.
    pub(crate) pets: BTreeMap<PetId, (i32, Lodging)>,
    /// The animals there are.
    pub(crate) species: Vec<Species>,
    /// What barkeepers have.
    pub(crate) serves: Vec<Serve>,
    /// Who has been where.
    pub(crate) visits: Vec<Visit>,
    /// What the hotel says.
    pub(crate) texts: HashMap<String, String>,
    /// The words it does not want to read.
    pub(crate) words: Vec<Word>,
    /// The bubbles it has listed.
    pub(crate) bubbles: Vec<Bubble>,
    /// The words rooms do not allow.
    pub(crate) banned_words: HashMap<i32, Vec<String>>,
    /// The variables that are for good, by room, what has them and the box that makes them.
    pub(crate) variables: BTreeMap<(i32, Keeper, ItemId), Held>,
    /// The ranks there are.
    pub(crate) ranks: Ranks,
    /// What was typed.
    pub(crate) commands: Vec<command::Entry>,
    /// What was said.
    pub(crate) chatlog: Vec<Entry>,
    /// Whether it cannot say what people have.
    pub(crate) refuses_inventories: bool,
    /// How the hotel sorts its rooms.
    pub(crate) directory: Directory,
    /// What is on in rooms.
    pub(crate) events: HashMap<i32, Event>,
    /// Which rooms users like best.
    pub(crate) favourites: Vec<(i32, i32)>,
    /// Who are friends.
    pub(crate) friends: Vec<(i32, i32)>,
    /// Until when who is banned from which room, by room and user.
    pub(crate) room_bans: BTreeMap<(i32, i32), i64>,
    /// The ranks of users who are not in the hotel.
    pub(crate) ranks_of: HashMap<i32, i32>,
    /// Who is in the hotel.
    pub(crate) online: HashSet<i32>,
    /// Which rooms users have liked.
    pub(crate) likes: Vec<(i32, i32)>,
    /// What users call home, once they have said so.
    pub(crate) homes: BTreeMap<i32, i32>,
    /// How many people it was last told are in each room.
    pub(crate) people: BTreeMap<i32, i32>,
    /// Whether it answers at all.
    pub(crate) is_down: bool,
    /// Whoever came in and went out, in order.
    pub(crate) book: Vec<String>,
}

/// Somebody's visit to a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Visit {
    pub(crate) room: i32,
    pub(crate) user: i32,
    pub(crate) came_at: i64,
    /// When they left, or 0 while they are there.
    pub(crate) left_at: i64,
}

impl Tables {
    /// Puts a bot on a square of a room, or, with 0, in none.
    pub(crate) fn lodge(&mut self, bot: Bot, room: i32, x: u16, y: u16) {
        let lodger = Lodger {
            bot,
            position: Position::new(x, y),
            height: 0.0,
            facing: Direction::South,
        };
        self.bots.insert(lodger.bot.id, (room, lodger));
    }

    /// Puts a pet on a square of a room, or, with 0, in none.
    pub(crate) fn shelter(&mut self, pet: Pet, room: i32, x: u16, y: u16) {
        let lodging = Lodging {
            pet,
            position: Position::new(x, y),
            height: 0.0,
            facing: Direction::South,
        };
        self.pets.insert(lodging.pet.id, (room, lodging));
    }
}

/// Users with their names, in the order of those.
fn named(users: impl Iterator<Item = i32>) -> Vec<Named> {
    let mut named: Vec<Named> = users.map(|user| (user, format!("user-{user}"))).collect();
    named.sort_by(|a, b| a.1.cmp(&b.1));
    named
}

impl Tables {
    /// What a user is to a room, to change something about it.
    pub(crate) fn standing(&mut self, room: i32, user: i32) -> &mut Standing {
        let owner = self.rooms.get(&room).map(|room| room.owner_id);
        self.standings.entry((room, user)).or_insert(Standing {
            is_owner: owner == Some(user),
            ..Standing::default()
        })
    }

    fn has_rights(&self, room: &RoomRecord, seeker: &Seeker) -> bool {
        let standing = self.standings.get(&(room.id, seeker.user));
        seeker.owns_any
            || seeker.at_home_in == Some(room.id)
            || room.owner_id == seeker.user
            || standing.is_some_and(|standing| standing.has_rights)
    }

    fn is_on(&self, room: &RoomRecord, which: &Shelf, seeker: &Seeker) -> bool {
        let is_crowded = seeker.crowds.contains_key(&room.id);
        let is_promoted = self.events.contains_key(&room.id);
        let user = seeker.user;
        match which {
            Shelf::AtHand => {
                room.is_public || is_crowded || is_promoted || self.online.contains(&room.owner_id)
            }
            Shelf::Crowded => is_crowded,
            Shelf::Public => room.is_public,
            Shelf::WithEvents => is_promoted,
            Shelf::Own => room.owner_id == user,
            Shelf::Favourites => {
                let is_shown = room.access != Access::Invisible || self.has_rights(room, seeker);
                self.favourites.contains(&(user, room.id)) && is_shown
            }
            Shelf::Visited => {
                let mut visits = self.visits.iter();
                room.owner_id != user && visits.any(|v| (v.room, v.user) == (room.id, user))
            }
            Shelf::OfGroups => self
                .standings
                .get(&(room.id, user))
                .is_some_and(|standing| standing.group.is_some()),
            Shelf::WithRights => self
                .standings
                .get(&(room.id, user))
                .is_some_and(|standing| standing.has_rights),
            Shelf::WithFriends => {
                let is_there = |friend| seeker.whereabouts.get(&friend) == Some(&room.id);
                let mut friends = self.friends.iter();
                friends.any(|&(one, other)| {
                    (one == user && is_there(other)) || (other == user && is_there(one))
                }) && self.has_rights(room, seeker)
            }
            Shelf::BestLiked => true,
            Shelf::These(rooms) => rooms.contains(&room.id),
            Shelf::Found {
                search,
                with_hidden,
                category,
                ..
            } => {
                search.finds(&self.listing(room, seeker))
                    && (*with_hidden || room.access != Access::Invisible)
                    && category.is_none_or(|category| category == room.category)
            }
        }
    }

    fn listing(&self, room: &RoomRecord, seeker: &Seeker) -> Listing {
        Listing {
            id: room.id,
            name: room.name.clone(),
            description: room.description.clone(),
            owner_id: room.owner_id,
            owner_name: room.owner_name.clone(),
            access: room.access,
            people: seeker.crowds.get(&room.id).copied().unwrap_or(0),
            max_users: room.max_users,
            score: room.score,
            category: room.category,
            tags: room.tags.clone(),
            is_public: room.is_public,
            group: room.group.as_ref().map(|group| ListedGroup {
                id: group.id,
                name: group.name.clone(),
                badge: group.badge.clone(),
            }),
            event: self.events.get(&room.id).cloned(),
        }
    }
}

impl Memory {
    fn tables(&self) -> Result<std::sync::MutexGuard<'_, Tables>, StoreError> {
        let tables = self.tables.lock().unwrap();
        if tables.is_down {
            return Err(StoreError::Column {
                column: "any",
                problem: "the database is down".to_owned(),
            });
        }
        Ok(tables)
    }

    fn items(&self, which: impl Fn(&StoredItem) -> bool) -> Result<Vec<StoredItem>, StoreError> {
        let tables = self.tables()?;
        let items = tables.furniture.values().filter(|item| which(item));
        Ok(items.cloned().collect())
    }
}

impl Store for Memory {
    fn redeem(&self, ticket: &Ticket, caller: &Caller, _now: i64) -> Result<Login, StoreError> {
        assert_ne!(ticket.as_str(), "trips-up-the-clerk");
        let mut tables = self.tables()?;
        let Some(account) = tables.tickets.remove(ticket.as_str()) else {
            return Ok(Login::UnknownTicket);
        };
        drop(tables);
        Ok(match self.ban(account.id, caller, 0)? {
            Some(ban) => Login::Banned(ban),
            None => Login::Known(Box::new(account)),
        })
    }

    fn ban(&self, user: i32, caller: &Caller, _now: i64) -> Result<Option<Ban>, StoreError> {
        let tables = self.tables()?;
        let on_machine = tables
            .banned_machines
            .contains(&caller.machine)
            .then(|| Ban {
                user: None,
                reason: String::new(),
                until: i64::MAX,
            });
        Ok(tables.bans.get(&user).cloned().or(on_machine))
    }

    fn came_in(&self, user: i32, _caller: &Caller, _now: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.online.insert(user);
        tables.book.push(format!("{user} in"));
        Ok(())
    }

    fn is_on_machine(&self, user: i32, machine: &str) -> Result<(), StoreError> {
        self.tables()?.book.push(format!("{user} on {machine}"));
        Ok(())
    }

    fn went_out(&self, user: i32, _now: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.online.remove(&user);
        tables.book.push(format!("{user} out"));
        Ok(())
    }

    fn room(
        &self,
        room: i32,
        user: i32,
        _now: i64,
    ) -> Result<Option<(RoomRecord, Standing)>, StoreError> {
        let (found, slow) = {
            let tables = self.tables()?;
            let found = tables.rooms.get(&room).map(|record| {
                let standing = tables.standings.get(&(room, user)).copied();
                let stranger = Standing {
                    is_owner: record.owner_id == user,
                    ..Standing::default()
                };
                (record.clone(), standing.unwrap_or(stranger))
            });
            (found, tables.slow.get(&room).copied())
        };
        if let Some(slow) = slow {
            std::thread::sleep(slow);
        }
        Ok(found)
    }

    fn catalogue(&self) -> Result<Vec<Article>, StoreError> {
        Ok(self.tables()?.catalogue.clone())
    }

    fn furniture_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError> {
        let slow = self.tables()?.slow_to_furnish.get(&room).copied();
        if let Some(slow) = slow {
            std::thread::sleep(slow);
        }
        self.items(|item| item.place.room == room)
    }

    fn boxes_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError> {
        self.items(|item| item.place.room == room && !item.setup.is_empty())
    }

    fn neighbour_rooms(&self, owner: i32, but: i32) -> Result<Vec<NeighbourRoom>, StoreError> {
        let slow = self.tables()?.slow_to_look_around;
        std::thread::sleep(slow);
        let rooms: BTreeMap<(String, i32), i32> = {
            let tables = self.tables()?;
            let rooms = tables.rooms.values();
            let theirs = rooms.filter(|room| room.owner_id == owner && room.id != but);
            theirs
                .map(|room| ((room.name.clone(), room.id), room.id))
                .collect()
        };
        let rooms = rooms.into_iter().map(|((title, _), room)| {
            let items = self.boxes_in(room)?;
            Ok(NeighbourRoom { room, title, items })
        });
        let rooms: Vec<NeighbourRoom> = rooms.collect::<Result<_, StoreError>>()?;
        let has_any = |room: &NeighbourRoom| !room.items.is_empty();
        Ok(rooms.into_iter().filter(has_any).collect())
    }

    fn owner_of(&self, room: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.tables()?.rooms.get(&room).map(|room| room.owner_id))
    }

    fn shared(&self, of: SharedId) -> Result<Vec<SharedValue>, StoreError> {
        let tables = self.tables()?;
        let all = tables.variables.iter();
        let is_of = |&(&(room, keeper, item), _): &(&(i32, Keeper, ItemId), &Held)| {
            (room, item) == (of.room, of.item) && !matches!(keeper, Keeper::Somebody(..=0))
        };
        let all = all.filter(is_of);
        Ok(all.map(|(&(_, keeper, _), &held)| (keeper, held)).collect())
    }

    fn furniture_of(&self, user: i32) -> Result<Vec<StoredItem>, StoreError> {
        if self.tables()?.refuses_inventories {
            return Err(StoreError::Panicked);
        }
        self.items(|item| item.owner == user && item.place.room == 0)
    }

    fn put(&self, room: i32, record: &Record) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let item = tables.furniture.get_mut(&record.id.get()).unwrap();
        item.state.clone_from(&record.state);
        item.place.room = room;
        match &record.spot {
            Spot::Floor {
                position,
                rotation,
                z,
            } => {
                item.place.x = position.x.into();
                item.place.y = position.y.into();
                item.place.z = *z;
                item.place.rotation = rotation.rotation().into();
            }
            Spot::Wall(place) => place.as_str().clone_into(&mut item.place.wall),
        }
        Ok(())
    }

    fn put_away(&self, item: &Item) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let stored = tables.furniture.get_mut(&item.id.get()).unwrap();
        stored.place.room = 0;
        stored.state.clone_from(&item.state);
        stored.setup.clear();
        for networks in tables.networks.values_mut() {
            networks.links.retain(|own| own.link != item.id);
        }
        Ok(())
    }

    fn wire(&self, item: ItemId, setup: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let stored = tables.furniture.get_mut(&item.get()).unwrap();
        setup.clone_into(&mut stored.setup);
        Ok(())
    }

    fn variables_in(&self, room: i32) -> Result<Vec<Remembered>, StoreError> {
        let tables = self.tables()?;
        let all = tables.variables.iter().filter(|((at, ..), _)| *at == room);
        Ok(all
            .map(|(&(_, keeper, id), &held)| (keeper, id, held))
            .collect())
    }

    fn note_variable(&self, room: i32, entry: VariableEntry) -> Result<(), StoreError> {
        let variables = &mut self.tables()?.variables;
        match entry {
            VariableEntry::Kept(keeper, id, held) => {
                variables.insert((room, keeper, id), held);
            }
            VariableEntry::Lost(keeper, id) => {
                variables.remove(&(room, keeper, id));
            }
            VariableEntry::Gone(id, holder) => {
                variables.retain(|(at, keeper, other), _| {
                    *at != room || *other != id || keeper.holder() != holder
                });
            }
        }
        Ok(())
    }

    fn networks_of(&self, user: i32) -> Result<Networks, StoreError> {
        let tables = self.tables()?;
        let mut networks = tables.networks.get(&user).cloned().unwrap_or_default();
        for own in &mut networks.links {
            let is_owner = tables
                .rooms
                .get(&own.room)
                .is_some_and(|room| room.owner_id == user);
            let standing = tables.standings.get(&(own.room, user));
            own.is_trusted = is_owner || standing.is_some_and(|standing| standing.has_rights);
        }
        Ok(networks)
    }

    fn found_network(&self, user: i32, name: &str) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        tables.last_network += 1;
        let id = tables.last_network;
        let own = tables.networks.entry(user).or_default();
        own.all.push(Network {
            id,
            name: name.to_owned(),
        });
        Ok(id)
    }

    fn rename_network(&self, network: i32, name: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let mut all = tables.networks.values_mut().flat_map(|own| &mut own.all);
        if let Some(own) = all.find(|own| own.id == network) {
            name.clone_into(&mut own.name);
        }
        Ok(())
    }

    fn dissolve_network(&self, network: i32) -> Result<(), StoreError> {
        for own in self.tables()?.networks.values_mut() {
            own.all.retain(|other| other.id != network);
            for link in &mut own.links {
                link.network = link.network.filter(|&id| id != network);
            }
        }
        Ok(())
    }

    fn connect_link(&self, user: i32, set: &Endpoint) -> Result<Networks, StoreError> {
        let mut tables = self.tables()?;
        let links = &mut tables.networks.entry(user).or_default().links;
        links.retain(|own| own.link != set.link);
        links.push(*set);
        links.sort_by_key(|own| own.link);
        drop(tables);
        self.networks_of(user)
    }

    fn room_name(&self, room: i32) -> Result<Option<String>, StoreError> {
        Ok(self
            .tables()?
            .rooms
            .get(&room)
            .map(|room| room.name.clone()))
    }

    fn bots_in(&self, room: i32) -> Result<Vec<Lodger>, StoreError> {
        let tables = self.tables()?;
        let bots = tables.bots.values().filter(|(at, _)| *at == room);
        Ok(bots.map(|(_, lodger)| lodger.clone()).collect())
    }

    fn bots_of(&self, user: i32) -> Result<Vec<Bot>, StoreError> {
        if self.tables()?.refuses_inventories {
            return Err(StoreError::Panicked);
        }
        let mut bots: Vec<Bot> = self.bots_in(0)?.into_iter().map(|l| l.bot).collect();
        bots.retain(|bot| bot.owner.id == user);
        Ok(bots)
    }

    fn put_bot(&self, room: i32, lodger: &Lodger) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        *tables.bots.get_mut(&lodger.bot.id).unwrap() = (room, lodger.clone());
        Ok(())
    }

    fn put_bot_away(&self, bot: &Bot) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        assert!(tables.bots.contains_key(&bot.id));
        tables.lodge(bot.clone(), 0, 0, 0);
        Ok(())
    }

    fn delete_bots(&self, bots: &[BotId]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.bots.retain(|id, _| !bots.contains(id));
        Ok(())
    }

    fn pets_in(&self, room: i32, fauna: &Fauna) -> Result<Vec<Lodging>, StoreError> {
        let tables = self.tables()?;
        let pets = tables.pets.values().filter(|(at, _)| *at == room);
        let mut pets: Vec<Lodging> = pets.map(|(_, lodging)| lodging.clone()).collect();
        for Lodging { pet, .. } in &mut pets {
            pet.species = fauna.species(pet.species.number);
        }
        Ok(pets)
    }

    fn pets_of(&self, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError> {
        let pets = self.pets_in(0, fauna)?.into_iter().map(|l| l.pet);
        Ok(pets.filter(|pet| pet.owner.id == user).collect())
    }

    fn pets_out(&self, user: i32) -> Result<Vec<Whereabouts>, StoreError> {
        let tables = self.tables()?;
        let pets = tables.pets.values();
        let out = pets.filter(|(room, lodging)| *room != 0 && lodging.pet.owner.id == user);
        Ok(out
            .map(|(room, Lodging { pet, .. })| Whereabouts {
                pet: pet.id,
                name: pet.name.clone(),
                species: pet.species.number,
                breed: pet.breed,
                colour: pet.colour.clone(),
                room: *room,
                room_name: format!("room-{room}"),
            })
            .collect())
    }

    fn put_pet(&self, room: i32, lodging: &Lodging) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        *tables.pets.get_mut(&lodging.pet.id).unwrap() = (room, lodging.clone());
        Ok(())
    }

    fn put_pet_away(&self, pet: &Pet) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        assert!(tables.pets.contains_key(&pet.id));
        tables.shelter(pet.clone(), 0, 0, 0);
        Ok(())
    }

    fn delete_pets(&self, pets: &[PetId]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.pets.retain(|id, _| !pets.contains(id));
        Ok(())
    }

    fn fauna(&self) -> Result<Fauna, StoreError> {
        Ok(self.tables()?.species.iter().cloned().collect())
    }

    fn serves(&self) -> Result<Vec<Serve>, StoreError> {
        Ok(self.tables()?.serves.clone())
    }

    fn texts(&self) -> Result<HashMap<String, String>, StoreError> {
        Ok(self.tables()?.texts.clone())
    }

    fn words(&self) -> Result<Vec<Word>, StoreError> {
        Ok(self.tables()?.words.clone())
    }

    fn bubbles(&self) -> Result<Vec<Bubble>, StoreError> {
        Ok(self.tables()?.bubbles.clone())
    }

    fn banned_words(&self, room: i32) -> Result<Vec<String>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.banned_words.get(&room).cloned().unwrap_or_default())
    }

    fn log(&self, entry: &Entry) -> Result<(), StoreError> {
        self.tables()?.chatlog.push(entry.clone());
        Ok(())
    }

    fn mute(&self, user: i32, until: i64) -> Result<(), StoreError> {
        let entry = format!("{user} muted until {until}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ignore(&self, user: i32, other: i32, no_longer: Option<i32>) -> Result<(), StoreError> {
        let entry = format!("{user} ignores {other} for {no_longer:?}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn stop_ignoring(&self, user: i32, other: i32) -> Result<(), StoreError> {
        let entry = format!("{user} hears {other}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn choose_bubble(
        &self,
        user: i32,
        bubble: i32,
        text_size: Option<i32>,
    ) -> Result<(), StoreError> {
        let entry = format!("{user} talks in {bubble} at {text_size:?}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ranks(&self) -> Result<Ranks, StoreError> {
        Ok(self.tables()?.ranks.clone())
    }

    fn log_command(&self, entry: &command::Entry) -> Result<(), StoreError> {
        self.tables()?.commands.push(entry.clone());
        Ok(())
    }

    fn block_alerts(&self, user: i32, are_blocked: bool) -> Result<(), StoreError> {
        let entry = format!("{user} blocks alerts: {are_blocked}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ignore_bots(&self, user: i32, are_ignored: bool) -> Result<(), StoreError> {
        let entry = format!("{user} ignores bots: {are_ignored}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ignore_pets(&self, user: i32, are_ignored: bool) -> Result<(), StoreError> {
        let entry = format!("{user} ignores pets: {are_ignored}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_pet_respects(&self, user: i32, left: i32) -> Result<(), StoreError> {
        let entry = format!("{user} has {left} respects for pets");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn entered(&self, room: i32, user: i32, at: i64) -> Result<(), StoreError> {
        self.tables()?.visits.push(Visit {
            room,
            user,
            came_at: at,
            left_at: 0,
        });
        Ok(())
    }

    fn left(&self, room: i32, user: i32, came_at: i64, now: i64) -> Result<(), StoreError> {
        let visit = Visit {
            room,
            user,
            came_at,
            left_at: 0,
        };
        let mut tables = self.tables()?;
        let visit = tables.visits.iter_mut().find(|v| **v == visit);
        visit.unwrap().left_at = now;
        Ok(())
    }

    fn visitors(&self, room: i32, except: i32, since: i64) -> Result<Vec<Visitor>, StoreError> {
        let tables = self.tables()?;
        let visits = tables.visits.iter().rev();
        let visits = visits.filter(|v| v.room == room && v.user != except && v.came_at >= since);
        Ok(visits
            .map(|visit| Visitor {
                name: format!("user-{}", visit.user),
                at: visit.came_at,
            })
            .collect())
    }

    fn set_max_users(&self, room: i32, max_users: i32) -> Result<(), StoreError> {
        self.tables()?.rooms.get_mut(&room).unwrap().max_users = max_users;
        Ok(())
    }

    fn allow_diagonals(&self, room: i32, are_allowed: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.get_mut(&room).unwrap().allows_diagonals = are_allowed;
        Ok(())
    }
    fn count_people(&self, room: i32, people: i32) -> Result<(), StoreError> {
        self.tables()?.people.insert(room, people);
        Ok(())
    }

    fn count_rooms(&self, owner: i32) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        let rooms = tables.rooms.values();
        let count = rooms.filter(|room| room.owner_id == owner).count();
        Ok(i32::try_from(count).unwrap())
    }

    fn create_room(&self, room: &NewRoom, _now: i64) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        let id = tables.rooms.keys().max().map_or(1, |last| last + 1);
        let made = RoomRecord {
            name: room.wish.name.clone(),
            description: room.wish.description.clone(),
            owner_id: room.owner,
            owner_name: room.owner_name.clone(),
            max_users: room.wish.max_users,
            category: room.wish.category,
            trade_mode: room.wish.trade_mode,
            ..sample::room(id)
        };
        tables.rooms.insert(id, made);
        Ok(id)
    }

    fn end_loans(&self, _room: i32) -> Result<(), StoreError> {
        self.tables().map(drop)
    }

    fn delete_room(&self, room: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.remove(&room);
        tables.favourites.retain(|&(_, other)| other != room);
        tables.variables.retain(|&(other, ..), _| other != room);
        tables.book.push(format!("room {room} is gone"));
        Ok(())
    }

    fn classify_room(&self, room: i32, category: i32, trade_mode: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let room = tables.rooms.get_mut(&room).unwrap();
        (room.category, room.trade_mode) = (category, trade_mode);
        Ok(())
    }

    fn set_room(&self, room: &RoomRecord) -> Result<(), StoreError> {
        self.tables()?.rooms.insert(room.id, room.clone());
        Ok(())
    }

    fn like_room(&self, room: i32, user: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let record = tables.rooms.get_mut(&room).unwrap();
        record.score += 1;
        let is_owner = record.owner_id == user;
        let standing = tables.standings.entry((room, user)).or_default();
        (standing.has_voted, standing.is_owner) = (true, is_owner);
        tables.likes.push((user, room));
        Ok(())
    }

    fn right_holders(&self, room: i32) -> Result<Vec<Named>, StoreError> {
        let tables = self.tables()?;
        let held = tables.standings.iter();
        let held = held.filter(|&(&(at, _), standing)| at == room && standing.has_rights);
        Ok(named(held.map(|(&(_, user), _)| user)))
    }

    fn give_rights(&self, room: i32, user: i32) -> Result<(), StoreError> {
        self.tables()?.standing(room, user).has_rights = true;
        Ok(())
    }

    fn take_rights(&self, room: i32, user: i32) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        Ok(std::mem::take(&mut tables.standing(room, user).has_rights))
    }

    fn take_all_rights(&self, room: i32) -> Result<Vec<i32>, StoreError> {
        let holders = self.right_holders(room)?;
        for &(user, _) in &holders {
            self.take_rights(room, user)?;
        }
        Ok(holders.into_iter().map(|(user, _)| user).collect())
    }

    fn banned_from(&self, room: i32, now: i64) -> Result<Vec<Named>, StoreError> {
        let tables = self.tables()?;
        let bans = tables.room_bans.iter();
        let bans = bans.filter(|&(&(at, _), &until)| at == room && until > now);
        Ok(named(bans.map(|(&(_, user), _)| user)))
    }

    fn ban_from(&self, room: i32, user: i32, until: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let ends = tables.room_bans.entry((room, user)).or_default();
        *ends = until.max(*ends);
        tables.standing(room, user).is_banned = true;
        Ok(())
    }

    fn pardon(&self, room: i32, user: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.room_bans.remove(&(room, user));
        tables.standing(room, user).is_banned = false;
        Ok(())
    }

    fn rank_of(&self, user: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.tables()?.ranks_of.get(&user).copied())
    }

    fn friend(&self, user: i32, friend: i32) -> Result<Option<String>, StoreError> {
        let tables = self.tables()?;
        let mut pairs = tables.friends.iter();
        let are_friends = pairs.any(|&pair| pair == (user, friend) || pair == (friend, user));
        Ok(are_friends.then(|| format!("user-{friend}")))
    }

    fn set_home(&self, user: i32, room: i32) -> Result<(), StoreError> {
        self.tables()?.homes.insert(user, room);
        Ok(())
    }

    fn set_favourite(&self, user: i32, room: i32, is_one: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.favourites.retain(|&other| other != (user, room));
        if is_one {
            tables.favourites.push((user, room));
        }
        Ok(())
    }

    fn directory(&self) -> Result<Directory, StoreError> {
        Ok(self.tables()?.directory.clone())
    }

    fn shelf(&self, which: &Shelf, seeker: &Seeker) -> Result<Vec<Listing>, StoreError> {
        let tables = self.tables()?;
        let rooms = tables.rooms.values();
        let mut rooms: Vec<Listing> = rooms
            .filter(|room| tables.is_on(room, which, seeker))
            .map(|room| tables.listing(room, seeker))
            .collect();
        if let Shelf::Found { search, limit, .. } = which {
            rooms.sort_by_key(|room| (!search.names_owner(room), -room.people, room.id));
            rooms.truncate(*limit);
        }
        Ok(rooms)
    }

    fn welcoming(
        &self,
        rooms: &[i32],
        categories: &[i32],
        user: i32,
        _now: i64,
    ) -> Result<Option<i32>, StoreError> {
        let tables = self.tables()?;
        let is_welcoming = |room: &RoomRecord| {
            let standing = tables.standings.get(&(room.id, user));
            room.access == Access::Open
                && (room.is_public || categories.contains(&room.category))
                && !standing.is_some_and(|standing| standing.is_banned)
        };
        Ok(rooms
            .iter()
            .copied()
            .find(|id| tables.rooms.get(id).is_some_and(is_welcoming)))
    }

    fn keep_window(&self, user: i32, window: &Window) -> Result<(), StoreError> {
        let entry = format!("{user} has the navigator at {},{}", window.x, window.y);
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_block(&self, user: i32, block: &str, shown: Shown) -> Result<(), StoreError> {
        let entry = format!(
            "{user} has {block} as {:?}, closed: {}",
            shown.mode, shown.is_closed
        );
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_search(&self, user: i32, view: &str, text: &str) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        tables.book.push(format!("{user} keeps {view} {text}"));
        Ok(i32::try_from(tables.book.len()).unwrap())
    }

    fn forget_search(&self, user: i32, search: i32) -> Result<(), StoreError> {
        let entry = format!("{user} forgets {search}");
        self.tables()?.book.push(entry);
        Ok(())
    }
}
