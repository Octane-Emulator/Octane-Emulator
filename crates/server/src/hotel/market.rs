//! What people do on the marketplace.
//!
//! What is put up for sale leaves an inventory when that is asked for, and is back in it when the database does not take it.
//! The client is only told once it is done. All that changes what is for sale goes through one clerk, so that what is said
//! of an offer is said in the order in which it was done.

use polaris_game::furniture::Mount;
use polaris_game::{Item, ItemId};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::command::packet::alert;
use crate::earnings::Category;
use crate::furniture::Article;
use crate::furniture::packet::{item_removed, out_of_date};
use crate::market::packet::{self, Bought, MaySell, Offered, Posted};
use crate::market::{
    CollectibleErrand, CollectibleUpshot, Errand, Lot, Offer, Order, Posting, PrivateOffer, Recall,
    Search, Source, State, Stats, Upshot, Ware, is_collectible, is_price,
};
use crate::purse::{Booked, Currency};
use crate::session::{Guest, MarketRequest, Session};
use crate::shop::Receipt;
use crate::shop::notice::{self, Setback};
use crate::store::{Store, StoreError};

/// How something is put up for sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// By itself.
    Alone,
    /// With others.
    Together,
    /// For this user alone.
    Privately(i32),
    /// For emeralds.
    AsCollectible,
}

/// What is said once offers have been taken back or paid for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Nothing more.
    Nothing,
    /// Which were taken back, of all of them.
    AllTakenBack,
    /// That what is over is cleared away.
    Cleared,
}

/// Something has come of what somebody asked about the marketplace.
#[derive(Debug)]
pub enum News {
    /// What they looked for is found.
    Found {
        /// What sets the search apart, if it was for nothing in particular.
        key: Option<(Order, bool, Source)>,
        /// How often anything had changed when they asked.
        version: u64,
        /// What there is.
        lots: Result<Vec<Lot>, StoreError>,
    },
    /// How something sells, which was asked about by these two numbers.
    Stats((i32, i32), Result<Stats, StoreError>),
    /// How a collectible sells.
    CollectibleStats(Result<Stats, StoreError>),
    /// Something has come of buying this offer, at this time.
    Bought(i32, i64, Result<Upshot, StoreError>),
    /// Something has come of buying a collectible, at this time.
    CollectibleBought(i64, Result<CollectibleUpshot, StoreError>),
    /// Some of what they put up for sale is, by which offer.
    Posted {
        /// Everything they put up.
        items: Vec<Item>,
        /// At which price.
        price: i32,
        /// How.
        how: How,
        /// When.
        at: i64,
        /// The items that are for sale now, each with its offer.
        posted: Result<Vec<(i32, i32)>, StoreError>,
    },
    /// They have back some of what they asked for.
    TakenBack {
        /// The offers they asked for.
        offers: Vec<i32>,
        /// What is said then.
        after: After,
        /// What has become of each.
        recalled: Result<Vec<(i32, Recall)>, StoreError>,
    },
    /// They have been paid for what they have sold, or not.
    Collected {
        /// The offers.
        offers: Vec<i32>,
        /// How much.
        amount: i32,
        /// What is said then.
        after: After,
        /// What they have now.
        line: Result<Option<Booked>, StoreError>,
    },
    /// How many tokens they have.
    Tokens(Result<i32, StoreError>),
    /// They have bought tokens, or not.
    TokensBought(Result<Option<(i32, Option<Booked>)>, StoreError>),
    /// Whom they offer something to is found.
    Recipient {
        /// What they offer.
        item: i32,
        /// At which price.
        price: i32,
        /// To whom.
        them: Result<Option<(i32, i32)>, StoreError>,
    },
    /// What is offered to them alone.
    PrivateOffers(Result<Vec<PrivateOffer>, StoreError>),
}

impl Hotel {
    /// A client asks something about the marketplace.
    pub(super) fn use_market(&mut self, id: ConnectionId, request: MarketRequest, now: Moment) {
        let care = &self.house.market;
        let Some(user) = self.user_on(id) else {
            return;
        };
        let at = now.seconds();
        match request {
            MarketRequest::Settings => self.tell(id, packet::settings(care)),
            MarketRequest::OwnOffers => self.show_own_offers(id, at),
            MarketRequest::Search(search) => self.search_market(id, user, search, at),
            MarketRequest::Stats(sort, sprite, poster) => self.ask_about_market(
                key(user),
                user,
                move |store| store.market_stats(sprite, &poster, at),
                move |stats| News::Stats((sort, sprite), stats),
            ),
            MarketRequest::CollectibleStats(name) => {
                if care.has_collectibles() && is_collectible(&name) {
                    let window = care.collectibles.window();
                    self.ask_about_market(
                        key(user),
                        user,
                        move |store| store.collectible_stats(&name, window, at),
                        News::CollectibleStats,
                    );
                }
            }
            MarketRequest::MaySell => self.say_whether_to_sell(id, user),
            MarketRequest::Sell(price, item) => self.sell_on_market(id, price, &[item], false, now),
            MarketRequest::SellMany(price, items) => {
                self.sell_on_market(id, price, &items, true, now);
            }
            MarketRequest::SellCollectible {
                item,
                is_on_wall,
                price,
            } => self.sell_collectible(id, item, is_on_wall, price, at),
            MarketRequest::OfferPrivately { item, price, name } => {
                self.offer_privately(id, (item, price), name.trim());
            }
            MarketRequest::PrivateOffers => {
                if care.is_open && care.has_private_offers {
                    self.ask_about_market(
                        key(user),
                        user,
                        move |store| store.private_offers(user, at),
                        News::PrivateOffers,
                    );
                } else {
                    self.tell(id, packet::private_offers(&[]));
                }
            }
            MarketRequest::Buy(offer) => self.buy_on_market(id, offer, at),
            MarketRequest::BuyCollectible(name, price) => {
                self.buy_collectible(id, name, price, at);
            }
            MarketRequest::BuyTokens => self.buy_market_tokens(id),
            MarketRequest::TakeBack(offer) => {
                self.take_offers_back(id, |known| known.id == offer, After::Nothing, at);
            }
            MarketRequest::TakeAllBack => {
                if care.is_open {
                    let is_open = |offer: &Offer| offer.state == State::Open;
                    self.take_offers_back(id, is_open, After::AllTakenBack, at);
                } else {
                    self.tell(id, packet::all_taken_back(&[], false));
                }
            }
            MarketRequest::Clear(state) => self.clear_offers(id, state, at),
            MarketRequest::Collect => self.collect_sales(id, After::Nothing, at),
            MarketRequest::Nothing => {}
        }
    }

    /// Has the database asked something for somebody.
    fn ask_about_market<T: Send + 'static>(
        &self,
        clerk: u64,
        user: i32,
        what: impl FnOnce(&dyn Store) -> Result<T, StoreError> + Send + 'static,
        news: impl FnOnce(Result<T, StoreError>) -> News + Send + 'static,
    ) {
        self.desk.ask(clerk, what, move |answer| {
            Message::Market(user, Box::new(news(answer)))
        });
    }

    /// Something has come of what somebody asked about the marketplace.
    pub(super) fn market_moved(&mut self, user: i32, news: News, now: Moment) {
        // Whoever it is for may have gone, but what is for sale has changed, and sellers have to hear of it.
        let id = self.connections.get(&user).copied();
        match news {
            News::Bought(offer, at, upshot) => {
                return self.bought_on_market(id, offer, at, upshot, now);
            }
            News::CollectibleBought(at, upshot) => {
                return self.collectible_bought(id, at, upshot, now);
            }
            News::Posted { posted: Ok(_), .. } | News::TakenBack { .. } => self.shelf.change(),
            _ => {}
        }
        let Some(id) = id else {
            return;
        };
        match news {
            News::Found { key, version, lots } => self.market_found(id, key, version, lots, now),
            News::Stats(asked, stats) => {
                if let Some(stats) = known(stats, user) {
                    self.tell(id, packet::stats(&stats, asked));
                }
            }
            News::CollectibleStats(stats) => {
                let stats = known(stats, user).unwrap_or_default();
                self.tell(id, packet::collectible_stats(&stats));
            }
            News::Posted {
                items,
                price,
                how,
                at,
                posted,
            } => {
                let posted = known(posted, user).unwrap_or_default();
                self.offers_posted(id, items, &posted, (price, how), at);
            }
            News::TakenBack {
                offers,
                after,
                recalled,
            } => {
                let recalled = known(recalled, user).unwrap_or_else(|| {
                    offers.iter().map(|&offer| (offer, Recall::Stays)).collect()
                });
                self.offers_taken_back(id, recalled, after, now);
            }
            News::Collected {
                offers,
                amount,
                after,
                line,
            } => self.sales_collected(id, &offers, amount, known(line, user).flatten(), after, now),
            News::Tokens(tokens) => {
                if let Some(tokens) = known(tokens, user) {
                    let answer = if tokens > 0 {
                        MaySell::Yes
                    } else {
                        MaySell::WithoutTokens
                    };
                    self.tell(id, packet::may_sell(answer, tokens));
                }
            }
            News::TokensBought(bought) => {
                if let Some(bought) = known(bought, user) {
                    self.market_tokens_bought(id, bought);
                }
            }
            News::Recipient { item, price, them } => {
                let them = known(them, user).flatten().map(|(them, _)| them);
                self.recipient_found(id, (item, price), them, now.seconds());
            }
            News::PrivateOffers(offers) => {
                let offers = known(offers, user).unwrap_or_default();
                self.tell(id, packet::private_offers(&offers));
            }
            News::Bought(..) | News::CollectibleBought(..) => {}
        }
    }

    /// Shows somebody what they have put up for sale, as soon as that is known.
    pub(super) fn show_own_offers(&mut self, id: ConnectionId, at: i64) {
        let care = &self.house.market;
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        if let Some(offers) = guest.stall.list(care, at) {
            let told = packet::own_offers(&offers, care, at);
            self.tell(id, told);
        }
    }

    fn search_market(&self, id: ConnectionId, user: i32, search: Search, at: i64) {
        let found = search.key().and_then(|key| self.shelf.get(key, at));
        if let Some(list) = found {
            return self.tell(id, Ok(list));
        }
        let (care, version) = (self.house.market.clone(), self.shelf.version);
        let sought = search.key();
        self.ask_about_market(
            key(user),
            user,
            move |store| store.search_market(&search, &care, at),
            move |lots| News::Found {
                key: sought,
                version,
                lots,
            },
        );
    }

    fn market_found(
        &mut self,
        id: ConnectionId,
        key: Option<(Order, bool, Source)>,
        version: u64,
        lots: Result<Vec<Lot>, StoreError>,
        now: Moment,
    ) {
        let lots = match lots {
            Ok(lots) => lots,
            Err(error) => {
                tracing::error!(%error, "it is not known what is for sale");
                return self.tell(id, packet::offers(&[]));
            }
        };
        let list = packet::offers(&lots);
        if let (Some(key), Ok(list)) = (key, &list) {
            self.shelf.put(key, list.clone(), version, now.seconds());
        }
        self.tell(id, list);
    }

    fn say_whether_to_sell(&self, id: ConnectionId, user: i32) {
        let care = &self.house.market;
        let may_trade = |guest: &Guest| guest.account.may_trade;
        let answer = if !care.is_open {
            MaySell::No
        } else if !self.guest(id).is_some_and(may_trade) {
            MaySell::TradeLocked
        } else if !care.takes_tokens {
            MaySell::Yes
        } else {
            return self.ask_about_market(
                key(user),
                user,
                move |store| store.market_tokens(user),
                News::Tokens,
            );
        };
        self.tell(id, packet::may_sell(answer, 0));
    }

    /// Somebody puts something up for sale, or several things at the same price.
    fn sell_on_market(
        &mut self,
        id: ConnectionId,
        price: i32,
        items: &[i32],
        is_together: bool,
        now: Moment,
    ) {
        if !self.house.market.is_open {
            return self.tell(id, packet::posted(Posted::Closed));
        }
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        if !guest.account.may_trade {
            return self.tell(id, packet::posted(Posted::Failed));
        }
        let mut theirs = Vec::new();
        let mut forbidden = None;
        for &item in items {
            if item <= 0 {
                return;
            }
            let Some(found) = guest.furniture.find(ItemId::new(item)) else {
                continue;
            };
            let definition = &found.definition;
            let article = self.catalogue.article(definition.id);
            if article.is_some_and(|article| article.is_sellable) {
                theirs.push((found.id, definition.name.clone()));
            } else {
                forbidden = Some(definition.name.clone());
                break;
            }
        }
        let forged = match (forbidden, theirs.first()) {
            (Some(name), _) => Some(("scripter.warning.marketplace.forbidden", name)),
            (None, Some((_, name))) if !is_price(price) => {
                Some(("scripter.warning.marketplace.negative", name.clone()))
            }
            _ => None,
        };
        if let Some((text, name)) = forged {
            let with = [("%itemname%", &*name), ("%credits%", &*price.to_string())];
            self.report_forgery(id, text, &with, now);
            return self.tell(id, notice::setback(Setback::Failure));
        }
        if theirs.is_empty() {
            return;
        }
        let how = if is_together {
            How::Together
        } else {
            How::Alone
        };
        let items = theirs.into_iter().map(|(item, _)| item);
        self.post_offers(id, items.collect(), price, how, now.seconds());
    }

    fn sell_collectible(
        &mut self,
        id: ConnectionId,
        item: i32,
        is_on_wall: Option<bool>,
        price: i32,
        at: i64,
    ) {
        let care = &self.house.market;
        if !care.has_collectibles() {
            return self.tell(id, packet::collectible_posted(Posted::Closed));
        }
        let is_price = care.collectibles.is_price(price);
        let item = ItemId::new(item);
        let may_be = self.guest_mut(id).is_some_and(|guest| {
            guest.account.may_trade
                && guest.furniture.find(item).is_some_and(|item| {
                    let definition = &item.definition;
                    is_collectible(&definition.name)
                        && is_on_wall == Some(definition.mount == Mount::Wall)
                })
        });
        if may_be && is_price {
            self.post_offers(id, vec![item], price, How::AsCollectible, at);
        } else {
            self.tell(id, packet::collectible_posted(Posted::Failed));
        }
    }

    /// Somebody wants to offer something to one person alone, who is looked up first.
    fn offer_privately(&self, id: ConnectionId, (item, price): (i32, i32), name: &str) {
        let care = &self.house.market;
        let Some(guest) = self.guest(id) else { return };
        if !(care.is_open && care.has_private_offers && guest.account.may_trade) {
            return self.tell(id, packet::privately_offered(Offered::Off));
        }
        if name.is_empty() {
            return self.tell(id, packet::privately_offered(Offered::Nobody));
        }
        let user = guest.account.id;
        let name = name.to_owned();
        self.ask_about_market(
            key(user),
            user,
            move |store| store.user_called(&name),
            move |them| News::Recipient { item, price, them },
        );
    }

    fn recipient_found(
        &mut self,
        id: ConnectionId,
        (item, price): (i32, i32),
        them: Option<i32>,
        at: i64,
    ) {
        let only_to_friends = self.house.market.only_to_friends;
        let item = ItemId::new(item);
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let is_friend = |them| !only_to_friends || guest.account.friends.has(them);
        let refused = match them {
            None => Some(Offered::Nobody),
            Some(them) if them == guest.account.id || !is_friend(them) => Some(Offered::NotToThem),
            Some(_) => {
                let found = guest.furniture.find(item);
                let article = found.and_then(|item| self.catalogue.article(item.definition.id));
                if !article.is_some_and(|article| article.is_sellable) {
                    Some(Offered::NotSellable)
                } else if is_price(price) {
                    None
                } else {
                    Some(Offered::BadPrice)
                }
            }
        };
        match (refused, them) {
            (None, Some(them)) => {
                self.post_offers(id, vec![item], price, How::Privately(them), at);
            }
            (refused, _) => {
                let why = refused.unwrap_or(Offered::Failed);
                self.tell(id, packet::privately_offered(why));
            }
        }
    }

    /// Has the database put these up for sale, as far as they can be sold.
    fn post_offers(&mut self, id: ConnectionId, items: Vec<ItemId>, price: i32, how: How, at: i64) {
        let care = &self.house.market;
        let collectible = (how == How::AsCollectible)
            .then(|| (care.collectibles.most, care.collectibles.window()));
        let takes_token = care.takes_tokens && collectible.is_none();
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let catalogue = &self.catalogue;
        let is_sold = |item: &Item| {
            let article = catalogue.article(item.definition.id);
            // What is rented is not theirs to sell.
            item.rented_for < 0
                && (collectible.is_some() || article.is_some_and(Article::goes_to_market))
        };
        let items = items.into_iter().filter_map(|item| {
            let is_sold = guest.furniture.find(item).is_some_and(|item| is_sold(item));
            is_sold.then(|| guest.furniture.discard(item)).flatten()
        });
        let items: Vec<Item> = items.collect();
        if items.is_empty() {
            return self.say_what_is_posted(id, how, false, at);
        }
        let user = guest.account.id;
        let posting = Posting {
            seller: user,
            items: items.iter().map(|item| item.id.get()).collect(),
            price,
            recipient: match how {
                How::Privately(them) => them,
                _ => 0,
            },
            takes_token,
            collectible,
            now: at,
        };
        self.ask_about_market(
            MOVABLES,
            user,
            move |store| store.post_offers(&posting),
            move |posted| News::Posted {
                items,
                price,
                how,
                at,
                posted,
            },
        );
    }

    fn offers_posted(
        &mut self,
        id: ConnectionId,
        items: Vec<Item>,
        posted: &[(i32, i32)],
        (price, how): (i32, How),
        at: i64,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let mut gone = Vec::new();
        for item in items {
            let offer = posted.iter().find(|(posted, _)| *posted == item.id.get());
            let Some(&(_, offer)) = offer else {
                guest.furniture.add(item);
                continue;
            };
            guest.stall.add(Offer {
                id: offer,
                ware: Ware::of(&item, how == How::AsCollectible),
                price,
                state: State::Open,
                posted: at,
                sold: 0,
            });
            gone.push(item.shown_id());
        }
        let is_any = !gone.is_empty();
        for shown in gone {
            self.tell(id, item_removed(shown));
            self.tell(id, out_of_date());
        }
        self.say_what_is_posted(id, how, is_any, at);
    }

    fn say_what_is_posted(&mut self, id: ConnectionId, how: How, is_done: bool, at: i64) {
        let what = if is_done {
            Posted::Done
        } else {
            Posted::Failed
        };
        match how {
            How::Alone | How::Together => self.tell(id, packet::posted(what)),
            How::AsCollectible => self.tell(id, packet::collectible_posted(what)),
            How::Privately(_) => {
                let what = if is_done {
                    Offered::Done
                } else {
                    Offered::Failed
                };
                self.tell(id, packet::privately_offered(what));
            }
        }
        if how == How::Together && is_done {
            self.show_own_offers(id, at);
        }
    }

    fn buy_on_market(&self, id: ConnectionId, offer: i32, at: i64) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if offer <= 0 {
            return;
        }
        let care = &self.house.market;
        let refused = if !care.is_open {
            Some(self.texts.say(
                "hotel.marketplace.buy_disabled",
                "The marketplace is closed right now. Please try again later.",
            ))
        } else if !account.may_trade {
            Some(self.texts.say(
                "hotel.trade_lock.marketplace_buy_blocked",
                "Your account is trade locked, so you cannot buy from the marketplace right now.",
            ))
        } else if account.is_safety_locked {
            Some(self.lock_text())
        } else {
            None
        };
        if let Some(text) = refused {
            self.tell(id, alert(&text));
            return self.tell(id, packet::bought(offer, Bought::LookAgain(0)));
        }
        let errand = Errand {
            offer,
            buyer: account.id,
            has: account.purse.amount(care.currency),
            currency: care.currency,
            now: at,
        };
        self.ask_about_market(
            MOVABLES,
            account.id,
            move |store| store.buy_offer(&errand),
            move |upshot| News::Bought(offer, at, upshot),
        );
    }

    fn bought_on_market(
        &mut self,
        id: Option<ConnectionId>,
        offer: i32,
        at: i64,
        upshot: Result<Upshot, StoreError>,
        now: Moment,
    ) {
        let what = match upshot {
            Ok(Upshot::Sold(sale)) => {
                self.shelf.change();
                if let Some(seller) = self.guest_called(sale.seller) {
                    seller.stall.sell(offer, at);
                    self.tell_of_earnings(sale.seller, Category::Marketplace, now);
                }
                if let Some(id) = id {
                    let price = sale.price.saturating_neg();
                    let receipt = Receipt {
                        furniture: vec![sale.item],
                        paid: vec![(self.house.market.currency, price, sale.paid)],
                        ..Receipt::default()
                    };
                    self.hand_present(id, receipt, now);
                }
                Bought::LookAgain(sale.price)
            }
            Ok(Upshot::SoldOut) => Bought::SoldOut,
            Ok(Upshot::Instead { offer, price }) => Bought::Instead(offer, price),
            Ok(Upshot::TooDear(price)) => Bought::TooDear(price),
            Err(error) => {
                tracing::error!(offer, %error, "nobody has bought it");
                Bought::LookAgain(0)
            }
        };
        if let Some(id) = id {
            self.tell(id, packet::bought(offer, what));
        }
    }

    fn buy_collectible(&self, id: ConnectionId, name: String, price: i32, at: i64) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let care = &self.house.market;
        let refused = if account.is_safety_locked {
            self.tell(id, alert(&self.lock_text()));
            Some(CollectibleUpshot::Failed)
        } else if !care.has_collectibles() {
            Some(CollectibleUpshot::Off)
        } else if !is_collectible(&name) || price <= 0 || !account.may_trade {
            Some(CollectibleUpshot::Failed)
        } else {
            None
        };
        if let Some(refused) = refused {
            return self.tell(id, packet::collectible_bought(&refused));
        }
        let errand = CollectibleErrand {
            name,
            price,
            buyer: account.id,
            has: account.purse.amount(care.collectibles.currency),
            care: care.collectibles,
            now: at,
        };
        self.ask_about_market(
            MOVABLES,
            account.id,
            move |store| store.buy_collectible(&errand),
            move |upshot| News::CollectibleBought(at, upshot),
        );
    }

    fn collectible_bought(
        &mut self,
        id: Option<ConnectionId>,
        at: i64,
        upshot: Result<CollectibleUpshot, StoreError>,
        now: Moment,
    ) {
        let upshot = upshot.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody has bought the collectible");
            CollectibleUpshot::Failed
        });
        if let CollectibleUpshot::Sold(sale) = &upshot {
            self.shelf.change();
            if let Some(id) = id {
                let receipt = Receipt {
                    furniture: vec![sale.item.clone()],
                    ..Receipt::default()
                };
                self.hand_present(id, receipt, now);
                if let Some(user) = self.user_on(id) {
                    self.tell_emeralds(user, sale.price.saturating_neg(), &sale.paid);
                }
            }
            if let Some(seller) = self.guest_called(sale.seller) {
                seller.stall.sell(sale.offer, at);
            }
            if let Some((earned, line)) = &sale.earned {
                self.tell_emeralds(sale.seller, *earned, line);
            }
        }
        if let Some(id) = id {
            self.tell(id, packet::collectible_bought(&upshot));
        }
    }

    /// Tells somebody how many emeralds they have, both ways there are to say so.
    fn tell_emeralds(&mut self, user: i32, by: i32, line: &Booked) {
        let currency = self.house.market.collectibles.currency;
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        guest.account.purse.settle(currency, line);
        let amount = guest.account.purse.amount(currency);
        self.tell_balance(user, currency, by);
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, packet::emeralds(amount));
        }
    }

    fn buy_market_tokens(&self, id: ConnectionId) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let care = &self.house.market;
        if !care.is_open {
            return self.tell(id, packet::may_sell(MaySell::No, 0));
        }
        if !care.takes_tokens {
            return self.tell(id, packet::may_sell(MaySell::Yes, 0));
        }
        let (price, batch) = (care.token_price, care.token_batch);
        if account.purse.amount(Currency::CREDITS) < price {
            return self.tell(id, notice::too_poor(true, false, 0));
        }
        if account.is_safety_locked {
            self.tell(id, alert(&self.lock_text()));
            return self.tell(id, packet::may_sell(MaySell::No, 0));
        }
        let user = account.id;
        self.ask_about_market(
            key(user),
            user,
            move |store| store.buy_market_tokens(user, price, batch),
            News::TokensBought,
        );
    }

    fn market_tokens_bought(&mut self, id: ConnectionId, bought: Option<(i32, Option<Booked>)>) {
        let Some((tokens, line)) = bought else {
            return self.tell(id, notice::too_poor(true, false, 0));
        };
        if let Some(line) = line {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.purse.settle(Currency::CREDITS, &line);
            }
            self.tell_price(id, Currency::CREDITS, 0);
        }
        self.tell(id, packet::may_sell(MaySell::Yes, tokens));
    }

    /// Somebody wants back what they have put up for sale and is like this.
    fn take_offers_back(
        &mut self,
        id: ConnectionId,
        which: impl Fn(&Offer) -> bool,
        after: After,
        at: i64,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let held = guest.stall.hold(which);
        if held.is_empty() {
            return self.market_seen_to(id, after, &[], at);
        }
        let offers: Vec<i32> = held.iter().map(|offer| offer.id).collect();
        let asked = offers.clone();
        self.ask_about_market(
            MOVABLES,
            user,
            move |store| store.take_back(user, &asked),
            move |recalled| News::TakenBack {
                offers,
                after,
                recalled,
            },
        );
    }

    fn offers_taken_back(
        &mut self,
        id: ConnectionId,
        recalled: Vec<(i32, Recall)>,
        after: After,
        now: Moment,
    ) {
        let mut done = Vec::new();
        for (offer, recall) in recalled {
            let is_back = matches!(recall, Recall::Back(_));
            if let Some(guest) = self.guest_mut(id) {
                guest.stall.release(offer, is_back);
            }
            match recall {
                Recall::Back(item) => {
                    done.push(offer);
                    self.tell(id, packet::taken_back(offer, true));
                    let receipt = Receipt {
                        furniture: vec![*item],
                        ..Receipt::default()
                    };
                    self.hand_present(id, receipt, now);
                }
                Recall::Stays => self.tell(id, packet::taken_back(offer, false)),
                Recall::NotTheirs => {}
            }
        }
        self.market_seen_to(id, after, &done, now.seconds());
    }

    /// Says what is to be said once offers have been seen to.
    fn market_seen_to(&mut self, id: ConnectionId, after: After, done: &[i32], at: i64) {
        let told = match after {
            After::Nothing => return,
            After::AllTakenBack => packet::all_taken_back(done, true),
            After::Cleared => packet::cleared(true),
        };
        self.tell(id, told);
        self.show_own_offers(id, at);
    }

    /// Somebody wants what is over off their list: they are paid for what they have sold, or have back what nobody bought.
    fn clear_offers(&mut self, id: ConnectionId, state: i32, at: i64) {
        let is_open = self.house.market.is_open;
        match state {
            2 if is_open => self.collect_sales(id, After::Cleared, at),
            3 if is_open => {
                let is_closed = |offer: &Offer| offer.state == State::Closed;
                self.take_offers_back(id, is_closed, After::Cleared, at);
            }
            _ => self.tell(id, packet::cleared(false)),
        }
    }

    /// Pays somebody for what they have sold.
    fn collect_sales(&mut self, id: ConnectionId, after: After, at: i64) {
        let currency = self.house.market.currency;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let held = guest.stall.hold(Offer::is_owed);
        let offers: Vec<i32> = held.iter().map(|offer| offer.id).collect();
        let amount: i64 = held.iter().map(|offer| i64::from(offer.price)).sum();
        let is_sound = held.iter().all(|offer| offer.price >= 0);
        let amount = i32::try_from(amount).ok().filter(|&amount| amount > 0);
        let Some(amount) = amount.filter(|_| is_sound) else {
            if !offers.is_empty() {
                tracing::error!(user, "what they have sold cannot be paid for");
            }
            return self.sales_seen_to(id, &offers, false, after, at);
        };
        let claimed = offers.clone();
        self.ask_about_market(
            MOVABLES,
            user,
            move |store| store.collect_sales(user, &claimed, (currency, amount)),
            move |line| News::Collected {
                offers,
                amount,
                after,
                line,
            },
        );
    }

    pub(super) fn sales_collected(
        &mut self,
        id: ConnectionId,
        offers: &[i32],
        amount: i32,
        line: Option<Booked>,
        after: After,
        now: Moment,
    ) {
        let currency = self.house.market.currency;
        if let Some(line) = &line {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.purse.settle(currency, line);
            }
            self.tell_price(id, currency, amount);
        }
        self.sales_seen_to(id, offers, line.is_some(), after, now.seconds());
    }

    fn sales_seen_to(
        &mut self,
        id: ConnectionId,
        offers: &[i32],
        is_paid: bool,
        after: After,
        at: i64,
    ) {
        if let Some(guest) = self.guest_mut(id) {
            for &offer in offers {
                guest.stall.release(offer, is_paid);
            }
            if after == After::Cleared {
                guest.stall.forget_sold_collectibles();
            }
        }
        self.market_seen_to(id, after, &[], at);
    }
}

/// What the database has said, unless something went wrong.
fn known<T>(answer: Result<T, StoreError>, user: i32) -> Option<T> {
    answer
        .inspect_err(|error| tracing::error!(user, %error, "nothing came of it on the marketplace"))
        .ok()
}
