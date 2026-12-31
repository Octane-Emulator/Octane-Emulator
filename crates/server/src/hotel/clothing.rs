//! Clothing that comes as furniture, and goes into wardrobes.

use octane_game::furniture::Item;
use octane_game::{Command, VisitId};
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::ledger::MOVABLES;
use super::{Hotel, Message};
use crate::clothing::packet;
use crate::store::StoreError;

/// Somebody was to have some clothing in their wardrobe.
#[derive(Debug)]
pub struct Redeeming {
    /// Who.
    pub user: i32,
    /// Which.
    pub cloth: i32,
    /// The room with what it was in.
    pub room: i32,
    /// What that was.
    pub item: octane_game::ItemId,
}

impl Hotel {
    /// Shows somebody which clothing that is sold they may wear.
    pub(super) fn show_wardrobe(&self, id: ConnectionId) {
        if let Some(guest) = self.guest(id) {
            self.tell(id, self.wardrobe_of(&guest.account));
        }
    }

    /// Somebody wants what is in something of theirs in their wardrobe.
    pub(super) fn redeem_clothing(&self, visit: VisitId, item: &Item) {
        let Some(visit) = self.visits.get(&visit) else {
            return;
        };
        let (id, room, item_id) = (visit.id, visit.room, item.id);
        let stays = || self.tell_room(room, Command::Spent(item_id, false));
        let Some(cloth) = self.clothing.in_furniture(&item.definition.name) else {
            tracing::warn!(
                furniture = item.definition.name,
                "this cannot go into a wardrobe, as catalog_clothing does not say which clothing is in it"
            );
            stays();
            return;
        };
        let Some(guest) = self.guest(id) else {
            stays();
            return;
        };
        if guest.account.clothing.contains(&cloth.id) {
            self.tell(id, packet::redeemed(false));
            stays();
            return;
        }
        let redeeming = Redeeming {
            user: guest.account.id,
            cloth: cloth.id,
            room,
            item: item_id,
        };
        let (user, cloth) = (redeeming.user, redeeming.cloth);
        self.desk.ask(
            MOVABLES,
            move |store| store.redeem_clothing(user, cloth, item_id.get()),
            move |redeemed| Message::Redeemed(redeeming, redeemed),
        );
    }

    /// Somebody has bought clothing that is in their wardrobe already. What there is to tell them of it.
    pub(super) fn unlock_clothing(
        &mut self,
        id: ConnectionId,
        unlocked: Vec<i32>,
    ) -> Vec<Result<Packet, WriteError>> {
        let guest = self.guest_mut(id).filter(|_| !unlocked.is_empty());
        let Some(guest) = guest else {
            return Vec::new();
        };
        guest.account.clothing.extend(unlocked);
        let wardrobe = self.guest(id).map(|guest| self.wardrobe_of(&guest.account));
        wardrobe
            .into_iter()
            .chain([packet::redeemed(true)])
            .collect()
    }

    /// It is written down.
    pub(super) fn clothing_redeemed(
        &mut self,
        redeeming: &Redeeming,
        redeemed: Result<bool, StoreError>,
    ) {
        let &Redeeming {
            user,
            cloth,
            room,
            item,
        } = redeeming;
        let is_theirs = redeemed.unwrap_or_else(|error| {
            tracing::error!(user, cloth, %error, "clothing is not in a wardrobe");
            false
        });
        self.tell_room(room, Command::Spent(item, is_theirs));
        if !is_theirs {
            return;
        }
        if let Some(guest) = self.guest_called(user) {
            guest.account.clothing.push(cloth);
        }
        if let Some(&id) = self.connections.get(&user) {
            self.show_wardrobe(id);
            self.tell(id, packet::redeemed(true));
        }
    }
}
