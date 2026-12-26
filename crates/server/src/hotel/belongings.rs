//! What people have that is in no room, from when they come in.

use std::sync::Arc;

use polaris_game::{Bot, Item};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::store::StoreError;

/// Everything somebody has that is in no room.
#[derive(Debug, Default)]
pub struct Belongings {
    /// Their furniture.
    pub furniture: Vec<Item>,
    /// Their bots.
    pub bots: Vec<Bot>,
}

impl Hotel {
    /// Has it looked up what somebody has.
    pub(super) fn read_belongings(&self, id: ConnectionId, user: i32, now: Moment) {
        let catalogue = Arc::clone(&self.catalogue);
        self.desk.ask(
            MOVABLES,
            move |store| {
                Ok(Belongings {
                    furniture: catalogue.items(store.furniture_of(user)?, now.seconds()),
                    bots: store.bots_of(user)?,
                })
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
            guest.bots.is_to_be_read_again(),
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
        belongings: Result<Belongings, StoreError>,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let belongings = match belongings {
            Ok(belongings) => belongings,
            Err(error) => {
                tracing::error!(user = guest.account.id, %error, "what they have is not known");
                guest.furniture.lose();
                guest.bots.lose();
                return;
            }
        };
        let furniture_is_awaited = guest.furniture.fill(belongings.furniture);
        let bots_are_awaited = guest.bots.fill(belongings.bots);
        if furniture_is_awaited {
            self.show_furniture(id);
        }
        if bots_are_awaited {
            self.show_bots(id);
        }
    }
}
