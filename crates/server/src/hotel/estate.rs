//! Making rooms and being rid of them, and which ones people like.

use std::collections::BTreeMap;
use std::sync::Arc;

use octane_game::furniture::Nature;
use octane_game::room::bot::BotEntry;
use octane_game::room::pet::PetEntry;
use octane_game::{Goal, Item, Rights};
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::belongings::Belongings;
use super::entrance::key;
use super::ledger::MOVABLES;
use super::rooms::Lookup;
use super::settings::Change;
use super::{Hotel, Message, Moment};
use crate::account::packet::home;
use crate::command::packet::alert;
use crate::furniture::Catalogue;
use crate::guild::affairs::raze;
use crate::guild::invitation::Withdrawn;
use crate::pet::Fauna;
use crate::room::estate::{Fault, Founding, NewRoom, Wish, may_classify, packet};
use crate::room::{RoomRecord, Standing};
use crate::session::EstateRequest;
use crate::store::{Store, StoreError};

/// What came of being rid of a room.
#[derive(Debug, Default)]
pub struct Cleared {
    /// What was in it, and is back with its owners.
    pub belongings: Belongings,
    /// The group whose room it was, which is gone with it.
    pub guild: Option<(i32, Vec<Withdrawn>)>,
    /// Why the room is still there, if it is.
    pub error: Option<StoreError>,
}

impl Hotel {
    /// A client asks something about rooms as things to have.
    pub(super) fn see_to_rooms(&mut self, id: ConnectionId, request: EstateRequest, now: Moment) {
        match request {
            EstateRequest::MayCreate => self.count_rooms(id, now),
            EstateRequest::Create(wish) => self.create_room(id, wish, now),
            EstateRequest::Delete(room) => self.look_up(id, room, Lookup::Delete, now),
            EstateRequest::Classify {
                room,
                category,
                trade_mode,
            } => {
                let lookup = Lookup::Classify {
                    category,
                    trade_mode,
                };
                self.look_up(id, room, lookup, now);
            }
            EstateRequest::ShowSettings(room) => {
                self.look_up(id, room, Lookup::Settings, now);
            }
            EstateRequest::Set(form) => self.look_up(id, form.room, Lookup::Set(form), now),
            EstateRequest::SetHome(room) => self.set_home(id, room),
            EstateRequest::Pick(room) => self.pick_room(id, room, now),
            EstateRequest::ToggleFavourite(room) => {
                self.look_up(id, room, Lookup::Favourite, now);
            }
            EstateRequest::ForgetFavourite(room) => self.forget_favourite(id, room),
            EstateRequest::Like(points) => self.like(id, points),
            EstateRequest::HangPaper(item) => self.hang_paper(id, item),
            EstateRequest::StripPaper(surface) => self.strip_paper(id, surface),
        }
    }

    /// A client wants to know whether somebody may have another room.
    fn count_rooms(&self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        let most = self.house.estate.rooms_for(&guest.account, now.seconds());
        self.desk.ask(
            key(user),
            move |store| store.count_rooms(user),
            move |count| Message::RoomsCounted { id, count, most },
        );
    }

    /// It is known how many rooms somebody has.
    pub(super) fn rooms_counted(
        &self,
        id: ConnectionId,
        count: Result<i32, StoreError>,
        most: i32,
    ) {
        match count {
            Ok(count) => self.tell(id, packet::may_create(count, most)),
            Err(error) => tracing::error!(%error, "somebody's rooms could not be counted"),
        }
    }

    /// Somebody wants a new room.
    fn create_room(&self, id: ConnectionId, wish: Wish, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let granted = wish.check(account, &self.directory, now.seconds(), |text| {
            self.cleaned(id, text)
        });
        let granted = match granted {
            Ok(granted) => granted,
            Err(Fault::Forged) => {
                tracing::warn!(user = account.id, ?wish, "asks for a room there cannot be");
                return;
            }
            Err(Fault::Name) => {
                self.tell(id, packet::notice("room.create.unacceptable_name"));
                return;
            }
            Err(Fault::Description) => {
                self.tell(id, packet::notice("room.create.unacceptable_description"));
                return;
            }
        };

        let user = account.id;
        let most = self.house.estate.rooms_for(account, now.seconds());
        let room = NewRoom {
            owner: user,
            owner_name: account.name.clone(),
            wish: Wish {
                category: granted.category,
                ..wish
            },
        };
        self.desk.ask(
            key(user),
            move |store| {
                let count = store.count_rooms(user)?;
                if count >= most {
                    return Ok(Founding::TooMany(count));
                }
                Ok(Founding::Founded {
                    room: store.create_room(&room, now.seconds())?,
                    name: room.wish.name,
                    has_to_choose: granted.has_to_choose,
                })
            },
            move |founding| Message::RoomFounded {
                id,
                founding: (founding, most),
            },
        );
    }

    /// It is known what became of a wish for a room.
    pub(super) fn room_founded(
        &mut self,
        id: ConnectionId,
        (founding, most): (Result<Founding, StoreError>, i32),
        now: Moment,
    ) {
        match founding {
            Ok(Founding::Founded {
                room,
                name,
                has_to_choose,
            }) => {
                if let Some(user) = self.user_on(id) {
                    self.strive(user, Goal::CreateRoom, now);
                }
                self.tell(id, packet::created(room, &name));
                if has_to_choose {
                    self.tell(id, packet::choose_category());
                }
            }
            Ok(Founding::TooMany(count)) => self.tell(id, packet::may_create(count, most)),
            Err(error) => tracing::error!(%error, "a room could not be made"),
        }
    }

    /// Somebody wants to be rid of a room, which has been looked up.
    pub(super) fn delete_room(
        &mut self,
        id: ConnectionId,
        room: &RoomRecord,
        standing: Standing,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        if standing.rights(room, &account.rank) != Rights::Owner {
            let about = [
                ("%roomname%", room.name.as_str()),
                ("%roomowner%", &room.owner_name),
            ];
            self.report_forgery(id, "scripter.warning.room.delete", &about, now);
            return;
        }

        let refusal = if account.is_safety_locked {
            Some((
                "generic.room.delete.safety_lock",
                "Your account has a safety lock. Unlock it before you delete a room.",
            ))
        } else if room.group.is_some() {
            Some((
                "generic.room.delete.group",
                "This room is the home room of a group and cannot be deleted. Delete the group first.",
            ))
        } else if standing.is_owner && account.home_room == room.id {
            Some((
                "generic.room.delete.home",
                "This is your home room and cannot be deleted. Choose another home room first.",
            ))
        } else {
            None
        };
        if let Some((name, otherwise)) = refusal {
            self.tell(id, alert(&self.texts.say(name, otherwise)));
            return;
        }

        // Nobody gets in from now on, and what is in it is only given back once everybody is out.
        if !self.deleted.insert(room.id) {
            return;
        }
        if self.is_open(room.id) {
            self.close_room(room.id, false);
        } else {
            self.stop_room(room.id);
            self.clear_away(room.id, now);
        }
    }

    /// Has everything in a room given back to its owners, and the room deleted. Nobody is in it.
    pub(super) fn clear_away(&self, room: i32, now: Moment) {
        let (catalogue, fauna) = (Arc::clone(&self.catalogue), self.fauna.clone());
        self.desk.ask(
            MOVABLES,
            move |store| {
                let mut cleared = Cleared::default();
                cleared.error = clear_away(
                    store,
                    room,
                    (&catalogue, &fauna),
                    now.seconds(),
                    &mut cleared,
                )
                .err();
                Ok(cleared)
            },
            move |cleared| Message::RoomDeleted {
                room,
                cleared: Box::new(cleared),
            },
        );
    }

    /// A room is gone, or at least what was in it.
    pub(super) fn room_deleted(
        &mut self,
        room: i32,
        cleared: Result<Cleared, StoreError>,
        now: Moment,
    ) {
        let cleared = cleared.unwrap_or_else(|error| Cleared {
            error: Some(error),
            ..Cleared::default()
        });
        self.withdraw_offer(room);
        let mut furniture: BTreeMap<i32, Vec<Item>> = BTreeMap::new();
        for item in cleared.belongings.furniture {
            furniture.entry(item.owner.id).or_default().push(item);
        }
        for items in furniture.into_values() {
            self.links_taken(&items);
            self.given_back(items);
        }
        for bot in cleared.belongings.bots {
            self.bot_entered(room, BotEntry::MovedOut(Box::new(bot)));
        }
        for pet in cleared.belongings.pets {
            self.pet_entered(room, PetEntry::MovedOut(Box::new(pet)), now);
        }

        if let Some((guild, withdrawn)) = cleared.guild {
            self.forget_guild(guild, withdrawn, false, now);
        }
        if let Some(error) = cleared.error {
            tracing::error!(room, %error, "it could not be deleted");
            self.deleted.remove(&room);
            self.torn_down(room, false, now);
            return;
        }
        self.torn_down(room, true, now);
        self.end_line(room);
        for session in self.sessions.values_mut() {
            let Some(guest) = session.guest() else {
                continue;
            };
            guest.account.favourites.retain(|&other| other != room);
            if guest.account.home_room == room {
                guest.account.home_room = 0;
                session.send(home(0, 0));
            }
        }
    }

    /// Somebody says what a room is to be listed under, which has been looked up.
    pub(super) fn classify_room(
        &self,
        id: ConnectionId,
        (room, standing): (&RoomRecord, Standing),
        category: i32,
        trade_mode: i32,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let rank = &guest.account.rank;
        if standing.rights(room, rank) != Rights::Owner
            || !may_classify(&self.directory, rank.id, category, trade_mode)
        {
            return;
        }
        let room = room.id;
        let change = Change::Listing {
            room,
            category,
            trade_mode,
        };
        self.change_room(id, change, move |store| {
            store.classify_room(room, category, trade_mode)
        });
    }

    /// Somebody wants to call a room home. The hotel does not look at whether there is one.
    fn set_home(&mut self, id: ConnectionId, room: i32) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        if guest.account.home_room == room {
            return;
        }
        guest.account.home_room = room;
        let user = guest.account.id;
        session.send(home(room, 0));
        self.desk
            .note(key(user), "what somebody calls home", move |store| {
                store.set_home(user, room)
            });
    }

    /// Somebody makes a room that there is one of their favourites, or no longer.
    pub(super) fn toggle_favourite(&mut self, id: ConnectionId, room: i32) {
        let care = self.house.estate;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let favourites = &mut guest.account.favourites;
        let is_one = !favourites.contains(&room);
        if is_one {
            let most = usize::try_from(care.favourites_for(&guest.account.rank)).unwrap_or(0);
            if favourites.len() >= most {
                return;
            }
            favourites.push(room);
        } else {
            favourites.retain(|&other| other != room);
        }
        let user = guest.account.id;
        self.write_down_favourite(user, room, is_one);
        self.tell(id, packet::favourite(room, is_one));
    }

    /// Somebody no longer wants a room among their favourites, whether there still is one or not.
    fn forget_favourite(&mut self, id: ConnectionId, room: i32) {
        let Some(guest) = self.guest_mut(id).filter(|_| room > 0) else {
            return;
        };
        let user = guest.account.id;
        let before = guest.account.favourites.len();
        guest.account.favourites.retain(|&other| other != room);
        if guest.account.favourites.len() < before {
            self.write_down_favourite(user, room, false);
        }
        self.tell(id, packet::favourite(room, false));
    }

    fn write_down_favourite(&self, user: i32, room: i32, is_one: bool) {
        self.desk
            .note(key(user), "somebody's favourites", move |store| {
                store.set_favourite(user, room, is_one)
            });
    }

    /// Somebody likes the room they are in: once, and not if it is their own.
    fn like(&mut self, id: ConnectionId, points: i32) {
        let Some(guest) = self.guest_mut(id).filter(|_| points == 1) else {
            return;
        };
        let user = guest.account.id;
        let Some(stay) = guest.stay_mut().filter(|stay| stay.may_like) else {
            return;
        };
        stay.may_like = false;
        let room = stay.room;
        let Some(score) = self.count_like(room) else {
            return;
        };
        // Whether they still may is looked up when they come back, by whoever writes this down.
        self.desk.note(key(user), "who likes a room", move |store| {
            store.like_room(room, user)
        });
        for other in self.people_in(room) {
            if let Some(stay) = self.guest(other).and_then(|guest| guest.stay()) {
                self.tell(other, packet::score(score, stay.may_like));
            }
        }
    }

    pub(super) fn tell(&self, id: ConnectionId, packet: Result<Packet, WriteError>) {
        if let Some(session) = self.sessions.get(&id) {
            session.send(packet);
        }
    }
}

/// Gives everything in a room back to its owners, but for the notes on the walls, and deletes the room.
/// What has been given back when something goes wrong is among the belongings.
fn clear_away(
    store: &dyn Store,
    room: i32,
    (catalogue, fauna): (&Catalogue, &Fauna),
    now: i64,
    cleared: &mut Cleared,
) -> Result<(), StoreError> {
    let belongings = &mut cleared.belongings;
    store.end_loans(room)?;
    let mut items = catalogue.items(store.furniture_in(room)?, now);
    items.retain(|item| item.definition.kind.nature != Nature::Note);
    for item in &mut items {
        // One that is taken out of a room shows nothing until it is somewhere again.
        if let Some(board) = &mut item.scores {
            Arc::make_mut(board).go_blank();
        }
    }
    let (away, outcome) = store.put_all_away(items);
    belongings.furniture.extend(away);
    outcome?;
    for lodger in store.bots_in(room)? {
        let mut bot = lodger.bot;
        bot.dance = 0;
        store.put_bot_away(&bot)?;
        belongings.bots.push(bot);
    }
    for lodging in store.pets_in(room, fauna)? {
        store.put_pet_away(&lodging.pet)?;
        belongings.pets.push(lodging.pet);
    }
    if let Some((_, guild)) = store.guild_of_room(room)?.filter(|&(_, guild)| guild > 0) {
        cleared.guild = Some((guild, raze(store, guild)?));
    }
    store.delete_room(room)
}
