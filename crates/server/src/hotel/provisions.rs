//! What boxes want of the hotel: furniture that is not there yet, videos, an advertisement, and to send people
//! elsewhere.

use std::time::{Duration, Instant};

use polaris_game::furniture::Mount;
use polaris_game::furniture::wired::Advert;
use polaris_game::{
    Bequest, Command, Dispatch, Entrance, Exit, Item, ItemId, OtherRoom, Provision, Stock, VisitId,
    WiredCommand,
};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::command::packet::forward;
use crate::furniture::StoredItem;
use crate::furniture::packet::{item_removed, out_of_date};
use crate::room::{Access, RoomRecord, Standing, door};
use crate::store::StoreError;

/// How often a box may send somebody to another room.
const BETWEEN_ERRANDS: Duration = Duration::from_secs(2);

/// For how long it is remembered how somebody is to come into a room.
const REMEMBERED_FOR: Duration = Duration::from_secs(16);

/// How many times furniture may be on its way to somebody. A box that goes off faster than the database can answer
/// gives them no more.
const MOST_PARCELS: u8 = 8;

/// How somebody is to come into a room that a box has sent them to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Expected {
    /// The room.
    pub(crate) room: i32,
    /// How they come in.
    pub(crate) by: Entrance,
    /// Until when.
    pub(crate) until: Instant,
}

/// The rooms people are to go to, each with what they are to it.
type Ways = Vec<(VisitId, Box<RoomRecord>, Standing)>;

impl Hotel {
    /// A box in a room wants something.
    pub(super) fn provide(&mut self, room: i32, provision: Provision, now: Moment) {
        match provision {
            Provision::Make(stock) => self.have_made(room, stock),
            Provision::Return(item) => self.come_back(room, *item),
            Provision::Endow(bequest) => self.endow_all(&bequest),
            Provision::Broadcast(video) => self.show_video(room, video.as_deref()),
            Provision::Advertise(advert) => self.advertise(room, advert, now),
            Provision::SendOff(dispatch) => self.dispatch(room, dispatch, now),
        }
    }

    /// Has furniture made for the owner of a room, which waits for it.
    fn have_made(&self, room: i32, stock: Stock) {
        let open = self.open.get(&room);
        let Some(open) = open.filter(|open| open.closing.is_none()) else {
            return;
        };
        let owner = open.record.owner_id;
        self.desk.ask(
            MOVABLES,
            move |store| store.make_furniture(owner, stock.article, stock.amount),
            move |made| Message::Made { room, stock, made },
        );
    }

    /// What a box wants is made, if it could be. It was to be in that room and nowhere else: if the room is closed by
    /// now, or about to be, it is no more.
    pub(super) fn put_out(
        &self,
        room: i32,
        stock: Stock,
        made: Result<Vec<StoredItem>, StoreError>,
        now: Moment,
    ) {
        let made = made.unwrap_or_else(|error| {
            tracing::error!(room, %error, "what a box wants is not made");
            Vec::new()
        });
        let open = self.open.get(&room);
        // One that is closing hears nothing any more. Nor does any once the hotel is closing.
        if self.is_over || open.is_none_or(|open| open.closing.is_some()) {
            for item in made {
                self.desk
                    .note(MOVABLES, "furniture without a room", move |store| {
                        store.discard(ItemId::new(item.id))
                    });
            }
            return;
        }
        let items = self.catalogue.items(made, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        let is_for_the_floor = |item: &Item| item.definition.mount == Mount::Floor;
        let items = items.into_iter().filter(is_for_the_floor).collect();
        let command = WiredCommand::PutOut(items, stock.square, stock.facing);
        self.tell_room(room, Command::Wired(command));
    }

    /// A piece of furniture is out of a room, and back with its owner as if they had taken it.
    fn come_back(&mut self, room: i32, item: Item) {
        let article = item.definition.id;
        self.links_taken([&item]);
        self.back_with_owner(item, true);
        self.disc_moved(room, Some(article));
    }

    /// Gives people furniture, or takes it from them.
    fn endow_all(&mut self, bequest: &Bequest) {
        for &user in &bequest.users {
            if bequest.is_taken {
                self.take_furniture_from(user, bequest);
            } else {
                self.give_furniture_to(user, bequest);
            }
        }
    }

    fn give_furniture_to(&mut self, user: i32, bequest: &Bequest) {
        if !self.connections.contains_key(&user) || !self.handouts.expect_parcel(user, MOST_PARCELS)
        {
            return;
        }
        let (article, amount) = (bequest.article, bequest.amount);
        self.ask_then(
            MOVABLES,
            move |store| store.make_furniture(user, article, amount),
            move |hotel, made, now| {
                hotel.handouts.parcel_came(user);
                match made {
                    Ok(made) if !made.is_empty() => hotel.hand_furniture(user, made, now),
                    Ok(_) => {}
                    Err(error) => tracing::error!(user, article, %error, "a box gives nothing"),
                }
            },
        );
    }

    /// Takes copies of an article from somebody, those of limited editions last.
    fn take_furniture_from(&mut self, user: i32, bequest: &Bequest) {
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        let held = guest.furniture.look();
        let held = held.filter(|item| item.definition.id == bequest.article);
        let mut held: Vec<_> = held.map(|item| (item.limited.is_some(), item.id)).collect();
        held.sort_unstable();
        let held = held.into_iter().take(bequest.amount.into());
        let taken = held.filter_map(|(_, id)| guest.furniture.discard(id));
        let taken: Vec<Item> = taken.collect();
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        if taken.is_empty() {
            return;
        }
        for item in &taken {
            self.tell(id, item_removed(item.shown_id()));
        }
        self.tell(id, out_of_date());
        let items: Vec<ItemId> = taken.iter().map(|item| item.id).collect();
        self.ask_then(
            MOVABLES,
            move |store| store.take_furniture(user, &items),
            move |hotel, released, now| match released {
                Ok(Some(released)) => {
                    hotel.links_taken(&taken);
                    // What was in chests is somebody's yet.
                    for (owner, emptied) in released {
                        hotel.chest_released(owner, emptied, now);
                    }
                }
                Ok(None) => hotel.not_taken(user, taken),
                Err(error) => {
                    tracing::error!(user, %error, "a box takes nothing");
                    hotel.not_taken(user, taken);
                }
            },
        );
    }

    /// Somebody still has what a box was to take from them.
    fn not_taken(&mut self, user: i32, items: Vec<Item>) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        for item in items {
            // Whoever has come anew meanwhile may have it already.
            if guest.furniture.get(item.id).is_none() {
                guest.furniture.add(item);
            }
        }
        self.tell(id, out_of_date());
    }

    /// Advertises a room, unless it is already. The database is only asked if that is not known.
    fn advertise(&mut self, room: i32, advert: Advert, now: Moment) {
        let now = now.seconds();
        if let Some(open) = self.open.get_mut(&room) {
            if open.advertised_until.is_none_or(|until| until > now) {
                return;
            }
            open.advertised_until = None;
        }
        self.ask_then(
            MOVABLES,
            move |store| store.advertise(room, &advert, now),
            move |hotel, until, _| {
                let until = until.unwrap_or_else(|error| {
                    tracing::error!(room, %error, "it is not advertised");
                    0
                });
                if let Some(open) = hotel.open.get_mut(&room) {
                    open.advertised_until = Some(until);
                }
            },
        );
    }

    /// Finds out where people are to go.
    fn dispatch(&mut self, room: i32, dispatch: Dispatch, now: Moment) {
        let Dispatch { visits, by, or_to } = dispatch;
        let Some(by) = by else {
            if let Some(to) = or_to {
                self.send_to_other_room(room, &visits, to, now);
            }
            return;
        };
        self.ask_then(
            MOVABLES,
            move |store| store.leads_to(by),
            move |hotel, to, now| {
                let to = to.unwrap_or_else(|error| {
                    tracing::error!(%error, "it is not known where a teleporter leads");
                    None
                });
                match (to, or_to) {
                    (Some((there, to)), _) if there == room => {
                        hotel.send_within(room, &visits, to, now);
                    }
                    (Some((there, to)), _) => {
                        hotel.ask_the_way(room, &visits, (there, Entrance::Teleporter(to)), now);
                    }
                    (None, Some(to)) => hotel.send_to_other_room(room, &visits, to, now),
                    (None, None) => {}
                }
            },
        );
    }

    fn send_to_other_room(&mut self, room: i32, visits: &[VisitId], to: OtherRoom, now: Moment) {
        // Whoever is there already stays where they are.
        if to.room != room {
            let by = if to.is_by_link {
                Entrance::Link
            } else {
                Entrance::Door
            };
            self.ask_the_way(room, visits, (to.room, by), now);
        }
    }

    /// Those of some people who may be sent somewhere again, and are in the room yet.
    fn ready_to_go(&mut self, room: i32, visits: &[VisitId], now: Moment) -> Vec<(VisitId, i32)> {
        let mut ready = Vec::new();
        for &visit in visits {
            let there = self.visits.get(&visit).filter(|there| there.room == room);
            let Some((id, user)) = there.map(|there| (there.id, there.user)) else {
                continue;
            };
            if let Some(guest) = self.guest_mut(id)
                && guest
                    .sent_at
                    .is_none_or(|at| now.instant.saturating_duration_since(at) >= BETWEEN_ERRANDS)
            {
                guest.sent_at = Some(now.instant);
                ready.push((visit, user));
            }
        }
        ready
    }

    /// The teleporter leads to one in the same room.
    fn send_within(&mut self, room: i32, visits: &[VisitId], to: ItemId, now: Moment) {
        for (visit, _) in self.ready_to_go(room, visits, now) {
            let command = WiredCommand::SendOff(visit, Exit::Here(to));
            self.tell_room(room, Command::Wired(command));
        }
    }

    fn ask_the_way(
        &mut self,
        room: i32,
        visits: &[VisitId],
        (to, by): (i32, Entrance),
        now: Moment,
    ) {
        let ready = self.ready_to_go(room, visits, now);
        if ready.is_empty() {
            return;
        }
        let at = now.seconds();
        self.ask_then(
            MOVABLES,
            move |store| {
                let mut ways = Ways::new();
                for (visit, user) in ready {
                    let Some((record, standing)) = store.room(to, user, at)? else {
                        break;
                    };
                    ways.push((visit, Box::new(record), standing));
                }
                Ok::<_, StoreError>(ways)
            },
            move |hotel, ways, now| match ways {
                Ok(ways) => hotel.let_go(room, &ways, by, now),
                Err(error) => {
                    tracing::error!(to, %error, "it is not known where a box sends people");
                }
            },
        );
    }

    /// Lets those go who get into the other room as far as is known. Whether its door opens to them is seen there.
    fn let_go(&mut self, room: i32, ways: &Ways, by: Entrance, now: Moment) {
        for (visit, to, standing) in ways {
            let there = self.visits.get(visit).filter(|there| there.room == room);
            let Some(id) = there.map(|there| there.id) else {
                continue;
            };
            if !self.may_go(id, to, *standing, now) {
                continue;
            }
            let packet = match forward(to.id) {
                Ok(packet) => packet,
                Err(error) => {
                    tracing::error!(%error, "nobody can be sent to a room");
                    return;
                }
            };
            if let Some(guest) = self.guest_mut(id) {
                guest.expected = now
                    .instant
                    .checked_add(REMEMBERED_FOR)
                    .map(|until| Expected {
                        room: to.id,
                        by,
                        until,
                    });
            }
            let command = WiredCommand::SendOff(*visit, Exit::Away(packet));
            self.tell_room(room, Command::Wired(command));
        }
    }

    /// Whether somebody may go to a room: they are not banned from it, and see that it is there.
    fn may_go(
        &self,
        id: ConnectionId,
        to: &RoomRecord,
        mut standing: Standing,
        now: Moment,
    ) -> bool {
        let Some(guest) = self.guest(id) else {
            return false;
        };
        let mut access = to.access;
        if let Some(open) = self.open.get(&to.id) {
            open.amend(guest.account.id, &mut standing, now.seconds());
            access = open.record.access;
        }
        let rank = &guest.account.rank;
        !self.deleted.contains(&to.id)
            && !door::is_barred(rank, standing)
            && (access != Access::Invisible || door::has_key(rank, standing))
    }
}
