//! Wallpaper, floors and what is outside the window: putting them up and taking them off.

use octane_game::furniture::Item;
use octane_game::{ItemId, Rights, Step};
use octane_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message};
use crate::furniture::packet::item_removed;
use crate::room::{Papers, Surface, packet};
use crate::session::Session;
use crate::store::StoreError;

/// Whoever holds this may decorate rooms of others.
const DECORATES: &str = "acc_placefurni";

/// A paper that is to be put up, or taken off.
#[derive(Debug)]
pub struct Papering {
    /// Who does that.
    user: i32,
    /// In which room.
    room: i32,
    /// Where.
    surface: Surface,
    /// What is there then.
    paper: String,
    /// What it comes from, unless one is taken off.
    from: Option<Item>,
}

/// What clients put up where there is no paper. They have to be told of it by its number, for they would show a bare
/// colour otherwise.
const fn bare(surface: Surface) -> &'static str {
    match surface {
        Surface::Wall => "201",
        Surface::Floor => "111",
        Surface::Landscape => Papers::NONE,
    }
}

/// What putting one up counts for.
const fn achievement(surface: Surface) -> &'static str {
    match surface {
        Surface::Wall => "RoomDecoWallpaper",
        Surface::Floor => "RoomDecoFloor",
        Surface::Landscape => "RoomDecoLandscape",
    }
}

impl Hotel {
    /// The room somebody is in, if they may decorate it.
    fn decorates(&self, id: ConnectionId) -> Option<i32> {
        let guest = self.guest(id)?;
        let stay = guest.stay()?;
        let may = stay.rights != Rights::None || guest.account.rank.holds(DECORATES);
        may.then_some(stay.room)
    }

    /// Somebody puts up a paper of theirs in the room they are in, which uses it up.
    pub(super) fn hang_paper(&mut self, id: ConnectionId, item: ItemId) {
        let tries_out = self
            .guest(id)
            .is_some_and(|guest| guest.account.builds_nothing());
        let Some(room) = self.decorates(id).filter(|_| !tries_out) else {
            return;
        };
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else { return };
        if guest.account.builds_nothing() {
            return;
        }
        let Some(paper) = guest.furniture.get(item) else {
            if guest.furniture.is_known() {
                session.send(item_removed(item.get()));
            }
            return;
        };
        let Some(surface) = Surface::of(&paper.definition.name) else {
            return;
        };
        // It would stay up for good, long after the rent is over.
        if paper.rented_for >= 0 {
            let text = self.texts.say(
                "room.paper.rented",
                "This is only rented. You can put up what you have bought.",
            );
            return self.put_before(id, &text);
        }
        let Some(from) = guest.furniture.discard(item) else {
            return;
        };
        let user = guest.account.id;
        self.put_paper(Papering {
            user,
            room,
            surface,
            paper: from.state.clone(),
            from: Some(from),
        });
    }

    /// Somebody takes the paper off something in the room they are in. It is gone.
    pub(super) fn strip_paper(&self, id: ConnectionId, surface: Option<Surface>) {
        let (Some(surface), Some(room), Some(user)) =
            (surface, self.decorates(id), self.user_on(id))
        else {
            return;
        };
        let open = self.open.get(&room);
        if open.is_some_and(|open| open.record.papers.on(surface) != Papers::NONE) {
            self.put_paper(Papering {
                user,
                room,
                surface,
                paper: Papers::NONE.to_owned(),
                from: None,
            });
        }
    }

    /// Has it written down. All of these are one clerk's, so that the last one is the one that stays.
    fn put_paper(&self, papering: Papering) {
        let (room, surface, paper) = (papering.room, papering.surface, papering.paper.clone());
        let spent = papering.from.as_ref();
        let spent = spent.map(|item| (item.id.get(), papering.user));
        self.desk.ask(
            MOVABLES,
            move |store| store.put_paper(room, (surface, &paper), spent),
            move |done| Message::Papered(Box::new(papering), done),
        );
    }

    /// It is written down, if it could be.
    pub(super) fn papered(&mut self, papering: Papering, done: Result<bool, StoreError>) {
        let Papering {
            user,
            room,
            surface,
            paper,
            from,
        } = papering;
        let item = from.as_ref().map(|item| item.id.get());
        let is_up = match done {
            Ok(is_up) => is_up,
            Err(error) => {
                tracing::error!(user, room, %error, "a paper is not changed");
                // They still have it.
                if let (Some(guest), Some(from)) = (self.guest_called(user), from) {
                    guest.furniture.add(from);
                }
                return;
            }
        };
        if is_up {
            self.show_paper(room, (surface, &paper), item.is_none());
        }
        let Some(item) = item else { return };
        if is_up {
            self.achieve(user, achievement(surface), Step::By(1));
        }
        // It is gone in either case.
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, item_removed(item));
        }
    }

    /// Everybody in a room, and whoever comes into it, sees this from now on.
    fn show_paper(&mut self, room: i32, (surface, paper): (Surface, &str), is_bare: bool) {
        if let Some(open) = self.open.get_mut(&room) {
            open.record.papers.put(surface, paper.to_owned());
        }
        for guest in self.sessions.values_mut().filter_map(Session::guest) {
            guest.place.put_paper(room, surface, paper);
        }
        let shown = if is_bare { bare(surface) } else { paper };
        self.tell_each(self.people_in(room), &packet::paper(surface, shown));
    }
}
