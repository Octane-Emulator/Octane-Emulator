//! Giving furniture for a box, and opening that. See [`recycler`](crate::recycler).
//!
//! What somebody gives leaves their inventory when they ask for it, and is back in it when nothing comes of it.

use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};

use polaris_game::{Command, Item, ItemId, Step};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::command::packet::closing;
use crate::furniture::packet::{items_are_new, out_of_date, unwrapped};
use crate::purse::{Booking, Currency, Name};
use crate::recycler::{Exchange, Exchanged, Opened, Prize, counts_for, day_on, packet};
use crate::session::{Guest, RecyclerRequest};
use crate::shop::notice::{Setback, bubble as new_bubble, setback};
use crate::store::StoreError;

/// What it counts for to recycle things: each of them, and each time.
const EACH: &str = "RecycledItems";
const EACH_TIME: &str = "FurnimaticQuest";
/// The bubble in which somebody is told that nothing was in a box.
const EMPTY_BUBBLE: i32 = 2;

/// Numbers nobody can tell before, each below what is asked.
fn luck() -> impl FnMut(i32) -> i32 {
    let luck = RandomState::new();
    let mut drawn = 0_i32;
    move |limit| {
        drawn = drawn.saturating_add(1);
        let any = luck.hash_one(drawn);
        let any = any.checked_rem(u64::try_from(limit).unwrap_or(0));
        any.and_then(|any| i32::try_from(any).ok()).unwrap_or(0)
    }
}

impl Hotel {
    /// A client asks something of the recycler.
    pub(super) fn use_recycler(&mut self, id: ConnectionId, request: RecyclerRequest, now: Moment) {
        match request {
            RecyclerRequest::Prizes => self.tell(id, self.recycler_prizes()),
            RecyclerRequest::State => {
                let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
                    return;
                };
                let wait = self.recycler_wait(user, now);
                self.tell(id, packet::state(self.house.recycler.is_open, wait));
            }
            RecyclerRequest::Recycle(items) => self.recycle(id, &items, now),
        }
    }

    /// Everything there is to win, for a client.
    pub(super) fn recycler_prizes(
        &self,
    ) -> Result<polaris_protocol::Packet, polaris_protocol::WriteError> {
        packet::prizes(&self.prizes, &self.house.recycler, &self.catalogue)
    }

    /// How many seconds it takes until somebody can recycle again.
    fn recycler_wait(&mut self, user: i32, now: Moment) -> i32 {
        let Some(&next) = self.recycles_at.get(&user) else {
            return 0;
        };
        let left = next.saturating_sub(now.seconds());
        if left <= 0 {
            self.recycles_at.remove(&user);
        }
        i32::try_from(left.max(0)).unwrap_or(i32::MAX)
    }

    /// Nothing comes of it. The client stops waiting, and keeps what lies in the recycler.
    fn recycling_failed(&self, id: ConnectionId) {
        self.tell(id, setback(Setback::Failure));
        self.tell(id, packet::finished(None));
    }

    /// Whether these are as many as the recycler takes, and it takes all of them. What is rented it does not.
    fn takes_all(&self, guest: &Guest, items: &[ItemId]) -> bool {
        let takes = |id: &ItemId| {
            guest.furniture.get(*id).is_some_and(|item| {
                let article = self.catalogue.article(item.definition.id);
                let is_taken = article.is_some_and(|one| one.is_recyclable && one.is_tradable);
                is_taken && item.rented_for < 0
            })
        };
        let different: HashSet<&ItemId> = items.iter().collect();
        i32::try_from(items.len()) == Ok(self.house.shop.recycler_slots)
            && different.len() == items.len()
            && items.iter().all(takes)
    }

    /// Somebody gives these for a box.
    fn recycle(&mut self, id: ConnectionId, items: &[ItemId], now: Moment) {
        if let Some(minutes) = self.closes_in(now) {
            return self.tell(id, closing(minutes));
        }
        let gives = self.house.recycler.gives(&self.catalogue);
        let gives = gives.map(|article| &article.definition);
        let Some(gives) = gives.filter(|_| self.house.recycler.is_open).cloned() else {
            return self.tell(id, packet::finished(None));
        };
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let waits = self.recycler_wait(user, now) > 0;
        let Some(guest) = self.guest(id) else { return };
        let costs = self.house.recycler.costs;
        let is_poor = guest.account.purse.amount(Currency::DUCKETS) < costs;
        if waits || is_poor || costs > 0 && self.is_locked(id) || !self.takes_all(guest, items) {
            return self.recycling_failed(id);
        }
        let mut below = luck();
        let level = self.house.recycler.draw_level(&mut below);
        let owned = &guest.account.chat.owned_bubbles;
        let Some(prize) = self.prizes.draw(level, owned, &mut below) else {
            tracing::error!(level, "the recycler has no prizes on a level");
            return self.recycling_failed(id);
        };
        let day = day_on(&gives.name, now.seconds(), &self.house.timezone);
        let booking = (costs > 0).then(|| Booking {
            name: Name::New(format!("recycler:{user}"), String::new()),
            ..Booking::grant(
                user,
                Currency::DUCKETS,
                costs.saturating_neg(),
                "recycler.exchange",
            )
        });
        let pause = self.house.recycler.pause;
        if pause > 0 {
            // From now on, so that they do not use it twice before this is written down.
            let next = now.seconds().saturating_add(pause);
            self.recycles_at.insert(user, next);
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let spent = items
            .iter()
            .filter_map(|&item| guest.furniture.discard(item));
        let spent: Vec<Item> = spent.collect();
        let exchange = Exchange {
            user,
            spent: spent.iter().map(|item| item.id.get()).collect(),
            gives: gives.id,
            day,
            prize,
            booking,
        };
        self.ask_then(
            MOVABLES,
            move |store| store.recycle(&exchange),
            move |hotel, exchanged, now| hotel.is_recycled(user, spent, exchanged, now),
        );
    }

    /// Somebody has a box for what they gave, or has that back.
    fn is_recycled(
        &mut self,
        user: i32,
        spent: Vec<Item>,
        exchanged: Result<Option<Exchanged>, StoreError>,
        now: Moment,
    ) {
        let exchanged = exchanged.unwrap_or_else(|error| {
            tracing::error!(user, %error, "nothing is recycled");
            None
        });
        let id = self.connections.get(&user).copied();
        let Some(exchanged) = exchanged else {
            self.recycles_at.remove(&user);
            if let Some(guest) = self.guest_called(user) {
                for item in spent {
                    guest.furniture.add(item);
                }
            }
            if let Some(id) = id {
                self.recycling_failed(id);
            }
            return;
        };
        let costs = self.house.recycler.costs;
        if let Some(id) = id {
            if let Some(paid) = &exchanged.paid {
                if let Some(guest) = self.guest_mut(id) {
                    guest.account.purse.settle(Currency::DUCKETS, paid);
                }
                self.tell_price(id, Currency::DUCKETS, costs.saturating_neg());
            }
            let gone: Vec<i32> = spent.iter().map(Item::shown_id).collect();
            let items = self.catalogue.items(exchanged.gives, now.seconds());
            self.studio.show(items.iter().map(|item| &item.definition));
            self.tell(id, packet::items_removed(&gone));
            for item in items {
                self.tell(id, items_are_new([item.id].into_iter()));
                self.tell(id, packet::finished(Some(item.id.get())));
                if let Some(guest) = self.guest_mut(id) {
                    guest.furniture.add(item);
                }
            }
            self.tell(id, out_of_date());
        }
        let count = i32::try_from(spent.len()).unwrap_or(i32::MAX);
        self.achieve(user, EACH, Step::By(count));
        self.achieve(user, EACH_TIME, Step::By(1));
    }

    /// Somebody opens a box of the recycler that stands in a room.
    pub(super) fn open_box(&self, room: i32, item: &Item, now: Moment) {
        let (gift, user, day) = (item.id, item.owner.id, item.state.clone());
        self.ask_then(
            MOVABLES,
            move |store| store.open_box(gift.get(), user, now.seconds()),
            move |hotel, opened, now| {
                let opened = opened.unwrap_or_else(|error| {
                    tracing::error!(user, item = gift.get(), %error, "a box is not opened");
                    Opened::Shut
                });
                let is_gone = opened != Opened::Shut;
                hotel.box_opened(user, &day, opened, now);
                hotel.tell_room(room, Command::Spent(gift, is_gone));
            },
        );
    }

    /// Somebody has what was in a box on which this day is written.
    fn box_opened(&mut self, user: i32, day: &str, opened: Opened, now: Moment) {
        let id = self.connections.get(&user).copied();
        let prize = match opened {
            Opened::Shut => return,
            Opened::Empty => {
                if let Some(id) = id {
                    let text = self.texts.say(
                        "error.recycler.box.empty",
                        "Oops! This box doesn't seem to have a prize inside. We'll remove it for you.",
                    );
                    self.act(id, |visit| Command::NotifyIn(visit, text, EMPTY_BUBBLE));
                }
                return;
            }
            Opened::Bubble(bubble, is_new) => {
                if let Some(guest) = self.guest_called(user) {
                    guest.account.chat.owned_bubbles.insert(bubble);
                }
                if let Some(id) = id {
                    if is_new {
                        self.tell(id, new_bubble(bubble));
                    }
                    self.tell(id, packet::bubble_opened(bubble));
                }
                Some(Prize::Bubble(bubble))
            }
            Opened::Furniture(stored) => {
                let items = self.catalogue.items(stored, now.seconds());
                self.studio.show(items.iter().map(|item| &item.definition));
                let prize = items.first().map(|item| item.definition.id);
                if let Some(id) = id {
                    for item in items {
                        self.tell(id, items_are_new([item.id].into_iter()));
                        self.tell(id, out_of_date());
                        self.tell(id, unwrapped(&item, Some(day)));
                        if let Some(guest) = self.guest_mut(id) {
                            guest.furniture.add(item);
                        }
                    }
                }
                prize.map(Prize::Furniture)
            }
        };
        let level = prize.map_or(0, |prize| self.prizes.level_of(prize));
        for name in counts_for(level) {
            self.achieve(user, name, Step::By(1));
        }
    }
}
