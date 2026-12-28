//! Collectibles, for the hotel's tests: what the tables would hold.

use std::collections::HashMap;

use polaris_game::room::profile::Gender;
use polaris_server::collectible::{
    Collection, Collector, Due, Gains, Handover, LevelReward, Lot, Outfit, Product, Relic,
    StampOffer, Token, Way, WornOutfit, draw,
};
use polaris_server::purse::{Booked, Booking, Verdict};
use polaris_server::sample;

use crate::memory::Tables;

#[derive(Debug, Default)]
pub(crate) struct Cabinet {
    pub(crate) products: Vec<Product>,
    pub(crate) collections: Vec<Collection>,
    pub(crate) rewards: Vec<LevelReward>,
    /// Whose each is.
    pub(crate) tokens: Vec<(i32, Token)>,
    had: HashMap<(i32, String), i32>,
    spent: Vec<(String, i64, i32)>,
    pub(crate) stamps: HashMap<i32, i32>,
    highest: HashMap<i32, i32>,
    pub(crate) relics: Vec<Relic>,
    pub(crate) offers: Vec<StampOffer>,
    /// What may be in which furniture.
    pub(crate) boxes: HashMap<i32, Vec<Lot>>,
    /// Which products are looks.
    pub(crate) looks: Vec<(String, String, Gender)>,
    pub(crate) worn: HashMap<i32, WornOutfit>,
}

impl Cabinet {
    pub(crate) fn collector(&self, user: i32) -> Collector {
        let tokens = self.tokens.iter().filter(|(owner, _)| *owner == user);
        let had = self.had.iter().filter(|((by, _), _)| *by == user);
        let spent = self.spent.iter().filter(|(_, _, by)| *by != user);
        Collector {
            products: self.products.clone(),
            collections: self.collections.clone(),
            rewards: self.rewards.clone(),
            tokens: tokens.map(|(_, token)| token.clone()).collect(),
            had: had.map(|((_, key), had)| (key.clone(), *had)).collect(),
            spent: spent.map(|(key, id, _)| (key.clone(), *id)).collect(),
            stamps: self.stamps.get(&user).copied().unwrap_or(0),
            highest: self.highest.get(&user).copied().unwrap_or(0),
        }
    }

    pub(crate) fn raise(&mut self, user: i32, score: i32) -> i32 {
        let highest = self.highest.entry(user).or_insert(0);
        *highest = score.max(*highest);
        *highest
    }

    pub(crate) fn mint(&mut self, user: i32, code: &str) -> Option<Token> {
        let mut products = self.products.iter_mut();
        let product = products.find(|product| product.code == code && product.has_more())?;
        product.minted += 1;
        let token = Token {
            id: 100 + i64::try_from(self.tokens.len()).unwrap(),
            product: code.to_owned(),
            serial: product.minted,
        };
        self.tokens.push((user, token.clone()));
        Some(token)
    }

    fn settle(&mut self, user: i32, due: &Due) -> Vec<Token> {
        let minted = (0..due.times.1).map_while(|_| self.mint(user, &due.product));
        let minted: Vec<Token> = minted.collect();
        let had = self.had.entry((user, due.key.clone())).or_insert(0);
        *had += i32::try_from(minted.len()).unwrap();
        let spent = due.tokens.iter().map(|&id| (due.key.clone(), id, user));
        self.spent.extend(spent);
        minted
    }

    pub(crate) fn outfits(&self, user: i32) -> Vec<Outfit> {
        let theirs = self.tokens.iter().filter(|(owner, _)| *owner == user);
        theirs
            .filter_map(|(_, token)| {
                let mut looks = self.looks.iter();
                let (_, figure, gender) = looks.find(|(code, ..)| *code == token.product)?;
                Some(Outfit {
                    token: token.id,
                    figure: figure.clone(),
                    gender: *gender,
                    sort: "habbo:avatar".to_owned(),
                })
            })
            .collect()
    }
}

impl Tables {
    /// Takes what something costs, if they have it.
    fn charge(&mut self, booking: Option<&Booking>) -> Option<Vec<Booked>> {
        let Some(booking) = booking else {
            return Some(Vec::new());
        };
        match self.book_money(std::slice::from_ref(booking)) {
            Verdict::Done(lines) => Some(lines),
            Verdict::Refused(_) => None,
        }
    }

    pub(crate) fn collect(
        &mut self,
        user: i32,
        way: &Way,
        delivers: bool,
        now: i64,
    ) -> Option<Gains> {
        let mut gains = Gains::default();
        gains.tokens = match way {
            Way::Given(code) | Way::Sent(code) => {
                self.cabinet.mint(user, code).into_iter().collect()
            }
            Way::Bought(code, booking) => {
                let line = self.charge(Some(booking))?.pop()?;
                gains
                    .receipt
                    .paid
                    .push((booking.currency, booking.amount, line));
                self.cabinet.mint(user, code).into_iter().collect()
            }
            Way::Set(set, is_bonus) => {
                let due = self.cabinet.collector(user);
                let due = due.due_for_set(set, *is_bonus, now)?;
                self.cabinet.settle(user, &due)
            }
            Way::Levels(step) => {
                let due = self.cabinet.collector(user).due_for_levels(*step, now);
                let due = due.iter().map(|due| self.cabinet.settle(user, due));
                due.flatten().collect()
            }
            Way::Relic(item, article) => {
                let mut relics = self.cabinet.relics.iter();
                let relic = relics.find(|relic| relic.article == *article)?.clone();
                let stamps = self.cabinet.stamps.entry(user).or_insert(0);
                if !relic.is_open(now) || *stamps < relic.price {
                    return None;
                }
                *stamps -= relic.price;
                self.furniture.remove(item)?;
                self.cabinet
                    .mint(user, &relic.product)
                    .into_iter()
                    .collect()
            }
            Way::Box(item, article) => {
                let lots = self.cabinet.boxes.get(article)?;
                let code = draw(lots, &mut |_| 0)?.0.clone();
                self.furniture.remove(item)?;
                self.cabinet.mint(user, &code).into_iter().collect()
            }
        };
        if gains.tokens.is_empty() {
            return None;
        }
        for token in gains.tokens.iter().filter(|_| delivers) {
            let mut products = self.cabinet.products.iter();
            let product = products.find(|product| product.code == token.product);
            let product = product.filter(|product| product.is_furniture());
            if let Some(article) = product.and_then(|product| product.thing.parse().ok()) {
                let mut item = sample::stored(7000, user);
                item.article = article;
                self.furniture.insert(7000, item.clone());
                gains.receipt.furniture.push(item);
            }
        }
        Some(gains)
    }

    pub(crate) fn sell_stamps(
        &mut self,
        user: i32,
        amount: i32,
        booking: Option<&Booking>,
    ) -> Option<(Option<Booked>, i32)> {
        let paid = self.charge(booking)?;
        let stamps = self.cabinet.stamps.entry(user).or_insert(0);
        *stamps += amount;
        Some((paid.into_iter().next(), *stamps))
    }

    pub(crate) fn hand_on(
        &mut self,
        (from, to): (i32, i32),
        booking: Option<&Booking>,
    ) -> Option<Handover> {
        let paid = self.charge(booking)?;
        let mut tokens = Vec::new();
        for (owner, token) in &mut self.cabinet.tokens {
            if *owner == from {
                *owner = to;
                tokens.push(token.clone());
            }
        }
        let paid = paid.into_iter().next();
        Some(Handover { tokens, paid })
    }

    pub(crate) fn dress_up(
        &mut self,
        user: i32,
        token: i64,
        (look, gender): (&str, Gender),
    ) -> Option<Outfit> {
        let outfits = self.cabinet.outfits(user);
        let new = outfits.into_iter().find(|outfit| outfit.token == token)?;
        let worn = self.cabinet.worn.get(&user);
        let worn = worn.filter(|worn| worn.is_worn(look));
        let before = worn.map_or_else(|| (look.to_owned(), gender), |worn| worn.before.clone());
        let worn = WornOutfit {
            token,
            figure: new.figure.clone(),
            before,
        };
        self.cabinet.worn.insert(user, worn);
        Some(new)
    }
}
