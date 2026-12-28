//! What people have that is in no room, from when they come in.

use std::sync::Arc;

use polaris_game::{Bot, Item, Pet};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::renting::let_rents_run;
use super::{Hotel, Message, Moment};
use crate::badge::Badge;
use crate::market::Offer;
use crate::session::Session;
use crate::store::StoreError;

/// Everything somebody has that is in no room.
#[derive(Debug, Default)]
pub struct Belongings {
    /// Their furniture.
    pub furniture: Vec<Item>,
    /// What they have put up for sale.
    pub offers: Vec<Offer>,
    /// Their bots.
    pub bots: Vec<Bot>,
    /// Their pets.
    pub pets: Vec<Pet>,
    /// Their badges.
    pub badges: Vec<Badge>,
}

impl Hotel {
    /// Has it looked up what somebody has.
    pub(super) fn read_belongings(&self, id: ConnectionId, user: i32, now: Moment) {
        let (catalogue, fauna) = (Arc::clone(&self.catalogue), self.fauna.clone());
        self.desk.ask(
            MOVABLES,
            move |store| {
                Ok(Box::new(Belongings {
                    furniture: catalogue.items(store.furniture_of(user)?, now.seconds()),
                    offers: store.offers_of(user)?,
                    bots: store.bots_of(user)?,
                    pets: store.pets_of(user, &fauna)?,
                    badges: store.badges_of(user)?,
                }))
            },
            move |belongings| Message::BelongingsRead { id, belongings },
        );
    }

    /// The same once more, if it could not be read before: it may be now.
    pub(super) fn read_belongings_again(&mut self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let is_lost = [
            guest.furniture.is_to_be_read_again(),
            guest.stall.is_to_be_read_again(),
            guest.bots.is_to_be_read_again(),
            guest.pets.is_to_be_read_again(),
        ];
        if is_lost.contains(&true) {
            let user = guest.account.id;
            self.read_belongings(id, user, now);
        }
    }

    /// What somebody has is known.
    pub(super) fn belongings_read(
        &mut self,
        id: ConnectionId,
        belongings: Result<Box<Belongings>, StoreError>,
    ) {
        let studio = &self.studio;
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let belongings = match belongings {
            Ok(belongings) => belongings,
            Err(error) => {
                tracing::error!(user = guest.account.id, %error, "what they have is not known");
                guest.furniture.lose();
                guest.stall.lose();
                guest.bots.lose();
                guest.pets.lose();
                return;
            }
        };
        let furniture = belongings.furniture.iter();
        studio.show(furniture.map(|item| &item.definition));
        let_rents_run(guest, Moment::now());
        let furniture_is_awaited = guest.furniture.fill(belongings.furniture);
        let offers_are_awaited = guest.stall.fill(belongings.offers);
        let bots_are_awaited = guest.bots.fill(belongings.bots);
        let pets_are_awaited = guest.pets.fill(belongings.pets);
        guest.compare_badges(belongings.badges);
        if furniture_is_awaited {
            self.show_furniture(id);
        }
        if offers_are_awaited {
            self.show_own_offers(id, Moment::now().seconds());
        }
        if bots_are_awaited {
            self.show_bots(id);
        }
        if pets_are_awaited {
            self.show_pets(id);
        }
    }
}
