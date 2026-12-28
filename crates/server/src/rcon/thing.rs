//! Furniture, pets and bots that a website can have the hotel give somebody, and how that is read.

use super::data::Data;
use super::gift::{Named, name};
use super::order::granted;
use super::{RconCare, Reply};
use crate::collectible::{LONGEST_CODE, is_code};
use crate::session::is_figure;
use crate::shop::Good;
use crate::soundboard::folder::{is_blank, strip};

/// The most money that is ever in one present.
const MOST_IN_A_PRESENT: i32 = 1_000_000;
/// The animals that are never given: plants that grow in place of learning, gnomes and leprechauns.
const NEVER_GIVEN: [i32; 3] = [16, 26, 27];
/// The bots that are given.
const BOTS: [&str; 3] = ["generic", "bartender", "visitor_log"];
/// How long the motto of a bot may be.
const LONGEST_MOTTO: usize = 100;

/// What is in a present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Within {
    /// A copy of a piece of furniture, by its number, which may be none.
    Piece(i32),
    /// So much of a kind of money, which is -1 for credits.
    Money {
        /// Which kind.
        currency: i32,
        /// How much.
        amount: i32,
    },
}

/// Something that somebody has in their inventory from then on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thing {
    /// Copies of a piece of furniture.
    Furniture {
        /// Which piece.
        piece: Named,
        /// How many.
        count: i32,
        /// Whether it has to be something for pets.
        is_for_pets: bool,
    },
    /// What an offer in the shop holds.
    Offer {
        /// Which offer.
        offer: i32,
        /// How many of it.
        count: i32,
    },
    /// A cabinet that shows a badge.
    Cabinet {
        /// Which piece.
        piece: Named,
        /// Which badge.
        badge: String,
    },
    /// A trophy.
    Trophy {
        /// Which piece.
        piece: Named,
        /// What is to be engraved on it.
        text: String,
    },
    /// Something in a box.
    Present {
        /// What.
        within: Within,
        /// What the card says.
        message: String,
    },
    /// A pet or a bot.
    Companion(Good),
    /// A collectible, by its code.
    Collectible(String),
}

/// How long a text is, as the emulator counts.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The text without what is empty around it, or this if there is nothing in it.
fn or_usual(text: Option<String>, usual: &str) -> String {
    let text = text.filter(|text| !is_blank(text));
    text.map_or_else(|| usual.to_owned(), |text| strip(&text).to_owned())
}

/// Which piece of furniture is meant. The fault is said once all else that is asked before it is right.
fn piece(data: &mut Data<'_>, longest: usize) -> impl FnOnce() -> Result<Named, Reply> + use<> {
    const FAULT: &str = "invalid item";
    let number = data.number("itemid", -1);
    let called = data.short("item_name", Some(""), longest, FAULT);
    let meant = if number > 0 {
        Some(Named::Number(number))
    } else {
        name(called)
    };
    move || meant.ok_or_else(|| Reply::refused(FAULT))
}

fn furniture(data: &mut Data<'_>, is_for_pets: bool, most: i32) -> Result<Thing, Reply> {
    let piece = piece(data, if is_for_pets { 128 } else { 255 });
    let count = data.number("amount", 1);
    data.verdict()?;
    let piece = piece()?;
    granted(count, 1, "amount", most)?;
    Ok(Thing::Furniture {
        piece,
        count,
        is_for_pets,
    })
}

fn offer(data: &mut Data<'_>, most: i32) -> Result<Thing, Reply> {
    let offer = data.number("catalog_item_id", -1);
    let count = data.number("amount", 1);
    data.verdict()?;
    if offer <= 0 {
        return Err(Reply::refused("invalid catalog item"));
    }
    granted(count, 1, "amount", most)?;
    Ok(Thing::Offer { offer, count })
}

fn cabinet(data: &mut Data<'_>) -> Result<Thing, Reply> {
    const FAULT: &str = "invalid badge";
    let badge = data.short("badge", None, 32, FAULT).unwrap_or_default();
    let piece = piece(data, 128);
    data.verdict()?;
    let badge = strip(&badge);
    let is_of_one = |sign: char| sign.is_ascii_alphanumeric() || sign == '_';
    if badge.is_empty() || !badge.chars().all(is_of_one) {
        return Err(Reply::refused(FAULT));
    }
    Ok(Thing::Cabinet {
        piece: piece()?,
        badge: badge.to_owned(),
    })
}

fn trophy(data: &mut Data<'_>) -> Result<Thing, Reply> {
    const FAULT: &str = "invalid text";
    let text = data.short("text", Some(""), 1000, FAULT);
    let piece = piece(data, 128);
    data.verdict()?;
    let text = text.unwrap_or_default();
    if text.contains(|sign: char| sign.is_control() && sign != '\n') {
        return Err(Reply::refused(FAULT));
    }
    Ok(Thing::Trophy {
        piece: piece()?,
        text: strip(&text).to_owned(),
    })
}

/// The money that is meant by a word for its kind.
fn money(word: &str, amount: i32) -> Option<Within> {
    let word = word.to_lowercase();
    let currency = match word.split(':').collect::<Vec<_>>()[..] {
        ["credits"] => -1,
        ["duckets"] => 0,
        ["points", kind] => kind.parse().ok().filter(|&kind: &i32| kind >= -1)?,
        _ => return None,
    };
    let is_sound = (1..=MOST_IN_A_PRESENT).contains(&amount);
    is_sound.then_some(Within::Money { currency, amount })
}

fn present(data: &mut Data<'_>) -> Result<Thing, Reply> {
    let item = data.number("itemid", -1);
    let currency = data.text("currency", Some("")).unwrap_or_default();
    let amount = data.number("amount", 0);
    let message = data.text("message", Some("")).unwrap_or_default();
    data.verdict()?;
    let within = if is_blank(&currency) {
        Within::Piece(item)
    } else {
        let money = money(strip(&currency), amount);
        money.ok_or_else(|| Reply::refused("invalid currency"))?
    };
    Ok(Thing::Present { within, message })
}

fn pet(data: &mut Data<'_>, care: &RconCare) -> Result<Thing, Reply> {
    let species = data.number("type", -1);
    let breed = data.number("race", 0);
    let colour = data.short("color", None, 6, "invalid color");
    let called = data.short("name", None, 32, "invalid name");
    data.verdict()?;
    if species < 0 || NEVER_GIVEN.contains(&species) {
        return Err(Reply::refused("invalid type"));
    }
    if breed < 0 {
        return Err(Reply::refused("invalid race"));
    }
    let colour = or_usual(colour, "FFFFFF");
    if colour.len() != 6 || !colour.bytes().all(|sign| sign.is_ascii_hexdigit()) {
        return Err(Reply::refused("invalid color"));
    }
    let name = or_usual(called, "Pet");
    let is_name = name.chars().all(char::is_alphanumeric);
    if !is_name || !care.pet_name.contains(&length(&name)) {
        return Err(Reply::refused("invalid name"));
    }
    Ok(Thing::Companion(Good::Pet {
        name,
        species,
        breed,
        colour,
    }))
}

fn bot(data: &mut Data<'_>, care: &RconCare) -> Result<Thing, Reply> {
    let kind = data.short("type", None, 32, "invalid type");
    let figure = data.short("figure", None, 512, "invalid figure");
    let called = data.short("name", None, 64, "invalid name");
    let motto = data.short("motto", None, 256, "invalid motto");
    let gender = data.short("gender", None, 1, "invalid gender");
    data.verdict()?;
    let kind = or_usual(kind, "generic").to_lowercase();
    if !BOTS.contains(&kind.as_str()) {
        return Err(Reply::refused("invalid type"));
    }
    let figure = strip(&figure.unwrap_or_default()).to_owned();
    if !is_figure(&figure) {
        return Err(Reply::refused("invalid figure"));
    }
    let name = or_usual(called, "Bot");
    if length(&name) > care.bot_name || name.contains(char::is_control) {
        return Err(Reply::refused("invalid name"));
    }
    let written = motto.unwrap_or_default();
    let motto = strip(&written).to_owned();
    if length(&motto) > LONGEST_MOTTO || written.contains(char::is_control) {
        return Err(Reply::refused("invalid motto"));
    }
    let gender = or_usual(gender, "M").to_uppercase();
    if !matches!(gender.as_str(), "M" | "F") {
        return Err(Reply::refused("invalid gender"));
    }
    Ok(Thing::Companion(Good::Bot {
        name,
        motto,
        figure,
        gender,
        kind,
    }))
}

fn collectible(data: &mut Data<'_>) -> Result<Thing, Reply> {
    const FAULT: &str = "invalid product";
    let longest = LONGEST_CODE.saturating_add(16);
    let code = data.short("product_code", Some(""), longest, FAULT);
    data.verdict()?;
    let code = strip(&code.unwrap_or_default()).to_owned();
    if is_code(&code) {
        Ok(Thing::Collectible(code))
    } else {
        Err(Reply::refused(FAULT))
    }
}

/// Something for somebody's inventory, if this is a name of that.
pub(super) fn read(
    key: &str,
    data: &mut Data<'_>,
    care: &RconCare,
) -> Option<Result<Thing, Reply>> {
    let most = care.most.furniture;
    Some(match key {
        "givebadgedisplay" => cabinet(data),
        "givebot" => bot(data, care),
        "givecatalogitem" => offer(data, most),
        "givecollectible" => collectible(data),
        "givefurni" => furniture(data, false, most),
        "givepet" => pet(data, care),
        "givepetitem" => furniture(data, true, most),
        "givetrophy" => trophy(data),
        "sendgift" => present(data),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Thing, Within};
    use crate::rcon::gift::{Gift, Named};
    use crate::rcon::order::Order;
    use crate::rcon::{RconCare, Reply};
    use crate::shop::Good;

    fn read(key: &str, mut data: Value) -> Result<Thing, Reply> {
        if let Some(fields) = data.as_object_mut() {
            fields.insert("user_id".to_owned(), json!(1));
        }
        match Order::read(key, &data, &RconCare::default())? {
            Order::Give {
                gift: Gift::Thing(thing),
                ..
            } => Ok(thing),
            other => Err(Reply::refused(format!("{other:?}"))),
        }
    }

    #[test]
    fn money_goes_by_a_word_for_its_kind() {
        let of = |currency: &str, amount: i32| {
            read("sendgift", json!({"currency": currency, "amount": amount}))
        };
        let money = |currency, amount| {
            Ok(Thing::Present {
                within: Within::Money { currency, amount },
                message: String::new(),
            })
        };
        assert_eq!(of(" Credits ", 5), money(-1, 5));
        assert_eq!(of("duckets", 1_000_000), money(0, 1_000_000));
        assert_eq!(of("points:5", 1), money(5, 1));
        for (odd, amount) in [
            ("credits", 0),
            ("credits", 1_000_001),
            ("points", 1),
            ("points:-2", 1),
            ("points:5:6", 1),
            ("gold", 1),
        ] {
            assert_eq!(of(odd, amount), Err(Reply::refused("invalid currency")));
        }
    }

    #[test]
    fn what_is_not_said_of_a_pet_or_a_bot_is_as_usual() {
        let pet = Good::Pet {
            name: "Pet".to_owned(),
            species: 0,
            breed: 0,
            colour: "FFFFFF".to_owned(),
        };
        let asked = json!({"type": 0, "name": " ", "color": null});
        assert_eq!(read("givepet", asked), Ok(Thing::Companion(pet)));
        let bot = Good::Bot {
            name: "Bot".to_owned(),
            motto: String::new(),
            figure: "hd-180-1".to_owned(),
            gender: "F".to_owned(),
            kind: "visitor_log".to_owned(),
        };
        let asked = json!({"figure": " hd-180-1 ", "gender": "f", "type": "VISITOR_LOG"});
        assert_eq!(read("givebot", asked), Ok(Thing::Companion(bot)));
        assert_eq!(
            read("givebot", json!({})),
            Err(Reply::refused("invalid figure"))
        );
    }

    #[test]
    fn a_piece_goes_by_its_number_or_its_name() {
        let of = |data| read("givefurni", data);
        let furniture = |piece, count| {
            Ok(Thing::Furniture {
                piece,
                count,
                is_for_pets: false,
            })
        };
        let named = Named::Name("chair".to_owned());
        assert_eq!(of(json!({"item_name": " chair "})), furniture(named, 1));
        let both = json!({"itemid": 3, "item_name": "chair", "amount": 100});
        assert_eq!(of(both), furniture(Named::Number(3), 100));
        assert_eq!(of(json!({})), Err(Reply::refused("invalid item")));
        let many = Reply::refused("amount exceeds rcon grant ceiling");
        assert_eq!(of(json!({"itemid": 3, "amount": 101})), Err(many));
    }
}
