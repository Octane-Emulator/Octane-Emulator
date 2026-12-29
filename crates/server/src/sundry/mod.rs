//! Small things that have little to do with each other: looks to begin with, what rarities are worth, two quizzes, what
//! Discord may be told, things that are had for nothing, and in which rooms somebody's furniture stands.

pub mod packet;
pub mod quiz;
pub mod records;
mod table;

use crate::furniture::{Catalogue, Sort};
use crate::house::Settings;
use crate::shop::{Shop, in_open_map_order};

/// The most looks there are for either sex.
const MOST_LOOKS: usize = 20;
/// What a pet is called that nobody has named.
const PET: &str = "Pet";
/// How long the name can be of what is had for nothing.
const LONGEST_CLAIM: usize = 64;
/// How long the name of a poster can be.
const LONGEST_POSTER: usize = 20;

/// What is settled about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SundryCare {
    /// For how many seconds the hotel goes by the looks it has read.
    pub looks_last: i64,
    /// The currency rarities are paid in.
    pub rare_currency: i32,
    /// Whether people can see in which rooms their furniture is, and take it back.
    pub shows_rooms: bool,
    /// How much of something whoever tries the hotel out may give themselves at once, if they may.
    pub donates: Option<i32>,
}

impl SundryCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let most = settings.number("hotel.selfdonation.max.amount", 500);
        let donates = settings.flag("hotel.selfdonation.enabled", false);
        Self {
            looks_last: settings.number("hotlooks.cache.seconds", 300),
            rare_currency: settings.number("seasonal.currency.diamond", 5),
            shows_rooms: settings.flag("inventory.furni_by_room.enabled", false),
            donates: donates.then_some(most.max(1)),
        }
    }
}

/// A look somebody can begin with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// Whether it is for women.
    pub is_female: bool,
    /// What it is.
    pub figure: String,
}

impl Look {
    /// One as the database has it, or `None` when there is nothing to it. Whatever does not begin with an F is for men.
    #[must_use]
    pub fn new(gender: &str, figure: &str) -> Option<Self> {
        let first = gender.trim().chars().next();
        (!figure.trim().is_empty()).then(|| Self {
            is_female: first.is_some_and(|first| first.eq_ignore_ascii_case(&'f')),
            figure: figure.to_owned(),
        })
    }
}

/// So many of the looks for men, and as many of those for women. Less than one is as many as there can be.
#[must_use]
pub fn choose(looks: &[Look], count: i32) -> Vec<&Look> {
    let most = usize::try_from(count).ok().filter(|&count| count > 0);
    let most = most.unwrap_or(MOST_LOOKS).min(MOST_LOOKS);
    let of = |is_female| {
        let looks = looks.iter().filter(move |look| look.is_female == is_female);
        looks.take(most)
    };
    of(false).chain(of(true)).collect()
}

/// What a piece of furniture is worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Value {
    /// How it is drawn, by which a client knows it.
    pub sprite: i32,
    /// How many credits.
    pub credits: i32,
    /// How much of the currency of rarities.
    pub points: i32,
}

/// What everything is worth that is sold by itself in this currency, in the order the emulator lists it.
#[must_use]
pub fn values(shop: &Shop, catalogue: &Catalogue, currency: i32) -> Vec<Value> {
    let mut values: Vec<Value> = Vec::new();
    let mut known = std::collections::HashMap::new();
    for offer in shop.on_pages() {
        let record = &offer.record;
        let &[article] = offer.articles.as_slice() else {
            continue;
        };
        if record.amount != 1 || record.points <= 0 || record.currency != currency {
            continue;
        }
        let Some(article) = catalogue.article(article) else {
            continue;
        };
        let sprite = article.definition.sprite;
        if sprite > 0 && matches!(article.sort, Sort::Floor | Sort::Wall) {
            known.entry(sprite).or_insert_with(|| {
                values.push(Value {
                    sprite,
                    credits: record.credits,
                    points: record.points,
                });
                values.len().saturating_sub(1)
            });
        }
    }
    let order = in_open_map_order(values.iter().map(|value| value.sprite));
    let of = |sprite| known.get(&sprite).and_then(|&at| values.get(at)).copied();
    order.into_iter().filter_map(of).collect()
}

/// What somebody lets Discord know of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four switches of a window, and no two of them go together"
)]
pub struct Discord {
    /// Which version of the choices they have made, or 0 when they have made none.
    pub version: i32,
    /// Who they are.
    pub shows_user: bool,
    /// What they do.
    pub shares_activity: bool,
    /// But not in rooms that are hidden.
    pub hides_in_hidden_rooms: bool,
    /// Whether others may join them.
    pub lets_join: bool,
}

/// A room with furniture of somebody's in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomWith {
    /// Which.
    pub room: i32,
    /// What it is called.
    pub name: String,
    /// Whose it is.
    pub owner: String,
    /// How much of theirs is in it.
    pub count: i32,
}

/// What comes of taking everything back from a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakenBack {
    /// It is theirs again, and how much it was.
    Done(i32),
    /// The hotel does not do that.
    Off,
    /// There is nothing of theirs in it.
    Nothing,
}

/// Whether something that is had for nothing can be called this.
#[must_use]
pub fn is_claim(name: &str) -> bool {
    let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || b"_.-".contains(&letter);
    (1..=LONGEST_CLAIM).contains(&name.len()) && name.bytes().all(is_plain)
}

/// What comes of asking for something that is had for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// They have it.
    Claimed,
    /// They have had it.
    Had,
    /// There is no such thing.
    Unavailable,
    /// It is not to be chosen like that.
    NoChoice,
    /// It is not its time yet, or no longer.
    NotNow,
    /// Something went wrong.
    Failed,
}

impl Outcome {
    /// Whether a client is told that they have it, so that it does not ask again.
    #[must_use]
    pub const fn is_over(self) -> bool {
        !matches!(self, Self::Failed | Self::NoChoice | Self::NotNow)
    }

    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Claimed => 0,
            Self::Had => 1,
            Self::Unavailable => 2,
            Self::NoChoice | Self::NotNow => 3,
            Self::Failed => 4,
        }
    }
}

/// What there is behind one of the choices.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choice {
    /// The furniture, or less than one.
    pub item: i32,
    /// The pet: what it is, its breed and its name.
    pub pet: Option<(i32, i32, String)>,
    /// The badge, or nothing.
    pub badge: String,
}

impl Choice {
    /// One as the database has it, or `None` when there is nothing behind it.
    #[must_use]
    pub fn new(item: i32, (species, breed, name): (i32, i32, &str), badge: &str) -> Option<Self> {
        let name = match name.trim() {
            "" => PET,
            name => name,
        };
        let choice = Self {
            item: item.max(0),
            pet: (species >= 0).then(|| (species, breed.max(0), name.to_owned())),
            badge: badge.trim().to_owned(),
        };
        (choice.item > 0 || choice.pet.is_some() || !choice.badge.is_empty()).then_some(choice)
    }
}

/// What is on something somebody gives themselves: which picture, on a poster, and nothing on anything else.
#[must_use]
pub fn engraved(name: &str, sent: &str) -> String {
    let sent = sent.trim();
    let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || letter == b'_';
    let is_one = name.eq_ignore_ascii_case("poster")
        && (1..=LONGEST_POSTER).contains(&sent.len())
        && sent.bytes().all(is_plain);
    if is_one {
        sent.to_owned()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_is_not_a_woman_is_shown_the_looks_for_men() {
        let of = |gender| Look::new(gender, "hd-180-1").map(|look| look.is_female);
        assert_eq!(
            [" female", "F", "m", "", "x"].map(of),
            [true, true, false, false, false].map(Some)
        );
        assert_eq!(Look::new("M", " "), None);
        let looks: Vec<Look> = ["M", "F", "M"]
            .iter()
            .filter_map(|gender| Look::new(gender, "hd"))
            .collect();
        assert_eq!(choose(&looks, 1).len(), 2);
        assert_eq!(choose(&looks, -1).len(), 3);
    }

    #[test]
    fn only_a_poster_shows_what_was_asked() {
        assert_eq!(engraved("Poster", " 12_a "), "12_a");
        assert_eq!(engraved("poster", "1 2"), "");
        assert_eq!(engraved("chair", "12"), "");
    }

    #[test]
    fn a_choice_with_nothing_behind_it_is_none() {
        assert_eq!(Choice::new(-3, (-1, 4, "Rex"), " "), None);
        let pet = Choice::new(0, (37, -1, " "), "").and_then(|choice| choice.pet);
        assert_eq!(pet, Some((37, 0, PET.to_owned())));
        assert!(is_claim("cursed_dragon-1.a") && !is_claim("") && !is_claim("a b"));
    }
}
