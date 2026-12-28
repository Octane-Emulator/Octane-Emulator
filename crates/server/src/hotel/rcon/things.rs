//! Furniture, pets and bots that people are given because a website asks for it.

use std::hash::{BuildHasher as _, RandomState};

use polaris_game::furniture::Gift as Card;

use super::super::collectibles::acquire;
use super::super::ledger::MOVABLES;
use super::super::{Hotel, Moment};
use super::is_somebody;
use crate::chat::shorten;
use crate::collectible::Way;
use crate::furniture::{Article, Make, Sort};
use crate::rcon::gift::Named;
use crate::rcon::thing::{Thing, Within};
use crate::rcon::{Outcome, Reply, Waiting};
use crate::shop::{Good, Parcel, Wing};
use crate::store::{Store, StoreError};

/// What is about to be made for somebody.
struct Making {
    goods: Vec<Good>,
    /// The number of a piece that has their name on it, and what is written behind that.
    engraved: Option<(i32, String)>,
    /// What the website hears if the database fails.
    failure: &'static str,
}

impl Making {
    /// So many copies of this.
    fn copies(article: i32, count: i32, failure: &'static str) -> Self {
        let count = usize::try_from(count).unwrap_or_default();
        Self {
            goods: vec![Good::piece(article, String::new()); count],
            engraved: None,
            failure,
        }
    }

    fn engraved(article: i32, text: String, failure: &'static str) -> Self {
        Self {
            goods: Vec::new(),
            engraved: Some((article, text)),
            failure,
        }
    }
}

/// Why this is no furniture anybody can put down, if it is none.
fn fault_of(article: &Article) -> Option<&'static str> {
    let is_furniture = matches!(article.sort, Sort::Floor | Sort::Wall);
    // The shop makes an animal or a bot of those, and nobody can do anything with them as they are.
    (!is_furniture || article.is_pet() || article.is_bot()).then_some("item is not furni")
}

/// How a kind of money is called in what a website is told.
fn called(currency: i32, amount: i32) -> String {
    match currency {
        -1 => format!("{amount} Credits"),
        0 => format!("{amount} Duckets"),
        kind => format!("{amount} ActivityPoints_{kind}"),
    }
}

/// Why there is no more room for a companion with somebody who is not here, if there is none.
fn is_crowded(
    store: &dyn Store,
    user: i32,
    good: &Good,
    most: (usize, usize),
) -> Result<Option<&'static str>, StoreError> {
    let (pets, bots) = most;
    Ok(match good {
        Good::Pet { .. } if store.kept(user)?.0 >= pets => Some("pet inventory full"),
        Good::Bot { .. } if store.kept(user)?.1 >= bots => Some("bot inventory full"),
        _ => None,
    })
}

impl Hotel {
    pub(super) fn give_thing(&mut self, by: Waiting, user: i32, thing: Thing, now: Moment) {
        let making = match thing {
            Thing::Present { within, message } => {
                return self.send_present_for(by, user, within, &message);
            }
            Thing::Collectible(code) => return self.mint_for(by, user, code, now),
            Thing::Furniture {
                piece,
                count,
                is_for_pets,
            } => self.meant(&piece).and_then(|article| {
                let (fault, failure) = if is_for_pets {
                    let fault = (!article.is_for_pets).then_some("item is not a pet item");
                    (fault, "failed to give pet item")
                } else {
                    (fault_of(article), "failed to give furni")
                };
                match fault {
                    Some(fault) => Err(Reply::refused(fault)),
                    None => Ok(Making::copies(article.definition.id, count, failure)),
                }
            }),
            Thing::Offer { offer, count } => self.contents_of(offer, count),
            Thing::Cabinet { piece, badge } => {
                let made = self.made_as(&piece, Make::BadgeDisplay, "item is not a badge display");
                let text = self.engraving("", &badge, now);
                made.map(|piece| Making::engraved(piece, text, "failed to give badge display"))
            }
            Thing::Trophy { piece, text } => {
                let made = self.made_as(&piece, Make::Engraved, "item is not a trophy");
                let text = self.engraving("", &self.sound_text(user, &text), now);
                made.map(|piece| Making::engraved(piece, text, "failed to give trophy"))
            }
            Thing::Companion(good) => self.companion(good),
        };
        match making {
            Ok(making) => self.make_for(by, user, making, now),
            Err(reply) => by.tell(reply),
        }
    }

    /// The piece a website means.
    fn meant(&self, piece: &Named) -> Result<&Article, Reply> {
        let found = match piece {
            Named::Number(number) => self.catalogue.article(*number),
            Named::Name(name) => self.catalogue.called(name),
        };
        found.ok_or_else(|| Reply::refused("item not found"))
    }

    /// The number of the piece that is meant, if it is made like this.
    fn made_as(&self, piece: &Named, make: Make, fault: &str) -> Result<i32, Reply> {
        let article = self.meant(piece)?;
        if article.make == make {
            Ok(article.definition.id)
        } else {
            Err(Reply::refused(fault))
        }
    }

    /// What is to be engraved for somebody, without what the hotel does not want to read.
    fn sound_text(&self, user: i32, text: &str) -> String {
        let text = shorten(text, self.house.shop.longest_engraving);
        let here = self.here(user).and_then(|id| self.guest(id));
        here.map_or_else(
            || self.editor.censor(text),
            |guest| self.editor.censor_for(text, &guest.account),
        )
    }

    fn contents_of(&self, offer: i32, count: i32) -> Result<Making, Reply> {
        let offer = self.shop.offer(Wing::Normal, offer);
        let offer = offer.ok_or_else(|| Reply::refused("catalog item not found"))?;
        if offer.is_limited() {
            return Err(Reply::refused("limited catalog items cannot be given"));
        }
        let mut making = Making::copies(0, 0, "failed to give catalog item");
        let most = self.house.rcon.most.furniture;
        let mut in_all: i32 = 0;
        for article in self.articles_of(offer) {
            if !matches!(article.sort, Sort::Floor | Sort::Wall) {
                return Err(Reply::refused("catalog item holds more than furni"));
            }
            if article.make == Make::Guild {
                return Err(Reply::refused("group furni cannot be given"));
            }
            let id = article.definition.id;
            let count = offer.amount_of(id).saturating_mul(count).max(0);
            in_all = in_all.saturating_add(count);
            if in_all <= most {
                let copies = Making::copies(id, count, making.failure);
                making.goods.extend(copies.goods);
            }
        }
        match in_all {
            0 => Err(Reply::refused("catalog item holds no furni")),
            all if all > most => Err(Reply::refused("amount exceeds rcon grant ceiling")),
            _ => Ok(making),
        }
    }

    fn companion(&self, good: Good) -> Result<Making, Reply> {
        let failure = match &good {
            Good::Pet { species, .. } if !self.fauna.knows(*species) => {
                return Err(Reply::refused("pet type not found"));
            }
            Good::Pet { .. } => "failed to give pet",
            _ => "failed to give bot",
        };
        Ok(Making {
            goods: vec![good],
            engraved: None,
            failure,
        })
    }

    /// Has the database make all of this for somebody, and puts it with what they have if they are here.
    fn make_for(&self, by: Waiting, user: i32, making: Making, now: Moment) {
        let Making {
            mut goods,
            engraved,
            failure,
        } = making;
        let most = (self.house.pets.per_person, self.house.bots.per_person);
        let here = self.here(user).and_then(|id| self.guest(id));
        let is_here = here.is_some();
        let crowd = here.and_then(|guest| match goods.first()? {
            Good::Pet { .. } if guest.pets.len() >= most.0 => Some("pet inventory full"),
            Good::Bot { .. } if guest.bots.len() >= most.1 => Some("bot inventory full"),
            _ => None,
        });
        if let Some(why) = crowd {
            return by.tell(Reply::refused(why));
        }
        let (fauna, at) = (self.fauna.clone(), now.seconds());
        self.hand_from_site(
            super::gifts::Parcel::of_things(by, user, failure),
            move |store| {
                if let Some((article, text)) = engraved {
                    let Some(whom) = store.subject(user)? else {
                        return Ok(Err(Reply::nobody()));
                    };
                    goods.push(Good::piece(article, whom.name + &text));
                }
                let first = goods.first().filter(|_| !is_here);
                let crowd = first.map(|good| is_crowded(store, user, good, most));
                if let Some(why) = crowd.transpose()?.flatten() {
                    return Ok(Err(Reply::refused(why)));
                }
                let made = store.hand_goods(user, &goods, &fauna, at)?;
                Ok(made.ok_or_else(|| Reply::new(Outcome::Failed, failure)))
            },
            move |hotel, receipt, now| {
                let Some(id) = hotel.here(user) else { return };
                if receipt.furniture.is_empty() {
                    hotel.hand_present(id, receipt, now);
                } else {
                    hotel.pocket(id, receipt.furniture, now);
                }
            },
        );
    }

    /// Any of the boxes that gifts come in, if the hotel has it.
    fn any_box(&self) -> Option<i32> {
        let boxes = &self.shop.wrapping().boxes;
        let any = RandomState::new().hash_one(());
        let any = any.checked_rem(u64::try_from(boxes.len()).ok()?)?;
        let &(_, any) = boxes.get(usize::try_from(any).ok()?)?;
        self.catalogue.article(any).map(|_| any)
    }

    /// Sends somebody a present from the hotel.
    fn send_present_for(&self, by: Waiting, user: i32, within: Within, message: &str) {
        let say = |name: &str| {
            let name = format!("commands.error.cmd_gift.{name}");
            self.texts.say(&name, "")
        };
        let (article, what, money) = match within {
            Within::Money { currency, amount } => {
                (None, called(currency, amount), Some((currency, amount)))
            }
            Within::Piece(item) if item <= 0 => {
                return by.tell(Reply::refused(say("not_a_number")));
            }
            Within::Piece(item) => {
                let article = self.catalogue.article(item);
                let Some(article) = article.filter(|article| article.is_giftable) else {
                    let text = say("not_found").replace("%itemid%", &item.to_string());
                    return by.tell(Reply::refused(text));
                };
                (Some(item), article.definition.name.clone(), None)
            }
        };
        let nobody = say("user_not_found").replace("%username%", &user.to_string());
        let given = self.texts.say("commands.succes.cmd_gift", "");
        let message = message.replace(['\t', '\r', '\n'], " ");
        let card = Card {
            message: shorten(&message, self.house.shop.longest_card).to_owned(),
            sender: ("0".to_owned(), "0".to_owned()),
            is_trusted: true,
            money,
            ..Card::default()
        };
        let wrapping = self.any_box();
        let is_here = self.here(user).is_some();
        self.ask_for_site(
            by,
            (
                MOVABLES,
                Reply::new(Outcome::Failed, "failed to create gift"),
            ),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::new(Outcome::NoUser, nobody)));
                }
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::new(Outcome::NoUser, nobody)));
                };
                let Some(wrapping) = wrapping else {
                    let why = "gift configuration unavailable";
                    return Ok(Err(Reply::new(Outcome::Failed, why)));
                };
                let parcel = Parcel {
                    to: user,
                    wrapping,
                    costs: 0,
                    card,
                };
                let text = given
                    .replace("%username%", &whom.name)
                    .replace("%itemname%", &what);
                Ok(Ok((store.send_present(article, &parcel)?, text)))
            },
            move |hotel, (gift, text), now| {
                if let Some(id) = hotel.here(user) {
                    hotel.pocket(id, gift, now);
                }
                Reply::new(Outcome::Done, text)
            },
        );
    }

    /// Makes a collectible for somebody, who gets what it stands for as well.
    fn mint_for(&self, by: Waiting, user: i32, code: String, now: Moment) {
        let care = &self.house.collectibles;
        if !care.is_on {
            return by.tell(Reply::refused("collectibles are disabled"));
        }
        let (delivers, at) = (care.delivers, now.seconds());
        self.hand_from_site(
            super::gifts::Parcel::of_things(by, user, "failed to give collectible"),
            move |store| {
                let products = store.collectible_products()?;
                let mut products = products.iter();
                let product = products.find(|product| product.code.eq_ignore_ascii_case(&code));
                let Some(product) = product else {
                    return Ok(Err(Reply::refused("unknown collectible")));
                };
                let sold_out = || Reply::refused("collectible sold out");
                if !product.has_more() {
                    return Ok(Err(sold_out()));
                }
                let acquired = acquire(store, user, &Way::Sent(code), delivers, at)?;
                Ok(acquired.ok_or_else(sold_out))
            },
            move |hotel, acquired, now| hotel.has_been_given(user, acquired, now),
        );
    }
}
