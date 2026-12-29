//! Taking over what was changed in the shop while the hotel is open.
//!
//! Of a page only whether it is in the list and can be opened is taken over. The rest is there once the shop is
//! read again, which is the emulator's as well.

use std::collections::VecDeque;
use std::hash::{BuildHasher as _, RandomState};

use super::contents::Contents;
use super::offer::{Offer, StoredOffer};
use super::page::Wing;
use super::{Shelves, Shop, ShopCare, sort};
use crate::furniture::Catalogue;
use crate::order::Slots;
use crate::studio::{Edition, Restock};

/// What stands before the number of an offer that is part of another.
const ANOTHER: char = '@';

impl Shop {
    /// Takes over something that was changed.
    pub fn reshelve(&mut self, change: Restock, catalogue: &Catalogue, care: &ShopCare) {
        match change {
            Restock::Page {
                side,
                page,
                is_visible,
                is_enabled,
            } => {
                let shelves = self.shelves_mut(side.wing());
                if let Some(page) = shelves.pages.get_mut(&page) {
                    page.record.is_visible = is_visible;
                    page.record.is_enabled = is_enabled;
                }
            }
            Restock::Offer {
                side,
                offer,
                record,
                edition,
            } => {
                let wing = side.wing();
                match record {
                    None => {
                        if wing == Wing::Normal {
                            self.editions.remove(&offer);
                        }
                        self.shelves_mut(wing).take_off(offer);
                    }
                    Some(mut record) => {
                        if wing == Wing::Normal && record.edition > 0 {
                            record.edition = record.edition.max(edition.total);
                            self.number_on(offer, edition, care);
                        }
                        let offer = self.made_up(*record, catalogue);
                        self.shelves_mut(wing).put(offer, care);
                    }
                }
                self.look_again(catalogue);
            }
        }
    }

    /// Looks again into what is made of other offers, which go along with those.
    fn look_again(&mut self, catalogue: &Catalogue) {
        for wing in [Wing::Normal, Wing::Builders] {
            let offers = self.shelves(wing).offers.values();
            let made = offers.filter(|offer| offer.record.contents.contains(ANOTHER));
            let made: Vec<Offer> = made
                .map(|offer| self.made_up(offer.record.clone(), catalogue))
                .collect();
            for offer in made {
                self.shelves_mut(wing).offers.insert(offer.record.id, offer);
            }
        }
    }

    /// An offer with what is in it at this moment. What it names is one of everybody's.
    fn made_up(&self, record: StoredOffer, catalogue: &Catalogue) -> Offer {
        let written = (record.contents.as_str(), record.amount);
        let contents = Contents::read(written, |other| {
            self.normal.written(other).filter(|_| other != record.id)
        });
        Offer::new(record, contents, catalogue)
    }

    const fn shelves_mut(&mut self, wing: Wing) -> &mut Shelves {
        match wing {
            Wing::Normal => &mut self.normal,
            Wing::Builders => &mut self.builders,
        }
    }

    /// Adds the new ones of an offer. Those somebody is buying just now stay out.
    fn number_on(&mut self, offer: i32, edition: Edition, care: &ShopCare) {
        let known = self.editions.get(&offer);
        if known.is_some() && edition.new.is_empty() {
            return;
        }
        let known = known.map_or(edition.left, |left| left.iter().copied().collect());
        let mut left: Vec<i32> = known.into_iter().chain(edition.new).collect();
        if care.shuffles_editions {
            let hash = RandomState::new();
            left.sort_by_cached_key(|&number| hash.hash_one(number));
        } else {
            left.reverse();
        }
        self.editions.insert(offer, VecDeque::from(left));
    }
}

impl Shelves {
    /// What an offer is found by is no longer known.
    fn forget(&mut self, offer: i32) {
        let Some(offer) = self.offers.get(&offer) else {
            return;
        };
        let Some(number) = offer.found_by() else {
            return;
        };
        self.finds.remove(&number);
        if let Some(page) = self.pages.get_mut(&offer.record.page)
            && let Some(at) = page.finds.iter().position(|&other| other == number)
        {
            page.finds.remove(at);
        }
    }

    /// Takes an offer off its page. Those that sell the same as that page have it still.
    fn leave_page(&mut self, offer: i32) {
        let page = self.offers.get(&offer).map(|offer| offer.record.page);
        if let Some(page) = page.and_then(|page| self.pages.get_mut(&page)) {
            page.unsorted.retain(|&other| other != offer);
            page.offers.retain(|&other| other != offer);
        }
    }

    fn take_off(&mut self, offer: i32) {
        self.forget(offer);
        self.leave_page(offer);
        let mut pages = self.pages.values();
        if !pages.any(|page| page.unsorted.contains(&offer)) {
            self.offers.remove(&offer);
        }
    }

    /// Puts an offer where it belongs. What keeps one out when the shop is read does not here, which is the
    /// emulator's as well.
    fn put(&mut self, offer: Offer, care: &ShopCare) {
        let record = &offer.record;
        let id = record.id;
        let was = self.offers.get(&id).map(|offer| offer.record.page);
        if was.is_none() && record.contents == "0" && record.icon <= 0 {
            return;
        }
        let page = record.page;
        self.forget(id);
        if was != Some(page) {
            self.leave_page(id);
        }
        let found_by = offer.found_by();
        if let Some(page) = self.pages.get_mut(&page) {
            if !page.unsorted.contains(&id) {
                let mut slots = Slots::default();
                slots.put_all(&page.unsorted);
                slots.put(id);
                page.unsorted = slots.all();
            }
            if let Some(number) = found_by {
                page.finds.push(number);
                self.finds.insert(number, id);
            }
            self.offers.insert(id, offer);
        } else if was.is_some() && self.pages.values().any(|page| page.unsorted.contains(&id)) {
            self.offers.insert(id, offer);
        } else {
            self.offers.remove(&id);
        }
        for page in self.pages.values_mut() {
            if page.unsorted.contains(&id) {
                let offers = page.unsorted.iter().filter_map(|id| self.offers.get(id));
                let mut sold: Vec<&Offer> = offers.collect();
                sort(&mut sold, care);
                page.offers = sold.iter().map(|offer| offer.record.id).collect();
            }
        }
    }
}
