//! Finding a room to go to.

use std::collections::HashMap;
use std::sync::Arc;

use octane_game::Rights;
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::account::packet::home_of;
use crate::command::packet::{alert, forward};
use crate::navigator::older::{self, Around, Listed, Older};
use crate::navigator::{
    Browser, MOST_SEARCHES, Results, Saved, Seeker, Shelf, Shown, Window, browse, is_same, packet,
};
use crate::room::Access;
use crate::session::{Guest, NavigatorRequest, Stay};
use crate::store::StoreError;

/// Whoever holds this gets into every room.
const ENTERS_ANY_ROOM: &str = "acc_enteranyroom";
/// Whoever holds this may do in rooms of others what their owners may.
const OWNS_ANY_ROOM: &str = "acc_anyroomowner";

/// The tabs that show where somebody's friends are.
const SHOW_FRIENDS: [&str; 2] = ["myworld_view", "with_friends"];

/// Whether hidden rooms are shown to somebody.
fn sees_hidden(guest: &Guest) -> bool {
    let rank = &guest.account.rank;
    rank.holds(OWNS_ANY_ROOM) || rank.holds(ENTERS_ANY_ROOM)
}

impl Hotel {
    /// A client asks something of the navigator.
    pub(super) fn navigate(&mut self, id: ConnectionId, request: NavigatorRequest, now: Moment) {
        match request {
            NavigatorRequest::Open => self.open_navigator(id),
            NavigatorRequest::ShowWindow => self.show_navigator_window(id),
            NavigatorRequest::Categories => self.list_categories(id),
            NavigatorRequest::CountPeople => self.count_categories(id),
            NavigatorRequest::Browse { view, text } => self.browse(id, view, text, now),
            NavigatorRequest::KeepWindow(window) => self.keep_window(id, window),
            NavigatorRequest::DrawBlock(block, mode) => {
                self.keep_block(id, &block, |shown| shown.mode = mode);
            }
            NavigatorRequest::FoldBlock(block, is_closed) => {
                self.keep_block(id, &block, |shown| shown.is_closed = is_closed);
            }
            NavigatorRequest::KeepSearch { view, text } => self.keep_search(id, view, text),
            NavigatorRequest::ForgetSearch(search) => self.forget_search(id, search),
            NavigatorRequest::GoTo(text) => self.go_to_named(id, text, now),
            NavigatorRequest::List(what) => self.list_rooms(id, what, now),
            NavigatorRequest::Hop { heading, home } => self.hop(id, (heading, home), now),
            NavigatorRequest::Suggest(what) => self.suggest_room(id, &what, now),
        }
    }

    /// A client opens its navigator, and is told all but what rooms there are.
    fn open_navigator(&self, id: ConnectionId) {
        let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) else {
            return;
        };
        let personal = &guest.account.navigator;
        for packet in [
            packet::window(&personal.window),
            packet::tabs(),
            packet::lifted(&self.directory.lifted),
            packet::folding(),
            packet::searches(&personal.searches),
            packet::events(&self.house.navigator.events),
        ] {
            session.send(packet);
        }
        self.count_categories(id);
    }

    /// A client wants to know where its navigator is.
    fn show_navigator_window(&self, id: ConnectionId) {
        if let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) {
            session.send(packet::window(&guest.account.navigator.window));
            session.send(packet::events(&self.house.navigator.events));
        }
    }

    /// A client wants to know what rooms can be put under.
    fn list_categories(&self, id: ConnectionId) {
        if let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) {
            let categories = self.directory.categories_for(guest.account.rank.id);
            session.send(packet::categories(&categories));
        }
    }

    /// A client wants to know how many people there are in the rooms of each category.
    fn count_categories(&self, id: ConnectionId) {
        if let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) {
            let categories = self.directory.categories_for(guest.account.rank.id);
            let people_in = |category| {
                self.crowds()
                    .filter(|(_, room, _)| room.record.category == category)
                    .fold(0_i32, |sum, (_, _, people)| sum.saturating_add(people))
            };
            session.send(packet::people(&categories, people_in));
        }
    }

    /// Somebody opens a tab, or looks for something in it.
    fn browse(&self, id: ConnectionId, view: String, text: String, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let browser = Browser {
            rank: account.rank.id,
            sees_hidden: sees_hidden(guest),
            personal: account.navigator.clone(),
        };
        let mut seeker = self.seeker(guest, now);
        if SHOW_FRIENDS.contains(&view.as_str()) {
            let people = self.connections.iter();
            seeker.whereabouts = people
                .filter_map(|(&user, &id)| Some((user, self.whereabouts(id)?.0)))
                .collect();
        }
        let directory = Arc::clone(&self.directory);
        let care = self.house.navigator.clone();
        self.desk.ask(
            key(account.id),
            move |store| {
                browse(&browser, &directory, &care, &view, &text, |shelf| {
                    store.shelf(&shelf, &seeker)
                })
            },
            move |results| Message::Browsed { id, results },
        );
    }

    /// It is known what there is in the tab somebody has opened.
    pub(super) fn browsed(
        &self,
        id: ConnectionId,
        results: Result<Option<Results>, StoreError>,
        now: Moment,
    ) {
        let results = match results {
            Ok(Some(results)) => results,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(%error, "nobody knows what rooms there are");
                return;
            }
        };
        if let Some(session) = self.sessions.get(&id)
            && session.who().is_some()
        {
            session.send(packet::results(&results, now.seconds()));
        }
    }

    /// Somebody, as whoever looks for a room.
    pub(super) fn seeker(&self, guest: &Guest, now: Moment) -> Seeker {
        let is_at_home = |stay: &&Stay| stay.rights != Rights::None;
        Seeker {
            user: guest.account.id,
            owns_any: guest.account.rank.holds(OWNS_ANY_ROOM),
            at_home_in: guest.stay().filter(is_at_home).map(|stay| stay.room),
            now: now.seconds(),
            crowds: self
                .crowds()
                .map(|(room, _, people)| (room, people))
                .collect(),
            whereabouts: HashMap::new(),
        }
    }

    /// An older client wants a list.
    fn list_rooms(&self, id: ConnectionId, what: Older, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let mut around = Around::default();
        match &what {
            Older::FriendsHere | Older::FriendsOwn => {
                let friends = guest.account.friends.friends.keys().copied();
                around.friends = friends.filter(|&user| self.presence(user).0).collect();
                let connections = around.friends.iter();
                around.rooms = connections
                    .filter_map(|user| Some(self.whereabouts(*self.connections.get(user)?)?.0))
                    .collect();
            }
            Older::Named(text) => {
                around.owner = older::owner_in(text).and_then(|name| self.whoever_is_called(name));
            }
            _ => {}
        }
        let (seeker, sees_hidden) = (self.seeker(guest, now), sees_hidden(guest));
        let directory = Arc::clone(&self.directory);
        self.ask_then(
            key(seeker.user),
            move |store| {
                older::list(&what, (&around, sees_hidden), &directory, |shelf| {
                    store.shelf(&shelf, &seeker)
                })
            },
            move |hotel, listed: Result<Listed, StoreError>, now| match listed {
                Ok(listed) => hotel.tell(id, packet::listed(&listed, now.seconds())),
                Err(error) => tracing::error!(%error, "nobody knows what rooms there are"),
            },
        );
    }

    /// Whoever is in and has this name.
    fn whoever_is_called(&self, name: &str) -> Option<i32> {
        let accounts = self.connections.values();
        accounts
            .filter_map(|&id| self.guest(id))
            .map(|guest| &guest.account)
            .find(|account| is_same(&account.name, name))
            .map(|account| account.id)
    }

    /// Somebody wants to go to a room they know the number or the name of.
    fn go_to_named(&self, id: ConnectionId, text: String, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let seeker = self.seeker(guest, now);
        self.ask_then(
            key(seeker.user),
            move |store| older::meant(&text, |shelf| store.shelf(&shelf, &seeker)),
            move |hotel, room: Result<Option<i32>, StoreError>, _| match room {
                Ok(Some(room)) => hotel.tell(id, forward(room)),
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "nobody knows which room is meant"),
            },
        );
    }

    /// Somebody wants to go to any of the hotel's own rooms, or of those under one heading, that is not full.
    fn hop(&self, id: ConnectionId, (heading, home): (i32, i32), now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (seeker, sees_hidden) = (self.seeker(guest, now), sees_hidden(guest));
        let publics = self.directory.publics.iter();
        let publics = publics.filter(|public| heading <= 0 || public.id == heading);
        let rooms: Vec<i32> = publics.flat_map(|public| public.rooms.clone()).collect();
        self.ask_then(
            key(seeker.user),
            move |store| store.shelf(&Shelf::These(rooms), &seeker),
            move |hotel, rooms, _| {
                let rooms = rooms.unwrap_or_else(|error| {
                    tracing::error!(%error, "nobody knows which rooms are full");
                    Vec::new()
                });
                let rooms = rooms.iter().filter(|room| {
                    // One that is hidden would let nobody in, and not say so.
                    let is_open = sees_hidden || room.access != Access::Invisible;
                    is_open && room.people < room.max_users
                });
                let rooms: Vec<i32> = rooms.map(|room| room.id).collect();
                let any = i32::try_from(rooms.len()).map(crate::prize::luck());
                let any = any.ok().and_then(|any| usize::try_from(any).ok());
                let room = rooms.iter().find(|&&room| room == home);
                hotel.tell(
                    id,
                    match room.or_else(|| rooms.get(any?)) {
                        Some(&room) => forward(room),
                        None => alert("${navigator.noroomsfound}"),
                    },
                );
            },
        );
    }

    /// Somebody has moved their navigator.
    fn keep_window(&mut self, id: ConnectionId, window: Window) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        if guest.account.navigator.window == window {
            return;
        }
        guest.account.navigator.window = window;
        let user = guest.account.id;
        self.desk
            .note(key(user), "where their navigator is", move |store| {
                store.keep_window(user, &window)
            });
    }

    /// Somebody wants a block of their navigator otherwise.
    fn keep_block(&mut self, id: ConnectionId, block: &str, change: impl FnOnce(&mut Shown)) {
        let block = self.directory.saved_as(block).to_owned();
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let Some(shown) = guest.account.navigator.set(&block, change) else {
            return;
        };
        let user = guest.account.id;
        self.desk
            .note(key(user), "how they have their navigator", move |store| {
                store.keep_block(user, &block, shown)
            });
    }

    pub(super) fn show_searches(&self, id: ConnectionId) {
        if let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) {
            session.send(packet::searches(&guest.account.navigator.searches));
        }
    }

    /// Somebody wants to keep a search.
    fn keep_search(&self, id: ConnectionId, view: String, text: String) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if guest.account.navigator.searches.len() >= MOST_SEARCHES {
            self.show_searches(id);
            return;
        }
        let user = guest.account.id;
        self.desk.ask(
            key(user),
            move |store| {
                let id = store.keep_search(user, &view, &text)?;
                Ok(Saved { id, view, text })
            },
            move |search| Message::SearchKept { id, search },
        );
    }

    /// The search has been written down.
    pub(super) fn search_kept(&mut self, id: ConnectionId, search: Result<Saved, StoreError>) {
        match search {
            Ok(search) => {
                if let Some(guest) = self.guest_mut(id) {
                    guest.account.navigator.searches.push(search);
                }
            }
            Err(error) => tracing::error!(%error, "a search could not be kept"),
        }
        self.show_searches(id);
    }

    /// Somebody does not want to keep a search any longer.
    fn forget_search(&mut self, id: ConnectionId, search: i32) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let searches = &mut guest.account.navigator.searches;
        let Some(at) = searches.iter().position(|kept| kept.id == search) else {
            return;
        };
        searches.remove(at);
        let user = guest.account.id;
        self.desk
            .note(key(user), "a search they are done with", move |store| {
                store.forget_search(user, search)
            });
        self.show_searches(id);
    }

    /// Somebody leaves it to the hotel where they go.
    fn suggest_room(&self, id: ConnectionId, what: &str, now: Moment) {
        let (Some(session), Some(guest)) = (self.sessions.get(&id), self.guest(id)) else {
            return;
        };
        if what == "random_friending_room" {
            self.find_meeting_place(id, false, now);
        } else if what.eq_ignore_ascii_case("predefined_noob_lobby") {
            session.send(forward(self.house.navigator.lobby));
        } else {
            session.send(home_of(&guest.account));
        }
    }

    /// Looks for a room to meet people in. `is_told` is whether they hear as well that there is one.
    pub(super) fn find_meeting_place(&self, id: ConnectionId, is_told: bool, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let here = guest.stay().map(|stay| stay.room);
        let rooms: Vec<i32> = self
            .crowds()
            .filter(|&(room, open, people)| people < open.record.max_users && Some(room) != here)
            .map(|(room, _, _)| room)
            .collect();
        let categories = self.directory.categories_for(guest.account.rank.id);
        let categories: Vec<i32> = categories.iter().map(|category| category.id).collect();
        let user = guest.account.id;
        self.desk.ask(
            key(user),
            move |store| store.welcoming(&rooms, &categories, user, now.seconds()),
            move |room| Message::MeetingPlaceFound { id, is_told, room },
        );
    }

    /// A room to meet people in has been looked for.
    pub(super) fn meeting_place_found(
        &self,
        id: ConnectionId,
        is_told: bool,
        room: Result<Option<i32>, StoreError>,
    ) {
        let room = room.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody knows where to meet people");
            None
        });
        if is_told || room.is_none() {
            self.tell(id, packet::meeting_place(room.is_some()));
        }
        if let Some(room) = room {
            self.tell(id, forward(room));
        }
    }
}
