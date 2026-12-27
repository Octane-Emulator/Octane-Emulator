//! What people do with horses.

use polaris_game::room::pet::Grooming;
use polaris_game::{Command, ItemId, PetId, VisitId};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::furniture::{Remains, StoredItem, packet};
use crate::session::HorseRequest;
use crate::store::StoreError;

/// Somebody was to have a saddle back.
#[derive(Debug)]
pub struct Unsaddled {
    /// Who.
    user: i32,
    /// The saddle.
    saddle: Result<Option<Vec<StoredItem>>, StoreError>,
}

impl Hotel {
    /// Somebody does something with a horse in the room they are in.
    pub(super) fn with_horse(&mut self, id: ConnectionId, horse: PetId, request: HorseRequest) {
        let Some((room, visit)) = self.whereabouts(id) else {
            return;
        };
        let grooming = match request {
            HorseRequest::Ride => Grooming::Ride,
            HorseRequest::OpenOrClose => Grooming::OpenOrClose,
            HorseRequest::Unsaddle => Grooming::Unsaddle(self.catalogue.first_like("horse_saddle")),
            HorseRequest::Use(item) => {
                let Some(guest) = self.guest_mut(id) else {
                    return;
                };
                // What they do not have with them may be in the room.
                if guest.furniture.get(item).is_none() {
                    Grooming::With(item)
                } else if let Some(sent) = guest.furniture.send(item, visit) {
                    Grooming::WithOwn(Box::new(sent))
                } else {
                    return;
                }
            }
        };
        self.tell_room(room, Command::Groom(visit, horse, grooming));
    }

    /// Something that somebody had with them is used up.
    pub(super) fn worn_out(&mut self, visit: VisitId, item: ItemId) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        if let Some(guest) = self.guest_mut(id) {
            guest.furniture.remove(item);
        }
        self.tell(id, packet::item_removed(item.get()));
    }

    /// Somebody gets a saddle that was on their horse.
    pub(super) fn saddle_off(&self, user: i32, article: i32) {
        if self.catalogue.article(article).is_none() {
            return;
        }
        let saddle = Remains {
            item: 0,
            is_gone: false,
            finder: user,
            prize: Some(article),
            state: String::new(),
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.empty_broken(&saddle),
            move |saddle| Message::Unsaddled(Unsaddled { user, saddle }),
        );
    }

    /// It is theirs.
    pub(super) fn unsaddled(&mut self, unsaddled: Unsaddled, now: Moment) {
        let user = unsaddled.user;
        let stored = unsaddled.saddle.unwrap_or_else(|error| {
            tracing::error!(user, %error, "a saddle is not back with its owner");
            None
        });
        let items = self
            .catalogue
            .items(stored.unwrap_or_default(), now.seconds());
        let Some(session) = self.session_of(user) else {
            return;
        };
        for item in items {
            session.send(packet::items_are_new([item.id].into_iter()));
            session.send(packet::out_of_date());
            if let Some(guest) = session.guest() {
                guest.furniture.add(item);
            }
        }
    }
}
