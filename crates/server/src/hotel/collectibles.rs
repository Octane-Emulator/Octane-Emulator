//! Collectibles: what somebody has of them, and all the ways to come by them. See [`collectible`](crate::collectible).

use octane_game::{Command, End, Item, ItemId, VisitId};
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::command::Typist;
use super::entrance::key;
use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::account::Account;
use crate::account::packet::{looks_like, may_trade};
use crate::clothing::packet::wardrobe;
use crate::collectible::packet::{self, Passing};
use crate::collectible::{
    Collector, Gains, Handover, Outfit, Product, Token, Way, is_code, is_wallet_of,
};
use crate::command::Typed;
use crate::furniture::packet::{BADGE, item_removed, items_are_new, out_of_date, things_are_new};
use crate::purse::{Booked, Booking, Currency, Name, Verdict, Worth};
use crate::session::CollectibleRequest;
use crate::shop::{Receipt, notice};
use crate::store::{Store, StoreError};

/// What somebody has come by, and what they have with that.
#[derive(Debug)]
pub(super) struct Acquired {
    gains: Gains,
    /// Everything they have. `None` when the database does not say, which is no reason not to give them what is theirs.
    after: Option<Collector>,
    /// The looks among that.
    outfits: Vec<Outfit>,
}

/// What came of buying something.
#[derive(Debug)]
enum Deal<T> {
    /// It is not for sale, there is no more of it, or they do not have the money.
    Refused,
    /// They may not spend anything.
    Locked,
    Done(T),
}

/// What came of passing everything on.
#[derive(Debug)]
enum Passed {
    Refused(Passing),
    /// They may not spend anything.
    Locked,
    Done {
        /// To whom.
        to: i32,
        fee: i32,
        handover: Handover,
        /// What both have now.
        after: Option<Box<(Collector, Collector)>>,
    },
}

/// What somebody has, with the highest score they ever had for it.
fn appraise(store: &dyn Store, user: i32) -> Result<Collector, StoreError> {
    let mut collector = store.collector(user)?;
    collector.highest = store.raise_score(user, collector.score())?;
    Ok(collector)
}

/// The same once something has been done that is not to be taken back when this cannot be said.
fn appraise_after(store: &dyn Store, user: i32) -> Option<Collector> {
    appraise(store, user)
        .inspect_err(|error| tracing::error!(user, %error, "it is not known what somebody has"))
        .ok()
}

/// What somebody pays, or `None` when it is for nothing.
fn price(user: i32, currency: Currency, amount: i32, reason: &str) -> Option<Booking> {
    (amount > 0).then(|| Booking {
        name: Name::New(format!("collectibles:{user}:{reason}"), String::new()),
        ..Booking::grant(user, currency, amount.saturating_neg(), reason)
    })
}

/// Gives somebody something, by a way that may not work.
pub(super) fn acquire(
    store: &dyn Store,
    user: i32,
    way: &Way,
    delivers: bool,
    now: i64,
) -> Result<Option<Acquired>, StoreError> {
    let Some(gains) = store.collect(user, way, delivers, now)? else {
        return Ok(None);
    };
    Ok(Some(Acquired {
        gains,
        after: appraise_after(store, user),
        outfits: store.outfits(user).unwrap_or_default(),
    }))
}

impl Hotel {
    /// A client asks something about collectibles.
    pub(super) fn see_to_collectibles(
        &mut self,
        id: ConnectionId,
        request: CollectibleRequest,
        now: Moment,
    ) {
        let Some(user) = self.user_on(id) else { return };
        if let CollectibleRequest::PassOn(name) = request {
            return self.pass_collection_on(id, user, &name);
        }
        let care = &self.house.collectibles;
        if !care.is_on {
            return;
        }
        let (step, now) = (care.step, now.seconds());
        match request {
            CollectibleRequest::Wallets => {
                self.tell(id, packet::wallets(user));
                self.tell_balances(id);
            }
            CollectibleRequest::Standing(wallet) if is_wallet_of(user, &wallet) => {
                self.ask_what_they_have(id, user, move |_, all| {
                    packet::standing(all.standing(step))
                });
            }
            CollectibleRequest::Sets(wallet) => {
                if !is_wallet_of(user, &wallet) {
                    return self.tell(id, packet::sets(&[], &self.catalogue));
                }
                self.ask_what_they_have(id, user, move |hotel, all| {
                    packet::sets(&all.progress(now), &hotel.catalogue)
                });
            }
            CollectibleRequest::ClaimSet(set, wallet, is_bonus) => {
                self.claim_set(id, user, (set, wallet), is_bonus);
            }
            CollectibleRequest::Shop => {
                self.ask_of_tables(id, <dyn Store>::collectible_products, |hotel, products| {
                    packet::shop(products, &hotel.catalogue)
                });
            }
            CollectibleRequest::Buy(product, wallet) => {
                self.buy_product(id, user, product, &wallet);
            }
            CollectibleRequest::Fee => self.ask_what_they_have(id, user, |hotel, all| {
                packet::fee(hotel.house.collectibles.fee_for(all.tokens.len()))
            }),
            CollectibleRequest::Rewards(wallet) => {
                if !is_wallet_of(user, &wallet) {
                    let nothing = Collector::default();
                    return self.tell(id, packet::rewards(user, &nothing, &[], &self.catalogue));
                }
                self.ask_what_they_have(id, user, move |hotel, all| {
                    let open = all.open_rewards(step, now);
                    packet::rewards(user, all, &open, &hotel.catalogue)
                });
            }
            CollectibleRequest::ClaimRewards => {
                self.collect(user, Way::Levels(step), move |hotel, acquired, now| {
                    let is_any = acquired.is_some();
                    if let Some(acquired) = acquired {
                        hotel.has_acquired(user, acquired, now);
                    }
                    hotel.tell(id, packet::rewards_claimed(is_any));
                });
            }
            CollectibleRequest::Inventory => self.ask_what_they_have(id, user, |hotel, all| {
                packet::inventory(all, &hotel.catalogue)
            }),
            _ => self.see_to_the_rest(id, user, request),
        }
    }

    /// The same, of what is not about sets and levels.
    fn see_to_the_rest(&mut self, id: ConnectionId, user: i32, request: CollectibleRequest) {
        let care = &self.house.collectibles;
        match request {
            CollectibleRequest::OpenBox(item) => {
                if self.whereabouts(id).is_none() {
                    return self.tell(id, packet::box_answer(false));
                }
                self.act(id, |visit| Command::UseUp(visit, item, End::Reward));
            }
            CollectibleRequest::Redeem(item) if care.redeems_emeralds => {
                self.act(id, |visit| Command::UseUp(visit, item, End::Emeralds));
            }
            CollectibleRequest::Relics => {
                self.ask_of_tables(id, <dyn Store>::relics, |hotel, relics| {
                    packet::relics(relics, &hotel.catalogue)
                });
            }
            CollectibleRequest::MayMint => self.tell(id, packet::may_mint(care.mints)),
            CollectibleRequest::StampOffers => {
                self.ask_of_tables(id, <dyn Store>::stamp_offers, |_, offers| {
                    packet::stamp_offers(offers)
                });
            }
            CollectibleRequest::Stamps(wallet) => {
                if !is_wallet_of(user, &wallet) {
                    return self.tell(id, packet::stamps(0));
                }
                self.ask_what_they_have(id, user, |_, all| packet::stamps(all.stamps));
            }
            CollectibleRequest::BuyStamps(offer, wallet) => {
                self.buy_stamps(id, user, offer, &wallet);
            }
            CollectibleRequest::Mint(item, wallet) => self.mint_relic(id, user, item, &wallet),
            CollectibleRequest::Outfits if care.dresses() => self.ask_of_tables(
                id,
                move |store| store.outfits(user),
                |_, outfits| packet::outfits(outfits),
            ),
            CollectibleRequest::PutOn(Some(token)) if care.dresses() => {
                self.put_outfit_on(user, token);
            }
            CollectibleRequest::Outfit if care.dresses() => self.tell_outfit(id, user),
            CollectibleRequest::Worn(unit) => self.act(id, |visit| Command::Identify(visit, unit)),
            _ => {}
        }
    }

    /// Asks the database something for a client, and tells it.
    fn ask_of_tables<T: Send + 'static>(
        &self,
        id: ConnectionId,
        question: impl FnOnce(&dyn Store) -> Result<T, StoreError> + Send + 'static,
        tell: impl FnOnce(&Self, &T) -> Result<Packet, WriteError> + Send + 'static,
    ) {
        self.ask_then(id.get(), question, move |hotel, answer, _| match answer {
            Ok(answer) => hotel.tell(id, tell(hotel, &answer)),
            Err(error) => tracing::error!(%error, "nothing is said about collectibles"),
        });
    }

    /// The same, of what somebody has.
    fn ask_what_they_have(
        &self,
        id: ConnectionId,
        user: i32,
        tell: impl FnOnce(&Self, &Collector) -> Result<Packet, WriteError> + Send + 'static,
    ) {
        self.ask_of_tables(id, move |store| appraise(store, user), tell);
    }

    /// Tells somebody how much they have of what collectibles are paid with.
    fn tell_balances(&self, id: ConnectionId) {
        let care = &self.house.collectibles;
        if let Some(guest) = self.guest(id) {
            let purse = &guest.account.purse;
            self.tell(id, packet::emeralds(purse.amount(care.emeralds)));
            self.tell(id, packet::silver(purse.amount(care.silver)));
        }
    }

    /// Has somebody come by collectibles this way, and says what they have got, if anything.
    fn collect(
        &self,
        user: i32,
        way: Way,
        then: impl FnOnce(&mut Self, Option<Acquired>, Moment) + Send + 'static,
    ) {
        let delivers = self.house.collectibles.delivers;
        let at = Moment::now().seconds();
        self.ask_then(
            MOVABLES,
            move |store| acquire(store, user, &way, delivers, at),
            move |hotel, acquired, now| {
                let acquired = acquired.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nothing is collected");
                    None
                });
                then(hotel, acquired, now);
            },
        );
    }

    /// Somebody has paid this, and hears it. Below zero it is what they lose.
    fn settle_for(&mut self, user: i32, currency: Currency, amount: i32, line: &Booked) {
        if let Some(guest) = self.guest_called(user) {
            guest.account.purse.settle(currency, line);
        }
        if let Some(&id) = self.connections.get(&user) {
            self.tell_price(id, currency, amount);
        }
    }

    /// Somebody has all of this from now on.
    fn has_acquired(&mut self, user: i32, acquired: Acquired, now: Moment) {
        let Acquired { gains, after, .. } = acquired;
        for (currency, amount, line) in &gains.receipt.paid {
            self.settle_for(user, *currency, *amount, line);
        }
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        self.is_delivered(id, gains.receipt, now);
        if let Some(after) = after {
            self.has_changed(id, (&gains.tokens, &[]), &after);
            if after.has_clothing(&gains.tokens) {
                self.may_wear(id, &after);
            }
        }
    }

    /// Somebody has what a collectible stands for.
    fn is_delivered(&mut self, id: ConnectionId, receipt: Receipt, now: Moment) {
        let items = self.catalogue.items(receipt.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        for item in items {
            self.tell(id, items_are_new([item.id].into_iter()));
            self.tell(id, out_of_date());
            if let Some(guest) = self.guest_mut(id) {
                guest.furniture.add(item);
            }
        }
        let received = self.texts.say(
            "commands.generic.cmd_badge.received",
            "Yahoooo! You've received a badge!",
        );
        for badge in &receipt.badges {
            self.badge_here(id, badge, "");
            self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
            self.tell(id, notice::badge_notice(&badge.code, &received));
        }
        for effect in receipt.effects {
            if let Some(guest) = self.guest_mut(id) {
                guest.closet.add(effect.number, effect.lasts, None);
            }
            self.tell(id, notice::effect(effect.number, effect.lasts));
        }
    }

    /// Tells somebody what they have come by and what is gone, and what they have come to with that.
    fn has_changed(&self, id: ConnectionId, (new, gone): (&[Token], &[Token]), after: &Collector) {
        let step = self.house.collectibles.step;
        self.tell(
            id,
            packet::inventory_changed(new, gone, after, &self.catalogue),
        );
        self.tell(id, packet::standing(after.standing(step)));
    }

    /// Somebody may wear the clothing they have, and no other.
    fn may_wear(&mut self, id: ConnectionId, after: &Collector) {
        if let Some(guest) = self.guest_mut(id) {
            guest.account.collected_parts = after.parts();
        }
        self.show_wardrobe(id);
    }

    /// Which clothing that is sold somebody may wear, with what they have as collectibles.
    pub(super) fn wardrobe_of(&self, account: &Account) -> Result<Packet, WriteError> {
        let parts: &[i32] = if self.house.collectibles.is_on {
            &account.collected_parts
        } else {
            &[]
        };
        wardrobe(&self.clothing, &account.clothing, parts)
    }

    /// Somebody wants what there is for having all of a set.
    fn claim_set(
        &self,
        id: ConnectionId,
        user: i32,
        (set, wallet): (String, String),
        is_bonus: bool,
    ) {
        if !is_wallet_of(user, &wallet) {
            return self.tell(id, packet::set_claimed(is_bonus, &set, &wallet, false));
        }
        let way = Way::Set(set.clone(), is_bonus);
        self.collect(user, way, move |hotel, acquired, now| {
            let is_given = acquired.is_some();
            if let Some(acquired) = acquired {
                hotel.has_acquired(user, acquired, now);
            }
            hotel.tell(id, packet::set_claimed(is_bonus, &set, &wallet, is_given));
        });
    }

    fn is_safety_locked(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.is_safety_locked)
    }

    /// Somebody buys one of a product.
    fn buy_product(&self, id: ConnectionId, user: i32, code: String, wallet: &str) {
        if !is_code(&code) || !is_wallet_of(user, wallet) {
            return self.tell(id, packet::bought(false));
        }
        let care = &self.house.collectibles;
        let (emeralds, delivers) = (care.emeralds, care.delivers);
        let is_locked = self.is_safety_locked(id);
        let at = Moment::now().seconds();
        let deal = move |store: &dyn Store| {
            let products = store.collectible_products()?;
            let mut sold = products
                .iter()
                .filter(|one| one.is_for_sale() && one.has_more());
            let Some(product) = sold.find(|product| product.code == code) else {
                return Ok(Deal::Refused);
            };
            if is_locked {
                return Ok(Deal::Locked);
            }
            let Some(booking) = price(user, emeralds, product.price, "collectibles.shop") else {
                return Ok(Deal::Refused);
            };
            let way = Way::Bought(code, booking);
            let acquired = acquire(store, user, &way, delivers, at)?;
            Ok(acquired.map_or(Deal::Refused, Deal::Done))
        };
        self.ask_then(MOVABLES, deal, move |hotel, deal, now| {
            let Some(acquired) = hotel.is_agreed(id, deal) else {
                return hotel.tell(id, packet::bought(false));
            };
            let products = acquired.after.as_ref().map(|after| after.products.clone());
            hotel.has_acquired(user, acquired, now);
            hotel.tell(id, packet::bought(true));
            hotel.tell_balances(id);
            if let Some(products) = products {
                hotel.tell(id, packet::shop(&products, &hotel.catalogue));
            }
        });
    }

    /// What somebody has got for their money. Whoever may not spend any is told that.
    fn is_agreed<T>(&self, id: ConnectionId, deal: Result<Deal<T>, StoreError>) -> Option<T> {
        match deal {
            Ok(Deal::Done(got)) => return Some(got),
            Ok(Deal::Refused) => {}
            Ok(Deal::Locked) => {
                self.is_locked(id);
            }
            Err(error) => tracing::error!(%error, "nothing is bought for a collection"),
        }
        None
    }

    /// Somebody buys stamps.
    fn buy_stamps(&self, id: ConnectionId, user: i32, offer: i32, wallet: &str) {
        if !is_wallet_of(user, wallet) {
            return self.tell(id, packet::bought(false));
        }
        let silver = self.house.collectibles.silver;
        let is_locked = self.is_safety_locked(id);
        let deal = move |store: &dyn Store| {
            let offers = store.stamp_offers()?;
            let mut offers = offers.into_iter().filter(|offer| offer.amount > 0);
            let Some(offer) = offers.find(|one| one.id == offer) else {
                return Ok(Deal::Refused);
            };
            let booking = price(user, silver, offer.price, "collectibles.stamps");
            if is_locked && booking.is_some() {
                return Ok(Deal::Locked);
            }
            let bought = store.buy_stamps(user, offer.amount, booking.as_ref())?;
            Ok(bought.map_or(Deal::Refused, |(paid, stamps)| {
                Deal::Done((offer.price, paid, stamps))
            }))
        };
        self.ask_then(MOVABLES, deal, move |hotel, deal, _| {
            let Some((price, paid, stamps)) = hotel.is_agreed(id, deal) else {
                return hotel.tell(id, packet::bought(false));
            };
            if let Some(paid) = paid {
                hotel.settle_for(user, silver, price.saturating_neg(), &paid);
            }
            hotel.tell(id, packet::bought(true));
            hotel.tell(id, packet::stamps(stamps));
            hotel.tell_balances(id);
        });
    }

    /// Somebody has furniture of theirs made into a collectible. It is not in their inventory while that is seen to.
    fn mint_relic(&mut self, id: ConnectionId, user: i32, item: ItemId, wallet: &str) {
        let may = self.house.collectibles.mints && is_wallet_of(user, wallet);
        let guest = self.guest_mut(id).filter(|_| may);
        // What is only rented is not theirs to give up for something they keep.
        let guest = guest.filter(|guest| {
            let held = guest.furniture.at_hand(item);
            held.is_some_and(|held| held.rented_for < 0)
        });
        let Some(item) = guest.and_then(|guest| guest.furniture.discard(item)) else {
            return self.tell(id, packet::minted(false));
        };
        let way = Way::Relic(item.id.get(), item.definition.id);
        self.collect(user, way, move |hotel, acquired, now| {
            let Some(acquired) = acquired else {
                if let Some(guest) = hotel.guest_called(user) {
                    guest.furniture.add(item);
                }
                return hotel.tell(id, packet::minted(false));
            };
            let stamps = acquired.after.as_ref().map(|after| after.stamps);
            hotel.tell(id, item_removed(item.shown_id()));
            hotel.tell(id, out_of_date());
            hotel.has_acquired(user, acquired, now);
            hotel.tell(id, packet::minted(true));
            if let Some(stamps) = stamps {
                hotel.tell(id, packet::stamps(stamps));
            }
        });
    }

    /// Somebody opens a box of theirs that stands in this room.
    pub(super) fn open_reward_box(&self, room: i32, item: &Item) {
        let (gift, user) = (item.id, item.owner.id);
        let way = Way::Box(gift.get(), item.definition.id);
        self.collect(user, way, move |hotel, acquired, now| {
            let id = hotel.connections.get(&user).copied();
            let Some(acquired) = acquired else {
                hotel.tell_room(room, Command::Spent(gift, false));
                if let Some(id) = id {
                    hotel.tell(id, packet::box_answer(false));
                }
                return;
            };
            let product = acquired.gains.tokens.first().and_then(|token| {
                let after = acquired.after.as_ref()?;
                after.product(&token.product)
            });
            let seen = product.map(|product| hotel.show_reward(user, product));
            hotel.tell_room(room, Command::Reveal(gift, seen.unwrap_or_default()));
            hotel.has_acquired(user, acquired, now);
            if let Some(id) = id {
                hotel.tell(id, packet::box_answer(true));
            }
        });
    }

    /// What everybody in the room sees of a box that somebody has opened.
    fn show_reward(&self, user: i32, product: &Product) -> Vec<Packet> {
        let show = |is_open| packet::box_opened(is_open, user, product, &self.catalogue);
        [show(false), show(true)]
            .into_iter()
            .filter_map(|packet| {
                packet
                    .inspect_err(|error| tracing::error!(%error, "a packet could not be written"))
                    .ok()
            })
            .collect()
    }

    /// Somebody changes something of theirs that stands in this room for emeralds.
    pub(super) fn redeem_emeralds(&self, room: i32, item: &Item) {
        let (gift, user) = (item.id, item.owner.id);
        let worth = Worth {
            currency: self.house.collectibles.emeralds,
            amount: item.definition.emeralds(),
        };
        let booking = Booking::for_furniture(user, gift.get(), worth, &item.definition.name);
        self.ask_then(
            MOVABLES,
            move |store| store.exchange(gift.get(), &booking),
            move |hotel, verdict: Result<Verdict, StoreError>, _| {
                let line = match verdict {
                    Ok(verdict) => verdict.first(),
                    Err(error) => {
                        tracing::error!(user, item = gift.get(), %error, "not exchanged");
                        None
                    }
                };
                let id = hotel.connections.get(&user).copied();
                let Some(line) = line else {
                    hotel.tell_room(room, Command::Spent(gift, false));
                    if let Some(id) = id {
                        hotel.tell(id, packet::not_redeemed(gift, false));
                    }
                    return;
                };
                hotel.tell_room(room, Command::Reveal(gift, Vec::new()));
                hotel.settle_for(user, worth.currency, worth.amount, &line);
                if let Some(guest) = id.and_then(|id| hotel.guest(id)) {
                    let emeralds = guest.account.purse.amount(worth.currency);
                    if let Some(id) = id {
                        hotel.tell(id, packet::emeralds(emeralds));
                    }
                }
            },
        );
    }

    /// Somebody puts on a look they have.
    fn put_outfit_on(&mut self, user: i32, token: i64) {
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        // What they have on for a while is not theirs to keep.
        let own = guest.own_figure.as_ref().unwrap_or(&guest.account.figure);
        let (look, gender) = (own.clone(), guest.account.gender);
        let at = Moment::now().seconds();
        self.ask_then(
            key(user),
            move |store| store.put_on(user, token, (&look, gender), at),
            move |hotel, outfit, _| {
                let outfit = outfit.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "a look is not put on");
                    None
                });
                let id = hotel.connections.get(&user).copied();
                let (Some(Outfit { figure, gender, .. }), Some(id)) = (outfit, id) else {
                    return;
                };
                if let Some(guest) = hotel.guest_mut(id) {
                    guest.account.figure.clone_from(&figure);
                    guest.account.gender = gender;
                    guest.own_figure = None;
                }
                hotel.tell(id, looks_like(&figure, gender));
                hotel.act(id, |visit| Command::Appear(visit, figure, gender));
                hotel.tell_friends(id);
            },
        );
    }

    /// Tells somebody which of their looks they wear, if they do.
    fn tell_outfit(&self, id: ConnectionId, user: i32) {
        self.ask_then(
            id.get(),
            move |store| store.outfit(user),
            move |hotel, outfit, _| match outfit {
                Ok(outfit) => {
                    let look = hotel.guest(id).map(|guest| guest.account.figure.as_str());
                    let worn = outfit.zip(look);
                    let worn = worn.filter(|(outfit, look)| outfit.is_worn(look));
                    if let Some((outfit, _)) = worn {
                        hotel.tell(id, packet::outfit(&outfit));
                    }
                }
                Err(error) => tracing::error!(user, %error, "nobody knows what somebody wears"),
            },
        );
    }

    /// Somebody wants to know which collectibles this user wears, who goes by this number in the room.
    pub(super) fn tell_worn(&self, visit: VisitId, unit: i32, user: i32, look: String) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let dresses = self.house.collectibles.dresses();
        self.ask_of_tables(
            id,
            move |store| {
                let outfit = dresses.then(|| store.outfit(user)).transpose()?.flatten();
                Ok((store.collector(user)?, outfit, look))
            },
            move |hotel, (collector, outfit, look)| {
                let outfit = outfit.as_ref().filter(|outfit| outfit.is_worn(look));
                let outfit = outfit.map(|outfit| outfit.token);
                packet::worn(unit, (look, outfit), collector, &hotel.catalogue)
            },
        );
    }

    /// Somebody passes everything they have on to somebody else.
    fn pass_collection_on(&self, id: ConnectionId, user: i32, name: &str) {
        let account = self.guest(id).map(|guest| &guest.account);
        // It is a trade like any other, and is not for whoever may not trade.
        if !account.is_some_and(|account| may_trade(account, &self.house)) {
            return self.tell(id, packet::passed_on(Passing::Failed));
        }
        let care = self.house.collectibles.clone();
        if !care.is_on {
            return;
        }
        let name = name.trim().to_owned();
        let is_locked = self.is_safety_locked(id);
        let silver = care.silver;
        let pass = move |store: &dyn Store| {
            let refused = |why| Ok(Passed::Refused(why));
            let to = if name.is_empty() {
                None
            } else {
                store.user_called(&name)?
            };
            let Some((to, _)) = to else {
                return refused(Passing::Nobody);
            };
            if to == user {
                return refused(Passing::ToThemselves);
            }
            let count = store.collector(user)?.tokens.len();
            if count == 0 {
                return refused(Passing::Nothing);
            }
            let fee = care.fee_for(count);
            let booking = price(user, silver, fee, "collectibles.transfer");
            if is_locked && booking.is_some() {
                return Ok(Passed::Locked);
            }
            let Some(handover) = store.pass_collectibles_on((user, to), booking.as_ref())? else {
                return refused(Passing::TooPoor);
            };
            let after = appraise_after(store, user).zip(appraise_after(store, to));
            let after = after.map(Box::new);
            Ok(Passed::Done {
                to,
                fee,
                handover,
                after,
            })
        };
        self.ask_then(MOVABLES, pass, move |hotel, passed, _| match passed {
            Ok(Passed::Done {
                to,
                fee,
                handover,
                after,
            }) => {
                if let Some(paid) = &handover.paid {
                    hotel.settle_for(user, silver, fee.saturating_neg(), paid);
                }
                hotel.is_passed_on(id, to, &handover.tokens, after.as_deref());
            }
            Ok(Passed::Refused(why)) => hotel.tell(id, packet::passed_on(why)),
            Ok(Passed::Locked) => {
                hotel.is_locked(id);
                hotel.tell(id, packet::passed_on(Passing::TooPoor));
            }
            Err(error) => {
                tracing::error!(user, %error, "collectibles stay with whoever had them");
                hotel.tell(id, packet::passed_on(Passing::Failed));
            }
        });
    }

    /// Everything somebody had is somebody else's from now on. Both hear of it, if they are here.
    fn is_passed_on(
        &mut self,
        id: ConnectionId,
        to: i32,
        tokens: &[Token],
        after: Option<&(Collector, Collector)>,
    ) {
        if let Some((after, _)) = after {
            self.has_changed(id, (&[], tokens), after);
        }
        self.tell_balances(id);
        self.tell(id, packet::passed_on(Passing::Done));
        let Some((after, theirs)) = after else { return };
        let has_clothing = after.has_clothing(tokens);
        if let Some(&to) = self.connections.get(&to) {
            self.has_changed(to, (tokens, &[]), theirs);
            if has_clothing {
                self.may_wear(to, theirs);
            }
        }
        if has_clothing {
            self.may_wear(id, after);
        }
    }

    /// Gives somebody a collectible, who need not be in the hotel.
    pub(super) fn give_collectible(&self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(product)) = (typed.argument(0), typed.argument(1)) else {
            return self.answer(
                by,
                "commands.error.cmd_give_collectible",
                "Usage: :givecollectible <user> <product>",
            );
        };
        if !self.house.collectibles.is_on {
            return self.answer(
                by,
                "commands.error.cmd_give_collectible.disabled",
                "Collectibles are switched off (hotel.collectibles.enabled).",
            );
        }
        let (staff, name, product) = (by.id, name.to_owned(), product.to_owned());
        let online = self.person(&name).and_then(|id| self.user_on(id));
        let (wanted, code) = (name.clone(), product.clone());
        let delivers = self.house.collectibles.delivers;
        let at = Moment::now().seconds();
        let give = move |store: &dyn Store| {
            let them = match online {
                Some(user) => Some(user),
                None => store.user_called(&wanted)?.map(|(user, _)| user),
            };
            let Some(user) = them else { return Ok(None) };
            let way = Way::Given(code);
            // Whoever is not here only has it, and not what it stands for.
            let acquired = acquire(store, user, &way, delivers && online.is_some(), at)?;
            Ok(Some((user, acquired)))
        };
        self.ask_then(MOVABLES, give, move |hotel, given, now| {
            let given = given.unwrap_or_else(|error| {
                tracing::error!(%error, "no collectible is given");
                None
            });
            hotel.is_given(staff, (&name, &product), given, now);
        });
    }

    /// Somebody has this without having asked for it, and sees it in the editor of looks as well if it is one.
    pub(super) fn has_been_given(&mut self, user: i32, acquired: Acquired, now: Moment) {
        let looks = acquired.outfits.clone();
        let tokens: Vec<i64> = acquired.gains.tokens.iter().map(|token| token.id).collect();
        self.has_acquired(user, acquired, now);
        let has_look = looks.iter().any(|look| tokens.contains(&look.token));
        let id = self.connections.get(&user).copied();
        if let Some(id) = id.filter(|_| has_look && self.house.collectibles.dresses()) {
            self.tell(id, packet::outfits(&looks));
        }
    }

    /// Somebody of the staff hears what came of it.
    fn is_given(
        &mut self,
        staff: ConnectionId,
        (name, product): (&str, &str),
        given: Option<(i32, Option<Acquired>)>,
        now: Moment,
    ) {
        let Some((user, acquired)) = given else {
            let text = self.texts.say(
                "commands.error.cmd_give_collectible.user",
                "There is no user called %user%.",
            );
            return self.notify(staff, text.replace("%user%", name));
        };
        let token = acquired
            .as_ref()
            .and_then(|acquired| acquired.gains.tokens.first().cloned());
        let (Some(acquired), Some(token)) = (acquired, token) else {
            let text = self.texts.say(
                "commands.error.cmd_give_collectible.product",
                "There is no collectible product %product%, or its mint limit is reached.",
            );
            return self.notify(staff, text.replace("%product%", product));
        };
        self.has_been_given(user, acquired, now);
        let id = self.connections.get(&user).copied();
        let called = id.and_then(|id| self.guest(id));
        let called = called.map_or(name, |guest| guest.account.name.as_str());
        let text = self.texts.say(
            "commands.succes.cmd_give_collectible",
            "%user% got collectible %product% #%serial%.",
        );
        let text = text
            .replace("%user%", called)
            .replace("%product%", product)
            .replace("%serial%", &token.serial.to_string());
        self.notify(staff, text);
    }
}
