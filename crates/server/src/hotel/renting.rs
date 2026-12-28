//! What is rented: what it costs to keep it, and that it goes when its time is over.

use std::time::Duration;

use polaris_game::{Command, ItemId, VisitId};
use polaris_net::ConnectionId;

use super::chests::News;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::command::packet::alert;
use crate::furniture::packet::{item_changed, item_removed};
use crate::furniture::rental::{Extended, Extension, Price, price};
use crate::purse::{Booking, Currency, packet};
use crate::shop::Offer;
use crate::store::StoreError;

/// How often it is looked what has run out.
pub(super) const BETWEEN_LOOKS: Duration = Duration::from_secs(30);

/// How long the name of a piece of furniture may be that somebody asks the price of.
const LONGEST_NAME: usize = 128;

/// Somebody has rented something for longer, or has it for good.
#[derive(Debug)]
pub struct Renewal {
    extension: Extension,
    /// The room it stands in, or `None` when they have it with them.
    room: Option<i32>,
    /// What came of it. Nothing did when they cannot pay for it or it has run out.
    outcome: Result<Option<Extended>, StoreError>,
}

impl Hotel {
    /// What it costs somebody to rent a copy of a piece for longer, or to have it for good.
    fn rent_offer(
        &self,
        id: ConnectionId,
        article: i32,
        is_for_good: bool,
        now: Moment,
    ) -> Option<&Offer> {
        let shopper = self.shopper(id, now)?;
        self.shop
            .rental(article, !is_for_good, shopper.rank, shopper.is_in_club)
    }

    /// Somebody asks what that costs.
    pub(super) fn price_rent(
        &self,
        id: ConnectionId,
        hangs: bool,
        name: &str,
        is_for_good: bool,
        now: Moment,
    ) {
        if name.is_empty() || name.encode_utf16().count() > LONGEST_NAME {
            return;
        }
        let article = self.catalogue.called(name);
        let offer = article.and_then(|article| {
            let article = article.definition.id;
            self.rent_offer(id, article, is_for_good, now)
        });
        if let Some(offer) = offer {
            let record = &offer.record;
            self.tell(
                id,
                price(&Price {
                    hangs,
                    name,
                    is_for_good,
                    credits: record.credits,
                    points: record.points,
                    currency: record.currency,
                }),
            );
        }
    }

    /// Somebody wants to keep something that they have with them.
    pub(super) fn rent_held(&self, id: ConnectionId, item: ItemId, is_for_good: bool, now: Moment) {
        let held = self.guest(id).and_then(|guest| guest.furniture.get(item));
        if let Some(held) = held.filter(|held| held.rented_for >= 0) {
            self.renew(id, (item, held.definition.id), is_for_good, None, now);
        }
    }

    /// Somebody wants to keep something that stands in a room.
    pub(super) fn rent_asked(
        &self,
        visit: VisitId,
        room: i32,
        item: (ItemId, i32),
        is_for_good: bool,
        now: Moment,
    ) {
        if let Some(id) = self.visits.get(&visit).map(|visit| visit.id) {
            self.renew(id, item, is_for_good, Some(room), now);
        }
    }

    fn renew(
        &self,
        id: ConnectionId,
        (item, article): (ItemId, i32),
        is_for_good: bool,
        room: Option<i32>,
        now: Moment,
    ) {
        let Some(offer) = self.rent_offer(id, article, is_for_good, now) else {
            return;
        };
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if account.is_safety_locked {
            return self.tell(id, alert(&self.lock_text()));
        }
        let record = &offer.record;
        let user = account.id;
        let extension = Extension {
            item,
            user,
            bookings: Booking::for_rent(
                user,
                record.credits,
                (Currency::new(record.currency), record.points),
            ),
            days: (!is_for_good).then_some(record.rented_for),
            now: now.seconds(),
        };
        let asked = extension.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.extend_rent(&asked),
            move |outcome| {
                Message::Renewed(Box::new(Renewal {
                    extension,
                    room,
                    outcome,
                }))
            },
        );
    }

    /// The database is done with that.
    pub(super) fn renewed(&mut self, renewal: Renewal, now: Moment) {
        let Renewal {
            extension,
            room,
            outcome,
        } = renewal;
        let (user, item) = (extension.user, extension.item);
        let extended = match outcome {
            Ok(Some(extended)) => extended,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(user, item = item.get(), %error, "not rented for longer");
                return;
            }
        };
        let left = extended.until.map_or(-1, |until| {
            let left = until.saturating_sub(now.seconds()).max(0);
            i32::try_from(left).unwrap_or(i32::MAX)
        });
        // It may have been picked up or put down meanwhile.
        let inside = self.connections.get(&user);
        let inside = inside.and_then(|&id| self.whereabouts(id));
        let mut rooms: Vec<i32> = room
            .into_iter()
            .chain(inside.map(|(room, _)| room))
            .collect();
        rooms.dedup();

        let mut changed = None;
        if let Some(guest) = self.guest_called(user) {
            for (booking, line) in extension.bookings.iter().zip(&extended.lines) {
                guest.account.purse.settle(booking.currency, line);
            }
            let_rents_run(guest, now);
            let held = guest.furniture.all_mut().find(|held| held.id == item);
            changed = held.map(|held| {
                held.rented_for = left;
                held.clone()
            });
        }
        if let Some(&id) = self.connections.get(&user) {
            for booking in &extension.bookings {
                if let Some(guest) = self.guest(id) {
                    let purse = &guest.account.purse;
                    let news = if booking.currency == Currency::CREDITS {
                        packet::credits(purse)
                    } else {
                        packet::changed(purse, booking.currency, booking.amount)
                    };
                    self.tell(id, news);
                }
            }
            if let Some(held) = &changed
                && let Some(article) = self.catalogue.article(held.definition.id)
            {
                self.tell(id, item_changed(held, article));
            }
        }
        for room in rooms {
            self.tell_room(room, Command::Rent(item, left));
        }
    }

    /// Something in a room has run out.
    pub(super) fn ran_out(&mut self, item: ItemId, owner: i32, now: Moment) {
        self.forget_run_out(item, now);
        // It may have been a Link.
        self.look_at_networks_again(owner);
        if let Some(guest) = self.guest_called(owner) {
            guest.furniture.remove(item);
        }
        if let Some(&id) = self.connections.get(&owner) {
            self.tell(id, item_removed(item.get()));
        }
    }

    fn forget_run_out(&self, item: ItemId, now: Moment) {
        let now = now.seconds();
        self.desk.ask(
            MOVABLES,
            move |store| store.discard_run_out(item, now),
            |released| Message::Chest(Box::new(News::Released(released))),
        );
    }

    /// Takes away what has run out of all that people have with them, when it is time.
    pub(super) fn collect_rents(&mut self, now: Moment) {
        if now.instant < self.rents_at {
            return;
        }
        let next = now.instant.checked_add(BETWEEN_LOOKS);
        self.rents_at = next.unwrap_or(now.instant);
        let ids: Vec<ConnectionId> = self.connections.values().copied().collect();
        for id in ids {
            let Some(guest) = self.guest_mut(id) else {
                continue;
            };
            let_rents_run(guest, now);
            let over = guest.furniture.look().filter(|item| item.rented_for == 0);
            let over: Vec<ItemId> = over.map(|item| item.id).collect();
            for &item in &over {
                guest.furniture.discard(item);
            }
            for item in over {
                self.tell(id, item_removed(item.get()));
                self.forget_run_out(item, now);
            }
        }
    }
}

/// Lets the time go by, since it last did, for what somebody has rented and has with them. It is to be done
/// before anything is added to that.
pub(super) fn let_rents_run(guest: &mut crate::session::Guest, now: Moment) {
    let gone_by = now.seconds().saturating_sub(guest.rents_at).max(0);
    guest.rents_at = now.seconds();
    let gone_by = i32::try_from(gone_by).unwrap_or(i32::MAX);
    for item in guest.furniture.all_mut().filter(|item| item.rented_for > 0) {
        item.rented_for = item.rented_for.saturating_sub(gone_by).max(0);
    }
}
