//! Looking around in the shop.

use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::session::ShopRequest;
use crate::shop::packet::{self, Counter, Shopper};
use crate::shop::{Mode, Offer, Page, Wing, has_recent};
use crate::store::StoreError;

/// Whoever holds this sees the numbers of pages, and those that are shut.
const SEES_NUMBERS: &str = "acc_catalog_ids";

/// What has been looked up for somebody who looks around in the shop.
#[derive(Debug)]
pub enum Browse {
    /// The newest offer they have seen, for the index of the shop of this name.
    Index(String, Result<i32, StoreError>),
    /// What they have bought, for a page that shows it.
    Recent {
        /// Which page.
        page: i32,
        /// The offer it is to show first.
        first: i32,
        /// The shop as they asked for it.
        shop: String,
        /// The offers they have bought from, the latest first.
        bought: Result<Vec<i32>, StoreError>,
    },
}

impl Hotel {
    /// Somebody wants something of the shop.
    pub(super) fn serve_shop(&mut self, id: ConnectionId, request: ShopRequest, now: Moment) {
        let Some(guest) = self.guest(id) else { return };
        let user = guest.account.id;
        let care = &self.house.shop;
        match request {
            ShopRequest::Recycler(request) => self.use_recycler(id, request, now),
            ShopRequest::Index(shop) => self.show_index(id, shop, now),
            ShopRequest::Open { page, first, shop } => self.open_page(id, page, first, shop, now),
            ShopRequest::Find(offer) => {
                let Some(shopper) = self.shopper(id, now) else {
                    return;
                };
                let found = self.shop.find(offer, shopper.rank, shopper.is_in_club);
                if let Some(offer) = found {
                    self.tell(id, packet::found(self.counter(now), offer));
                }
            }
            ShopRequest::Buy(wish) => self.buy(id, wish, now),
            ShopRequest::Give(wish, wrap) => self.buy_for(id, wish, wrap, now),
            ShopRequest::SeeDeal => self.see_deal(id, now),
            ShopRequest::TakeDeal(deal, times) => self.want_deal(id, deal, times, now),
            ShopRequest::LeaveDeal(deal, state) => self.leave_deal(id, deal, state),
            ShopRequest::HandIn(code) => self.hand_in(id, code, now),
            ShopRequest::Breeds(pet) => self.show_breeds(id, &pet),
            ShopRequest::CheckName(name) => self.check_pet_name(id, &name),
            ShopRequest::Discount => self.tell(id, packet::discount(care)),
            ShopRequest::Gifts => self.tell(id, packet::gifts(&self.shop, care)),
            ShopRequest::SeeNewest => {
                let newest = self.shop.newest().filter(|_| care.announces_the_new);
                if let Some(newest) = newest {
                    self.desk
                        .note(key(user), "what somebody has seen", move |store| {
                            store.see_newest(user, newest)
                        });
                }
            }
            ShopRequest::Products {
                version,
                asked,
                page,
                shop,
            } => {
                let wing = Mode::of(&shop).wing();
                let shown = self
                    .page_for(id, wing, page, now)
                    .filter(|_| version == packet::VERSION)
                    .map(|page| (wing, page));
                self.tell(id, packet::products(self.counter(now), &asked, page, shown));
            }
            ShopRequest::Runtime { version, asked } => {
                let is_known = version == packet::VERSION;
                self.tell(id, packet::runtime(care, &asked, is_known));
            }
        }
    }

    /// Something has been looked up for somebody who looks around.
    pub(super) fn browsed_shop(&self, id: ConnectionId, browse: Browse, now: Moment) {
        let Some(shopper) = self.shopper(id, now) else {
            return;
        };
        match browse {
            Browse::Index(shop, seen) => {
                let newest = self.shop.newest_for(shopper.rank, shopper.is_in_club);
                let has_news = seen
                    .inspect_err(|error| tracing::error!(%error, "what is new is not known"))
                    .is_ok_and(|seen| newest.is_some_and(|newest| newest > seen));
                self.tell(id, packet::index(&self.shop, shopper, &shop, has_news));
            }
            Browse::Recent {
                page,
                first,
                shop,
                bought,
            } => {
                let bought = bought.unwrap_or_else(|error| {
                    tracing::error!(%error, "what somebody has bought is not known");
                    Vec::new()
                });
                let recent: Vec<&Offer> = bought
                    .into_iter()
                    .filter_map(|offer| self.shop.offer(Wing::Normal, offer))
                    .filter(|offer| !self.is_alive(offer))
                    .collect();
                if let Some(page) = self.page_for(id, Mode::of(&shop).wing(), page, now) {
                    let packet = packet::opened(self.counter(now), page, &recent, (first, &shop));
                    self.tell(id, packet);
                }
            }
        }
    }

    /// Whether there is a pet or a bot in an offer.
    fn is_alive(&self, offer: &Offer) -> bool {
        let articles = offer.articles.iter();
        articles
            .filter_map(|&article| self.catalogue.article(article))
            .any(|article| article.is_pet() || article.is_bot())
    }

    fn show_index(&self, id: ConnectionId, shop: String, now: Moment) {
        let Some(shopper) = self.shopper(id, now) else {
            return;
        };
        let has_new = self.house.shop.announces_the_new
            && shop.eq_ignore_ascii_case("normal")
            && self
                .shop
                .newest_for(shopper.rank, shopper.is_in_club)
                .is_some();
        let user = self.guest(id).map(|guest| guest.account.id);
        let Some(user) = user.filter(|_| has_new) else {
            self.tell(id, packet::index(&self.shop, shopper, &shop, false));
            if !shop.eq_ignore_ascii_case("normal") {
                self.tell_builder(id, now);
            }
            return;
        };
        self.desk.ask(
            key(user),
            move |store| store.newest_seen(user),
            move |seen| Message::ShopBrowsed(id, Browse::Index(shop, seen)),
        );
    }

    fn open_page(&self, id: ConnectionId, number: i32, first: i32, shop: String, now: Moment) {
        let wing = Mode::of(&shop).wing();
        let Some(page) = self.page_for(id, wing, number, now) else {
            let hidden = self
                .shop
                .page(wing, number)
                .filter(|page| number > 0 && !page.record.is_visible);
            if let Some(page) = hidden {
                let about = [("%pagename%", page.record.caption.as_str())];
                self.report_forgery(id, "scripter.warning.catalog.page", &about, now);
            }
            return;
        };
        if page.record.sells_room() && Mode::of(&shop).wing() == Wing::Normal {
            return self.look_into_room(id, (number, page.record.room), first, shop);
        }
        if !has_recent(page) {
            let packet = packet::opened(self.counter(now), page, &[], (first, &shop));
            self.tell(id, packet);
            return;
        }
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        self.desk.ask(
            key(user),
            move |store| store.bought_by(user),
            move |bought| {
                let browse = Browse::Recent {
                    page: number,
                    first,
                    shop,
                    bought,
                };
                Message::ShopBrowsed(id, browse)
            },
        );
    }

    /// A page, if somebody may open it.
    fn page_for(&self, id: ConnectionId, wing: Wing, page: i32, now: Moment) -> Option<&Page> {
        let shopper = self.shopper(id, now)?;
        self.shop
            .page(wing, page)
            .filter(|page| page.record.id > 0)
            .filter(|page| page.opens_for(shopper.rank, shopper.sees_numbers))
    }

    pub(super) fn shopper(&self, id: ConnectionId, now: Moment) -> Option<Shopper> {
        let account = &self.guest(id)?.account;
        Some(Shopper {
            rank: account.rank.id,
            is_in_club: account.is_in_club(now.seconds()),
            sees_numbers: account.rank.holds(SEES_NUMBERS),
        })
    }

    pub(super) fn counter(&self, now: Moment) -> Counter<'_> {
        Counter {
            shop: &self.shop,
            catalogue: &self.catalogue,
            care: &self.house.shop,
            bubbles: &self.editor.bubbles,
            now: now.seconds(),
        }
    }
}
