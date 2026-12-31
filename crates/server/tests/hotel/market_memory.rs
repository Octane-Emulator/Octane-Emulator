//! The marketplace as it is kept without a database.

use std::collections::{BTreeMap, HashMap};

use octane_game::furniture::Mount;
use octane_server::market::{
    CollectibleErrand, CollectibleUpshot, Errand, Lot, Offer, Posting, PrivateOffer, Recall, Sale,
    Search, Source, State, Stats, Upshot, WINDOW, Ware, with_commission,
};
use octane_server::purse::{Booked, Booking, Currency, Verdict};

use crate::memory::Tables;

/// An offer, and what is written down beside it.
#[derive(Debug, Clone)]
pub(crate) struct KeptOffer {
    pub(crate) item: i32,
    pub(crate) seller: i32,
    pub(crate) recipient: i32,
    pub(crate) is_claimed: bool,
    pub(crate) offer: Offer,
}

#[derive(Debug, Default)]
pub(crate) struct Market {
    pub(crate) offers: BTreeMap<i32, KeptOffer>,
    pub(crate) tokens: HashMap<i32, i32>,
    /// How often somebody has looked for something.
    pub(crate) searches: usize,
}

const NOBODY: i32 = -1;

impl Tables {
    /// Puts a copy up for sale as it was before the hotel opened.
    pub(crate) fn put_up(&mut self, id: i32, item: i32, (seller, price): (i32, i32), posted: i64) {
        self.furniture.get_mut(&item).unwrap().owner = NOBODY;
        let offer = Offer {
            id,
            ware: self.ware(item, false),
            price,
            state: State::Open,
            posted,
            sold: 0,
        };
        let kept = KeptOffer {
            item,
            seller,
            recipient: 0,
            is_claimed: false,
            offer,
        };
        self.market.offers.insert(id, kept);
    }

    fn ware(&self, item: i32, is_collectible: bool) -> Ware {
        let item = &self.furniture[&item];
        let mut articles = self.catalogue.iter();
        let article = articles.find(|article| article.definition.id == item.article);
        let definition = &article.unwrap().definition;
        Ware {
            sprite: definition.sprite,
            is_on_wall: definition.mount == Mount::Wall,
            name: definition.name.clone(),
            limited: item.limited,
            poster: String::new(),
            is_collectible,
        }
    }

    pub(crate) fn offers_of(&self, user: i32) -> Vec<Offer> {
        let offers = self.market.offers.values();
        let theirs = offers.filter(|kept| kept.seller == user && !kept.is_claimed);
        theirs.map(|kept| kept.offer.clone()).collect()
    }

    /// What is for sale, an offer at a time, the cheapest first.
    pub(crate) fn search_market(&mut self, search: &Search) -> Vec<Lot> {
        self.market.searches += 1;
        let offers = self.market.offers.values().filter(|kept| {
            kept.offer.state == State::Open
                && kept.recipient == 0
                && kept.offer.ware.name.contains(&search.text)
                && (search.source == Source::All
                    || (search.source == Source::Collectibles) == kept.offer.ware.is_collectible)
        });
        let mut lots: Vec<Lot> = offers
            .map(|kept| Lot {
                offer: kept.offer.id,
                ware: kept.offer.ware.clone(),
                price: kept.offer.price,
                average: 0,
                count: 1,
            })
            .collect();
        lots.sort_by_key(|lot| lot.price);
        lots
    }

    pub(crate) fn market_stats(&self, which: impl Fn(&Ware) -> bool) -> Stats {
        let offers = self.market.offers.values();
        let open = offers.filter(|kept| kept.offer.state == State::Open && which(&kept.offer.ware));
        let prices: Vec<i32> = open.map(|kept| kept.offer.price).collect();
        Stats {
            count: prices.len().try_into().unwrap(),
            lowest: prices.into_iter().min().unwrap_or(0),
            ..Stats::default()
        }
    }

    fn sell(&mut self, id: i32, buyer: i32, at: i64) -> KeptOffer {
        let kept = self.market.offers.get_mut(&id).unwrap();
        (kept.offer.state, kept.offer.sold) = (State::Sold, at);
        let kept = kept.clone();
        self.furniture.get_mut(&kept.item).unwrap().owner = buyer;
        kept
    }

    pub(crate) fn buy_offer(&mut self, errand: &Errand) -> Upshot {
        let offers = &self.market.offers;
        let Some(kept) = offers.get(&errand.offer).cloned() else {
            return Upshot::SoldOut;
        };
        let is_open = |kept: &KeptOffer| {
            kept.offer.state == State::Open
                && kept.offer.posted >= errand.now - WINDOW
                && kept.seller != errand.buyer
                && !kept.offer.ware.is_collectible
        };
        if !is_open(&kept) || ![0, errand.buyer].contains(&kept.recipient) {
            let same = offers.values().filter(|other| {
                is_open(other)
                    && other.recipient == 0
                    && other.offer.ware.sprite == kept.offer.ware.sprite
            });
            let other = same.min_by_key(|other| other.offer.price);
            return other.map_or(Upshot::SoldOut, |other| Upshot::Instead {
                offer: other.offer.id,
                price: with_commission(other.offer.price),
            });
        }
        let price = with_commission(kept.offer.price);
        if price > errand.has {
            return Upshot::TooDear(price);
        }
        let booking = Booking::grant(errand.buyer, errand.currency, -price, "buy");
        let Verdict::Done(lines) = self.book_money(&[booking]) else {
            return Upshot::SoldOut;
        };
        self.sell(errand.offer, errand.buyer, errand.now);
        Upshot::Sold(Box::new(Sale {
            offer: errand.offer,
            seller: kept.seller,
            item: self.furniture[&kept.item].clone(),
            price,
            paid: lines[0],
            earned: None,
        }))
    }

    pub(crate) fn buy_collectible(&mut self, errand: &CollectibleErrand) -> CollectibleUpshot {
        let offers = self.market.offers.values().filter(|kept| {
            let ware = &kept.offer.ware;
            kept.offer.state == State::Open && ware.is_collectible && ware.name == errand.name
        });
        let (own, others): (Vec<_>, Vec<_>) = offers
            .cloned()
            .partition(|kept| kept.seller == errand.buyer);
        let cheapest = others.into_iter().min_by_key(|kept| kept.offer.price);
        let Some(KeptOffer { offer, seller, .. }) = cheapest else {
            return if own.is_empty() {
                CollectibleUpshot::SoldOut
            } else {
                CollectibleUpshot::Own
            };
        };
        if offer.price > errand.price {
            return CollectibleUpshot::Dearer(offer.id, offer.price);
        }
        if offer.price > errand.has {
            return CollectibleUpshot::TooPoor(offer.id, offer.price);
        }
        let earned = errand.care.payout(offer.price);
        let currency = errand.care.currency;
        let bookings = [
            Booking::grant(errand.buyer, currency, -offer.price, "buy"),
            Booking::grant(seller, currency, earned, "earn"),
        ];
        let Verdict::Done(lines) = self.book_money(&bookings) else {
            return CollectibleUpshot::Failed;
        };
        let kept = self.sell(offer.id, errand.buyer, errand.now);
        self.market.offers.get_mut(&offer.id).unwrap().is_claimed = true;
        CollectibleUpshot::Sold(Box::new(Sale {
            offer: offer.id,
            seller,
            item: self.furniture[&kept.item].clone(),
            price: offer.price,
            paid: lines[0],
            earned: Some((earned, lines[1])),
        }))
    }

    pub(crate) fn post_offers(&mut self, posting: &Posting) -> Vec<(i32, i32)> {
        let mut posted = Vec::new();
        for &item in &posting.items {
            if posting.takes_token {
                let tokens = self.market.tokens.entry(posting.seller).or_default();
                if *tokens == 0 {
                    continue;
                }
                *tokens -= 1;
            }
            let id = self.market.offers.keys().max().map_or(1, |last| last + 1);
            self.put_up(id, item, (posting.seller, posting.price), posting.now);
            let kept = self.market.offers.get_mut(&id).unwrap();
            kept.recipient = posting.recipient;
            if let Some((_, state)) = posting.statues.iter().find(|(statue, _)| *statue == item) {
                self.promises.0.remove(&item);
                if let Some(state) = state {
                    let statue = self.furniture.get_mut(&item).unwrap();
                    state.clone_into(&mut statue.state);
                }
            }
            kept.offer.ware.is_collectible = posting.collectible.is_some();
            posted.push((item, id));
        }
        posted
    }

    pub(crate) fn take_back(&mut self, user: i32, offers: &[i32]) -> Vec<(i32, Recall)> {
        let mut recalled = Vec::new();
        for &offer in offers {
            let kept = self.market.offers.get(&offer).cloned();
            let recall = match kept.filter(|kept| kept.seller == user) {
                None => Recall::NotTheirs,
                Some(kept) if kept.offer.state == State::Sold => Recall::Stays,
                Some(kept) => {
                    self.market.offers.remove(&offer);
                    let item = self.furniture.get_mut(&kept.item).unwrap();
                    item.owner = user;
                    Recall::Back(Box::new(item.clone()))
                }
            };
            recalled.push((offer, recall));
        }
        recalled
    }

    pub(crate) fn collect_sales(
        &mut self,
        user: i32,
        offers: &[i32],
        (currency, amount): (Currency, i32),
    ) -> Option<Booked> {
        for offer in offers {
            let kept = self.market.offers.get_mut(offer).unwrap();
            if kept.offer.state != State::Sold || kept.is_claimed {
                return None;
            }
            kept.is_claimed = true;
        }
        self.book_money(&[Booking::grant(user, currency, amount, "sales")])
            .first()
    }

    pub(crate) fn buy_market_tokens(
        &mut self,
        user: i32,
        price: i32,
        batch: i32,
    ) -> Option<(i32, Option<Booked>)> {
        let booking = Booking::grant(user, Currency::CREDITS, -price, "tokens");
        let line = self.book_money(&[booking]).first()?;
        let tokens = self.market.tokens.entry(user).or_default();
        *tokens += batch;
        Some((*tokens, Some(line)))
    }

    pub(crate) fn private_offers(&self, user: i32) -> Vec<PrivateOffer> {
        let offers = self.market.offers.values();
        let theirs =
            offers.filter(|kept| kept.recipient == user && kept.offer.state == State::Open);
        theirs
            .map(|kept| PrivateOffer {
                id: kept.offer.id,
                price: with_commission(kept.offer.price),
                is_on_wall: kept.offer.ware.is_on_wall,
                sprite: kept.offer.ware.sprite,
                seller: format!("user-{}", kept.seller),
                minutes: 9,
            })
            .collect()
    }
}
