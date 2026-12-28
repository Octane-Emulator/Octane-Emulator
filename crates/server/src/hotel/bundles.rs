//! Buying a whole room, and putting one up for sale.

use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment, buying};
use crate::badge;
use crate::bundle::{ForSale, Sale, Sold, packet};
use crate::furniture::Sort;
use crate::purse::Currency;
use crate::room::estate::packet::may_create;
use crate::shop::notice::{self, Setback};
use crate::shop::packet::opened;
use crate::shop::{Assortment, NewBadge, Shop, Wing};
use crate::store::StoreError;

/// Something has become of a room that is sold.
#[derive(Debug)]
pub enum News {
    /// It is known what is in the room of a page that somebody opens.
    LookedInto {
        /// The connection of whoever does.
        id: ConnectionId,
        /// The page.
        page: i32,
        /// The offer that it is opened at.
        first: i32,
        /// What the client calls the shop.
        shop: String,
        /// How many of what is in it.
        inside: Result<Option<Vec<(i32, i64)>>, StoreError>,
    },
    /// The database is done with somebody who buys one.
    Sold {
        /// The page it is on.
        page: i32,
        /// What they want.
        sale: Box<Sale>,
        /// What came of it.
        sold: Result<Sold, StoreError>,
    },
    /// One is put up for sale.
    Listed {
        /// The connection of whoever does it.
        by: ConnectionId,
        /// The number of its page, and all the shop has from now on.
        listed: Result<Option<(i32, Assortment)>, StoreError>,
    },
}

impl Hotel {
    /// Somebody opens the page of a room, which says what is in the room now.
    pub(super) fn look_into_room(
        &self,
        id: ConnectionId,
        (page, room): (i32, i32),
        first: i32,
        shop: String,
    ) {
        self.desk.ask(
            MOVABLES,
            move |store| store.inside(room),
            move |inside| {
                Message::Bundle(Box::new(News::LookedInto {
                    id,
                    page,
                    first,
                    shop,
                    inside,
                }))
            },
        );
    }

    /// Somebody buys the room that a page stands for.
    pub(super) fn buy_room(&mut self, id: ConnectionId, page: i32, now: Moment) {
        let failure = notice::setback(Setback::Failure);
        let found = self.shop.page(Wing::Normal, page).and_then(|page| {
            let offer = page.looks_first_at()?;
            Some((page.record.room, self.shop.offer(Wing::Normal, offer)?))
        });
        let (Some((room, offer)), Some(guest)) = (found, self.guest(id)) else {
            return self.tell(id, failure);
        };
        let (record, account) = (&offer.record, &guest.account);
        if record.credits < 0 || record.points < 0 {
            return self.tell(id, notice::setback(Setback::Forbidden));
        }
        let currency = Currency::new(record.currency);
        let lacks = (
            record.credits > account.purse.amount(Currency::CREDITS),
            record.points > account.purse.amount(currency),
        );
        if lacks.0 || lacks.1 {
            return self.tell(id, notice::too_poor(lacks.0, lacks.1, record.currency));
        }
        if guest.is_buying {
            return self.tell(id, failure);
        }
        let badges = self.articles_of(offer);
        let badges = badges.filter(|article| article.sort == Sort::Badge);
        let (is_spared_credits, is_spared_points) = buying::is_spared(account);
        let sale = Box::new(Sale {
            user: account.id,
            name: account.name.clone(),
            room,
            most: self.house.estate.rooms_for(account, now.seconds()),
            credits: record.credits,
            points: record.points,
            currency,
            is_spared_credits,
            is_spared_points,
            has_bots: self.house.shop.rooms_have_bots,
            badges: badges
                .map(|article| article.definition.name.clone())
                .collect(),
        });
        if let Some(guest) = self.guest_mut(id) {
            guest.is_buying = true;
        }
        let asked = sale.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.buy_room(&asked),
            move |sold| Message::Bundle(Box::new(News::Sold { page, sale, sold })),
        );
    }

    /// Has the database put up a room for sale.
    pub(super) fn list_room(&self, by: ConnectionId, listing: ForSale) {
        self.desk.ask(
            MOVABLES,
            move |store| {
                let Some(page) = store.list_room(&listing)? else {
                    return Ok(None);
                };
                Ok(Some((page, store.assortment()?)))
            },
            move |listed| Message::Bundle(Box::new(News::Listed { by, listed })),
        );
    }

    /// Something has become of a room that is sold.
    pub(super) fn bundle_moved(&mut self, news: News, now: Moment) {
        match news {
            News::LookedInto {
                id,
                page,
                first,
                shop,
                inside,
            } => {
                match inside {
                    Ok(Some(inside)) => self.shop.look_into(page, &inside, &self.catalogue),
                    Ok(None) => tracing::warn!(page, "a page is for no room there is"),
                    Err(error) => tracing::error!(page, %error, "a room is not looked into"),
                }
                if let Some(page) = self.shop.page(Wing::Normal, page) {
                    let packet = opened(self.counter(now), page, &[], (first, &shop));
                    self.tell(id, packet);
                }
            }
            News::Sold { page, sale, sold } => self.room_sold(page, &sale, sold),
            News::Listed { by, listed } => match listed {
                Ok(Some((page, assortment))) => {
                    self.shop = Shop::new(assortment, &self.catalogue, &self.house.shop);
                    let text = self.texts.say(
                        "commands.succes.cmd_bundle",
                        "Roombundle succesfully created with page id %id%",
                    );
                    self.notify(by, text.replace("%id%", &page.to_string()));
                }
                Ok(None) => tracing::warn!("a room that is not there is not put up for sale"),
                Err(error) => tracing::error!(%error, "a room is not put up for sale"),
            },
        }
    }

    fn room_sold(&mut self, page: i32, sale: &Sale, sold: Result<Sold, StoreError>) {
        if let Some(guest) = self.guest_called(sale.user) {
            guest.is_buying = false;
        }
        let Some(&id) = self.connections.get(&sale.user) else {
            return;
        };
        match sold {
            Ok(Sold::Done {
                room,
                name,
                paid,
                badges,
            }) => {
                self.settle_price(id, paid);
                self.tell(id, packet::bought(page, room, &name, &sale.name));
                self.tell(id, notice::done());
                self.hand_badges(id, &badges);
            }
            Ok(Sold::TooMany(count)) => {
                self.tell(id, may_create(count, sale.most));
                // It has the client take the window away.
                self.tell(id, notice::done());
            }
            Ok(Sold::TooPoor) => self.tell(id, notice::setback(Setback::Forbidden)),
            Ok(Sold::NoRoom) => {
                tracing::warn!(room = sale.room, "a room is sold that is not there");
                self.tell(id, notice::setback(Setback::Failure));
            }
            Err(error) => {
                tracing::error!(user = sale.user, room = sale.room, %error, "a room is not sold");
                self.tell(id, notice::setback(Setback::Failure));
            }
        }
    }

    fn hand_badges(&mut self, id: ConnectionId, badges: &[NewBadge]) {
        let received = self.texts.say(
            "commands.generic.cmd_badge.received",
            "Yahoooo! You've received a badge!",
        );
        for badge in badges {
            if let Some(guest) = self.guest_mut(id) {
                guest.gain_badge(badge.into());
            }
            self.tell(id, badge::packet::new(badge));
            self.tell(id, notice::badge_notice(&badge.code, &received));
        }
    }
}
