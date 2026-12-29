//! What people get for the tasks of the day and on the tracks: money, a badge, furniture, a bot or a pet.
//!
//! The emulator's database says it in words, which staff type into a form. What cannot be read there is a prize nobody can
//! be given.

pub mod owed;
pub(crate) mod table;

use std::hash::{BuildHasher, RandomState};

use polaris_game::furniture::Parcel;

use crate::chat::shorten;
use crate::furniture::{Catalogue, Sort};
use crate::pet::Fauna;
use crate::purse::{Booking, Currency, Name};
use crate::shop::Good;
use owed::Owed;

/// How many copies of a piece of furniture somebody gets at most.
const MOST_COPIES: i32 = 10;

/// How long a bot or a pet may be called.
const LONGEST_NAME: usize = 25;

/// Numbers nobody can tell before, each below what is asked.
pub(crate) fn luck() -> impl FnMut(i32) -> i32 {
    let luck = RandomState::new();
    let mut drawn = 0_i32;
    move |limit| {
        drawn = drawn.saturating_add(1);
        let any = luck.hash_one(drawn);
        let any = any.checked_rem(u64::try_from(limit).unwrap_or(0));
        any.and_then(|any| i32::try_from(any).ok()).unwrap_or(0)
    }
}

/// What a prize is written down as.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reward {
    /// What sort of thing it is.
    pub kind: String,
    /// Which one.
    pub extra: String,
    /// How much of it.
    pub amount: i32,
}

/// What that means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prize {
    /// Money.
    Money(Currency),
    /// A badge.
    Badge(String),
    /// Furniture of this name.
    Furniture(String),
    /// A picture to write with.
    Habbicon(i32),
    /// A bot.
    Bot(Robot),
    /// A pet.
    Pet(Animal),
    /// Something of this sort that does not say which.
    Unreadable,
    /// Nothing anybody knows.
    Unknown,
}

/// A bot somebody can get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Robot {
    /// What it does.
    pub kind: String,
    /// What it is called.
    pub name: String,
    /// Its motto.
    pub motto: String,
    /// What it looks like.
    pub figure: String,
    /// How it is drawn.
    pub gender: &'static str,
}

/// A pet somebody can get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Animal {
    /// What kind of animal it is.
    pub species: i32,
    /// Its breed.
    pub breed: i32,
    /// Its colour: six figures.
    pub colour: String,
    /// What it is called, if that is not up to who gets it.
    pub name: Option<String>,
}

impl Robot {
    /// Reads it: what it does, and `figure:` and the like with what belongs behind it, with semicolons between them. It has
    /// to look like something.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let mut bot = Self {
            kind: "generic".to_owned(),
            name: String::new(),
            motto: String::new(),
            figure: String::new(),
            gender: "M",
        };
        for part in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let Some((what, value)) = part.split_once(':') else {
                bot.kind = part.to_lowercase();
                continue;
            };
            let value = value.trim();
            match what.trim().to_lowercase().as_str() {
                "name" => value.clone_into(&mut bot.name),
                "motto" => value.clone_into(&mut bot.motto),
                "figure" => value.clone_into(&mut bot.figure),
                "gender" => {
                    bot.gender = if value.eq_ignore_ascii_case("f") {
                        "F"
                    } else {
                        "M"
                    }
                }
                _ => {}
            }
        }
        if bot.name.is_empty() {
            "Bot".clone_into(&mut bot.name);
        }
        let name = shorten(&bot.name, LONGEST_NAME).to_owned();
        bot.name = name;
        (!bot.figure.is_empty()).then_some(bot)
    }
}

impl Animal {
    /// Reads it: the kind of animal, its breed, its colour and what it is called, with spaces between them. All but the first
    /// may be left out.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let mut rest = text.trim();
        let mut word = || {
            let (word, behind) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            rest = behind.trim_start();
            Some(word).filter(|word| !word.is_empty())
        };
        let species = word()?.parse().ok()?;
        let breed = word().map_or(Ok(0), str::parse).ok()?;
        let colour = word().unwrap_or("FFFFFF").to_uppercase();
        let is_colour = colour.len() == 6 && colour.bytes().all(|b| b.is_ascii_hexdigit());
        let name = (!rest.is_empty()).then(|| shorten(rest, LONGEST_NAME).to_owned());
        (species >= 0 && breed >= 0 && is_colour).then_some(Self {
            species,
            breed,
            colour,
            name,
        })
    }

    /// What clients draw it by.
    #[must_use]
    pub fn figure(&self) -> String {
        format!("{} {} {}", self.species, self.breed, self.colour)
    }

    /// How somebody gets it. One without a name comes in a box, where whoever opens that gives it one, if there is a box for
    /// its kind.
    fn goods(&self, catalogue: &Catalogue, fauna: &Fauna) -> Option<Good> {
        let parcel = Parcel::for_gift_of(self.species).filter(|_| self.name.is_none());
        if let Some(parcel) = parcel.and_then(|parcel| catalogue.called(parcel)) {
            return Some(plain(parcel.definition.id, self.figure()));
        }
        fauna.knows(self.species).then(|| Good::Pet {
            name: self.name.clone().unwrap_or_else(|| "Pet".to_owned()),
            species: self.species,
            breed: self.breed,
            colour: self.colour.clone(),
        })
    }
}

const fn plain(article: i32, state: String) -> Good {
    Good::Furniture {
        article,
        state,
        badge: None,
        is_pair: false,
        is_hopper: false,
        guild: None,
    }
}

/// How a reward of a task of the day is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// What sort of thing clients draw.
    pub product: i16,
    /// Which one.
    pub which: String,
    /// What else there is to know to draw it.
    pub extra: String,
}

impl Reward {
    /// What it means.
    #[must_use]
    pub fn prize(&self) -> Prize {
        let extra = self.extra.trim();
        match self.kind.trim().to_lowercase().as_str() {
            "credits" => Prize::Money(Currency::CREDITS),
            "duckets" => Prize::Money(Currency::DUCKETS),
            "diamonds" => Prize::Money(Currency::DIAMONDS),
            "badge" => Prize::Badge(self.extra.clone()),
            "furni" => Prize::Furniture(extra.to_owned()),
            "habbicon" => {
                let number = extra.parse().ok().filter(|number| *number > 0);
                number.map_or(Prize::Unreadable, Prize::Habbicon)
            }
            "bot" => Robot::read(extra).map_or(Prize::Unreadable, Prize::Bot),
            "pet" => Animal::read(extra).map_or(Prize::Unreadable, Prize::Pet),
            _ => Prize::Unknown,
        }
    }

    /// How it is drawn among the tasks of the day.
    #[must_use]
    pub fn drawn(&self, catalogue: &Catalogue) -> Drawn {
        let drawn = |product, which: String, extra: String| Drawn {
            product,
            which,
            extra,
        };
        match self.prize() {
            Prize::Money(currency) => drawn(8, currency.get().to_string(), String::new()),
            Prize::Badge(code) => drawn(4, code.clone(), code),
            Prize::Habbicon(number) => drawn(12, number.to_string(), self.extra.trim().to_owned()),
            Prize::Bot(bot) => drawn(6, String::new(), bot.figure),
            Prize::Pet(pet) => drawn(10, pet.species.to_string(), pet.figure()),
            // Its name counts as it is written here, with any space around it.
            Prize::Furniture(_) => catalogue.called(&self.extra).map_or_else(
                || drawn(-1, self.kind.clone(), String::new()),
                |piece| {
                    let product = i16::from(piece.sort != Sort::Wall);
                    let sprite = piece.definition.sprite.to_string();
                    drawn(product, sprite, self.extra.clone())
                },
            ),
            Prize::Unreadable | Prize::Unknown => drawn(-1, self.kind.clone(), String::new()),
        }
    }

    /// What somebody gets who is given this. Money they get only once by this name. `None` when it says of what sort it is and
    /// there is no such thing, or none that the hotel can give. Of a sort nobody knows it is nothing.
    #[must_use]
    pub fn present(
        &self,
        user: i32,
        name: String,
        (catalogue, fauna): (&Catalogue, &Fauna),
    ) -> Option<Present> {
        let mut present = Present::nothing(user);
        match self.prize() {
            Prize::Money(currency) => {
                present.pay = (self.amount > 0).then(|| Booking {
                    name: Name::Only(name),
                    ..Booking::grant(user, currency, self.amount, "quests.reward")
                });
            }
            Prize::Badge(code) => {
                if !code.trim().is_empty() {
                    present.goods.push(Good::Badge(code));
                }
            }
            Prize::Furniture(called) => {
                let piece = catalogue.called(&called)?.definition.id;
                let copies = self.amount.clamp(1, MOST_COPIES);
                present
                    .goods
                    .extend((0..copies).map(|_| plain(piece, String::new())));
            }
            Prize::Bot(bot) => present.goods.push(Good::Bot {
                name: bot.name,
                motto: bot.motto,
                figure: bot.figure,
                gender: bot.gender.to_owned(),
                kind: bot.kind,
            }),
            Prize::Pet(pet) => present.goods.extend(pet.goods(catalogue, fauna)),
            Prize::Unknown => {}
            Prize::Habbicon(id) => present.goods.push(Good::Habbicon { id, is_sold: false }),
            Prize::Unreadable => return None,
        }
        Some(present)
    }
}

impl Reward {
    /// The same for something that waits for them when they cannot have it now, whatever the reason.
    #[must_use]
    pub fn promise(&self, user: i32, name: String, known: (&Catalogue, &Fauna)) -> Present {
        let owed = Owed::new(name.clone(), self);
        Present {
            owed,
            ..self
                .present(user, name, known)
                .unwrap_or_else(|| Present::nothing(user))
        }
    }
}

/// What somebody is about to be given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Present {
    /// Who.
    pub user: i32,
    /// What they are paid, if anything.
    pub pay: Option<Booking>,
    /// What else they get.
    pub goods: Vec<Good>,
    /// What waits for them when they cannot be given it, if anything does.
    pub owed: Option<Owed>,
}

impl Present {
    /// Nothing, for somebody.
    #[must_use]
    pub const fn nothing(user: i32) -> Self {
        Self {
            user,
            pay: None,
            goods: Vec::new(),
            owed: None,
        }
    }

    /// Whether there was to be something in it that the hotel does not have.
    #[must_use]
    pub fn is_missing(&self) -> bool {
        self.owed.is_some() && self.pay.is_none() && self.goods.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{Animal, Prize, Reward, Robot};

    #[test]
    fn a_bot_only_has_to_look_like_something() {
        let bot = Robot::read("figure:hd-180-1").unwrap_or_else(|| unreachable!());
        assert_eq!(
            (&*bot.kind, &*bot.name, bot.gender),
            ("generic", "Bot", "M")
        );
        let text = " Bartender ; NAME: somebody whose name is too long ;gender:f;figure:a:b;hat:x";
        let bot = Robot::read(text).unwrap_or_else(|| unreachable!());
        assert_eq!((&*bot.kind, bot.gender), ("bartender", "F"));
        assert_eq!((&*bot.figure, bot.name.len()), ("a:b", 25));
        assert_eq!(Robot::read("generic;name:Ada"), None);
    }

    #[test]
    fn a_pet_is_a_kind_a_breed_a_colour_and_a_name() {
        let read = |text| Animal::read(text).map(|pet| (pet.figure(), pet.name));
        let pet = |figure: &str, name: Option<&str>| {
            Some((figure.to_owned(), name.map(ToOwned::to_owned)))
        };
        assert_eq!(read(" 15 "), pet("15 0 FFFFFF", None));
        assert_eq!(read("15  2 a1b2c3"), pet("15 2 A1B2C3", None));
        assert_eq!(
            read("15 2 FFFFFF  Old  Joe "),
            pet("15 2 FFFFFF", Some("Old  Joe"))
        );
        for wrong in ["", "horse", "-1", "15 x", "15 2 white", "15 2 FFFFF"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_cannot_be_read_is_nothing() {
        let prize = |kind: &str, extra: &str| {
            let (kind, extra) = (kind.to_owned(), extra.to_owned());
            let amount = 1;
            Reward {
                kind,
                extra,
                amount,
            }
            .prize()
        };
        assert_eq!(prize(" Habbicon", " 7 "), Prize::Habbicon(7));
        assert_eq!(prize("habbicon", "0"), Prize::Unreadable);
        assert_eq!(prize("gold", ""), Prize::Unknown);
    }
}
