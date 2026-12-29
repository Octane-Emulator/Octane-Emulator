//! Telling people of what they have been given. See [`prize`](crate::prize).

use polaris_game::room::pet::packet as pet_packet;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::badge;
use crate::bot;
use crate::furniture::packet::{BOT, PET, items_are_new, out_of_date, things_are_new};
use crate::prize::owed::Owed;
use crate::shop::Receipt;

impl Hotel {
    /// Looks whether something waits for somebody who comes in, and gives it to them.
    pub(super) fn give_owed(&self, id: ConnectionId, user: i32) {
        self.ask_then(
            key(user),
            move |store| store.owed(user),
            move |hotel, owed, now| match owed {
                Ok(owed) => {
                    for owed in owed {
                        hotel.settle_owed(id, user, owed, now);
                    }
                }
                Err(error) => tracing::error!(user, %error, "nobody knows what waits for them"),
            },
        );
    }

    fn settle_owed(&self, id: ConnectionId, user: i32, owed: Owed, now: Moment) {
        let present = owed.present(user, (&*self.catalogue, &self.fauna));
        let (fauna, now) = (self.fauna.clone(), now.seconds());
        let name = owed.name.clone();
        self.ask_then(
            key(user),
            move |store| store.settle_owed(&name, present.as_ref(), &fauna, now),
            move |hotel, came_to, now| match came_to {
                Ok(Some(receipt)) => hotel.hand_present(id, receipt, now),
                other => {
                    tracing::warn!(user, ?owed, ?other, "what waits for somebody is not given");
                }
            },
        );
    }

    /// Somebody has all of this from now on.
    pub(super) fn hand_present(&mut self, id: ConnectionId, mut receipt: Receipt, now: Moment) {
        if let Some(change) = receipt.icons.take() {
            self.publish_icons(id, *change);
        }
        let items = self.catalogue.items(receipt.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        for (currency, _, line) in &receipt.paid {
            guest.account.purse.settle(*currency, line);
        }
        for badge in &receipt.badges {
            guest.gain_badge(badge.into());
        }
        let mut packets = Vec::new();
        packets.extend(receipt.badges.iter().map(badge::packet::new));
        for item in &items {
            packets.push(items_are_new([item.id].into_iter()));
        }
        if !items.is_empty() {
            packets.push(out_of_date());
        }
        for item in items {
            guest.furniture.add(item);
        }
        for bot in receipt.bots {
            packets.push(bot::packet::added(&bot));
            packets.push(things_are_new(&[(BOT, vec![bot.id.get()])]));
            guest.bots.add(bot);
        }
        for pet in receipt.pets {
            packets.push(pet_packet::added(&pet));
            packets.push(things_are_new(&[(PET, vec![pet.id.get()])]));
            guest.pets.add(pet);
        }
        for (currency, amount, _) in receipt.paid {
            self.tell_balance(user, currency, amount);
        }
        for packet in packets {
            self.tell(id, packet);
        }
    }
}
