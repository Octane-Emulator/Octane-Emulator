//! What somebody buys: what is in it, what it costs, and what comes of it.

use octane_game::furniture::Limited;
use octane_game::room::profile::Gender;
use octane_game::{Bot, Pet};

use super::Offer;
use super::order;
use crate::chat::shorten;
use crate::furniture::{Article, Catalogue, Make, Sort, StoredItem, coloured};
use crate::habbicon::Change;
use crate::music::Songs;
use crate::pet::Fauna;
use crate::purse::{Booked, Currency};
use crate::wired::api::Enough;

/// How long the state of a new copy may be.
const LONGEST_STATE: usize = 1000;
/// Plants that grow in place of learning, which this hotel does not sell.
const MONSTER_PLANT: i32 = 16;
/// Furniture that leads to the forum of a group.
const FORUM_TERMINAL: &str = "guild_forum";
/// Bots that only some people may have.
const FRANK: [&str; 2] = ["bot_frank", "rentable_bot_frank"];

/// Somebody who buys something, as far as it matters for what they get.
#[derive(Debug, Clone, Copy)]
pub struct Buyer<'a> {
    /// How they are drawn, which their effects go by.
    pub gender: Gender,
    /// Whether they are in the club.
    pub is_in_club: bool,
    /// Whether they may have a bot of a kind that is not for everybody.
    pub may_have_frank: bool,
    /// The groups they are in.
    pub guilds: &'a [i32],
    /// Whether they may give any group they are in a forum.
    pub may_open_forums: bool,
    /// What their client says to it: what a pet is to be called and look like, what is to be written
    /// on it, or the state it is to have.
    pub text: &'a str,
    /// The same, written on something with their name and the date.
    pub engraved: &'a str,
    /// What is written on it instead when they do not have the badge that it would show.
    pub mocked: &'a str,
    /// Their name and the date, as they are on a disc.
    pub signed: &'a str,
    /// The songs that may be on a disc.
    pub songs: &'a Songs,
}

/// Something that is in what somebody buys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Good {
    /// A copy of a piece of furniture.
    Furniture {
        /// Which piece.
        article: i32,
        /// Its state.
        state: String,
        /// The badge it shows, and its state if they do not have that.
        badge: Option<(String, String)>,
        /// Whether there are two, and one leads to the other.
        is_pair: bool,
        /// Whether it leads to any other of its kind.
        is_hopper: bool,
        /// The group it is of, if it is furniture of one.
        guild: Option<GuildMark>,
    },
    /// A badge.
    Badge(String),
    /// A habbicon.
    Habbicon {
        /// Which.
        id: i32,
        /// Whether it is bought in the shop. Otherwise it is a prize, which somebody who has it does without.
        is_sold: bool,
    },
    /// An effect.
    Effect(Effect),
    /// A bot.
    Bot {
        /// What it is called.
        name: String,
        /// Its motto.
        motto: String,
        /// What it looks like.
        figure: String,
        /// How it is drawn.
        gender: String,
        /// What it does.
        kind: String,
    },
    /// A pet.
    Pet {
        /// What it is called.
        name: String,
        /// What kind of animal it is.
        species: i32,
        /// Its breed.
        breed: i32,
        /// Its colour.
        colour: String,
    },
}

impl Good {
    /// A copy of a piece in some state, whatever else the shop would make of it.
    #[must_use]
    pub const fn piece(article: i32, state: String) -> Self {
        Self::Furniture {
            article,
            state,
            badge: None,
            is_pair: false,
            is_hopper: false,
            guild: None,
        }
    }
}

/// The group that a new copy is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuildMark {
    /// Which.
    pub guild: i32,
    /// What comes of it for the forum of the group.
    pub forum: ForumWay,
}

/// What comes of buying furniture for the forum of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForumWay {
    /// Nothing.
    None,
    /// It is a way into it. The group has one from now on, if it is whose the group is who buys this.
    ForOwner,
    /// The same, whoever buys it.
    ForAnybody,
}

/// An effect somebody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    /// Which.
    pub number: i32,
    /// For how many seconds each time, or 0 when it is for good.
    pub lasts: i32,
}

/// What sort of purchase it is. The emulator has a way of its own for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Only furniture, which is not rented.
    Furniture,
    /// Only badges and effects.
    Honours,
    /// Only bots and pets.
    Companions,
    /// Anything else.
    Mixed,
}

/// What somebody is about to buy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// Who.
    pub user: i32,
    /// The offer it is.
    pub offer: i32,
    /// What that is called.
    pub name: String,
    /// How many of it.
    pub amount: i32,
    /// What sort of purchase it is.
    pub way: Way,
    /// What is in it.
    pub goods: Vec<Good>,
    /// Whether there is only one thing in the offer.
    pub is_single: bool,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs of another currency.
    pub points: i32,
    /// Which that is.
    pub currency: Currency,
    /// Whether they do not have to pay those, for they have no end of them.
    pub is_spared: (bool, bool),
    /// Whether nothing is written down of it, for it is given to them.
    pub is_free: bool,
    /// Which copy of an edition it is, if there is an end to them.
    pub edition: Option<Limited>,
    /// How many copies of editions anybody may buy in a day: in all, and of the same.
    pub daily: Option<(i32, i32)>,
    /// Until when what is in it is rented, or `None` when it is sold.
    pub rented_until: Option<i64>,
    /// The bubble to talk in that comes with it, or 0.
    pub bubble: i32,
    /// Which articles are clothing that goes straight into their wardrobe, and which clothing that is.
    pub unlocks: Vec<(i32, i32)>,
    /// When, in seconds since 1970.
    pub now: i64,
}

impl Order {
    /// What is really paid for it, in credits and of the other currency.
    #[must_use]
    pub const fn charge(&self) -> (i32, i32) {
        let (credits, points) = self.is_spared;
        (
            if credits || self.is_free {
                0
            } else {
                self.credits
            },
            if points || self.is_free {
                0
            } else {
                self.points
            },
        )
    }
}

/// Why somebody does not get what they wanted to buy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// There is only a badge in it, and they have that.
    HasBadge,
    /// They have an effect in it for good.
    HasEffect,
    /// There is only a bubble to talk in in it, and they have that.
    HasBubble,
    /// It is a habbicon, and they have that or can claim it.
    HasHabbicon,
    /// They have as many boxes that let programs at a room as they can.
    EnoughBoxes(Enough),
    /// They have bought this many copies of editions today, and may not buy more.
    EnoughToday(i32),
    /// The same, of this one.
    EnoughOfItToday(i32),
    /// They do not have the money.
    TooPoor,
    /// Somebody has the copy of an edition already that it is for.
    Taken,
    /// It cannot be made.
    Impossible,
}

/// What somebody has got.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Receipt {
    /// Furniture.
    pub furniture: Vec<StoredItem>,
    /// Badges.
    pub badges: Vec<NewBadge>,
    /// Effects, one for each time they got one.
    pub effects: Vec<Effect>,
    /// Bots.
    pub bots: Vec<Bot>,
    /// Pets.
    pub pets: Vec<Pet>,
    /// What they have paid of each currency, and what the books say of it.
    pub paid: Vec<(Currency, i32, Booked)>,
    /// Whether they have the bubble only now.
    pub has_new_bubble: bool,
    /// What has changed about their habbicons, if anything.
    pub icons: Option<Box<Change>>,
    /// The clothing that is in their wardrobe now. What it came as is no more, and is not with the furniture.
    pub unlocked: Vec<i32>,
    /// The badge something was to show that they do not have.
    pub is_mocked_for: Option<String>,
    /// The groups that have a forum only now, and what they are called.
    pub forums: Vec<(i32, String)>,
}

/// A badge somebody has just got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBadge {
    /// The number it has as theirs.
    pub id: i32,
    /// Which badge.
    pub code: String,
    /// How many people have it.
    pub owners: i32,
}

/// What comes of somebody buying something.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// They have it.
    Done(Box<Receipt>),
    /// They do not, and have paid nothing.
    Refused(Refusal),
}

/// What a client writes of the pet somebody buys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetWish<'a> {
    /// What it is to be called.
    pub name: &'a str,
    breed: &'a str,
    colour: &'a str,
}

impl<'a> PetWish<'a> {
    /// Reads it. There is a line for each.
    #[must_use]
    pub fn read(text: &'a str) -> Option<Self> {
        let mut lines = text.trim_end_matches('\n').split('\n');
        let wish = Self {
            name: lines.next()?,
            breed: lines.next()?,
            colour: lines.next()?,
        };
        lines.next().is_none().then_some(wish)
    }
}

/// What is in this many of an offer for somebody, and what sort of purchase that is. `None` when they
/// cannot have it.
#[must_use]
pub fn pack(
    offer: &Offer,
    amount: i32,
    (catalogue, fauna): (&Catalogue, &Fauna),
    buyer: &Buyer<'_>,
) -> Option<(Way, Vec<Good>)> {
    // Whatever else is said to be in such an offer is not.
    if offer.record.icon > 0 {
        let icon = Good::Habbicon {
            id: offer.record.icon,
            is_sold: true,
        };
        return Some((Way::Mixed, vec![icon]));
    }
    let articles: Vec<&Article> = offer
        .articles
        .iter()
        .filter_map(|&article| catalogue.article(article))
        .collect();
    let way = way(offer, &articles);
    let mut goods = Vec::new();
    for _ in 0..amount {
        for article in &articles {
            let good = good(offer, article, fauna, buyer)?;
            for _ in 0..offer.amount_of(article.definition.id) {
                goods.extend(good.clone());
            }
        }
    }
    if way == Way::Honours {
        sort_honours(&mut goods);
    }
    Some((way, goods))
}

fn way(offer: &Offer, articles: &[&Article]) -> Way {
    let is_honour = |article: &&Article| matches!(article.sort, Sort::Badge | Sort::Effect);
    let is_alive = |article: &&Article| article.is_bot() || article.is_pet();
    if articles.is_empty() {
        Way::Mixed
    } else if articles.iter().all(is_honour) {
        Way::Honours
    } else if articles.iter().all(is_alive) {
        Way::Companions
    } else if offer.record.rented_for > 0 || articles.iter().any(|a| is_honour(a) || is_alive(a)) {
        Way::Mixed
    } else {
        Way::Furniture
    }
}

/// Badges come first, once each, and then effects, the same ones together.
fn sort_honours(goods: &mut Vec<Good>) {
    let mut badges: Vec<Good> = Vec::new();
    let mut effects: Vec<Effect> = Vec::new();
    for good in goods.drain(..) {
        match good {
            Good::Effect(effect) => effects.push(effect),
            good if !badges.contains(&good) => badges.push(good),
            _ => {}
        }
    }
    let mut numbers: Vec<i32> = Vec::new();
    for effect in &effects {
        if !numbers.contains(&effect.number) {
            numbers.push(effect.number);
        }
    }
    *goods = badges;
    for number in order::put(numbers) {
        let same = effects.iter().filter(|effect| effect.number == number);
        goods.extend(same.map(|&effect| Good::Effect(effect)));
    }
}

/// What a piece is for somebody. That may be nothing, as an effect is that is for the others.
#[expect(
    clippy::option_option,
    reason = "nothing in it is another answer than that it cannot be made"
)]
fn good(
    offer: &Offer,
    article: &Article,
    fauna: &Fauna,
    buyer: &Buyer<'_>,
) -> Option<Option<Good>> {
    let name = article.definition.name.as_str();
    if article.is_bot() {
        if FRANK.contains(&name) && !buyer.may_have_frank {
            return None;
        }
        return bot(offer).map(Some);
    }
    if article.sort == Sort::Effect {
        let number = match buyer.gender {
            Gender::Male => article.effect,
            Gender::Female => article.effect_on_women,
        };
        let effect = Effect {
            number,
            lasts: offer.effect_lasts(),
        };
        return Some((number > 0).then_some(Good::Effect(effect)));
    }
    if article.is_pet() {
        return pet(name, fauna, buyer).map(Some);
    }
    if article.sort == Sort::Badge {
        return Some(Some(Good::Badge(name.to_owned())));
    }
    if article.make == Make::Guild {
        return of_a_guild(article, buyer).map(Some);
    }
    if article.make == Make::Disc {
        // Which song it is the offer says.
        let song = buyer.songs.of_code(&offer.record.details)?;
        let written = song.written(buyer.signed);
        return Some(Some(plain(article, written)));
    }
    Some(Some(piece(article, buyer)))
}

/// A copy of a piece of furniture in this state.
fn plain(article: &Article, state: String) -> Good {
    Good::Furniture {
        article: article.definition.id,
        state,
        badge: None,
        is_pair: false,
        is_hopper: false,
        guild: None,
    }
}

/// A copy of a piece of furniture for a group, which their client says the number of. They have to be in it.
fn of_a_guild(article: &Article, buyer: &Buyer<'_>) -> Option<Good> {
    let guild = buyer.text.parse().ok()?;
    let is_in = buyer.guilds.contains(&guild);
    let forum = match (
        article.definition.name == FORUM_TERMINAL,
        buyer.may_open_forums,
    ) {
        (false, _) => ForumWay::None,
        (true, false) => ForumWay::ForOwner,
        (true, true) => ForumWay::ForAnybody,
    };
    is_in.then(|| Good::Furniture {
        article: article.definition.id,
        state: String::new(),
        badge: None,
        is_pair: false,
        is_hopper: false,
        guild: Some(GuildMark { guild, forum }),
    })
}

/// A copy of a piece of furniture for somebody, with what they say to it.
pub(crate) fn piece(article: &Article, buyer: &Buyer<'_>) -> Good {
    let name = article.definition.name.as_str();
    let state = match article.make {
        Make::Engraved | Make::BadgeDisplay => buyer.engraved,
        _ => buyer.text,
    };
    let state = shorten(state, LONGEST_STATE);
    let mocked = || shorten(buyer.mocked, LONGEST_STATE).to_owned();
    Good::Furniture {
        article: article.definition.id,
        state: if article.make == Make::Coloured {
            coloured(name, state)
        } else {
            state.to_owned()
        },
        badge: (article.make == Make::BadgeDisplay).then(|| (buyer.text.to_owned(), mocked())),
        is_pair: article.make == Make::Pair,
        is_hopper: article.make == Make::Hopper,
        guild: None,
    }
}

/// The bot an offer describes.
fn bot(offer: &Offer) -> Option<Good> {
    let details = offer.record.details.split(';');
    let details: Vec<(&str, &str)> = details.filter_map(|part| part.split_once(':')).collect();
    // What is said last counts.
    let detail = |name| {
        let mut said = details.iter().rev().filter(|(known, _)| *known == name);
        said.next().map(|(_, value)| (*value).to_owned())
    };
    Some(Good::Bot {
        name: detail("name")?,
        motto: detail("motto")?,
        figure: detail("figure")?,
        gender: detail("gender")?.to_uppercase(),
        kind: offer
            .record
            .name
            .replace("rentable_bot_", "")
            .replace("bot_", "")
            .replace("visitor_logger", "visitor_log"),
    })
}

fn pet(article: &str, fauna: &Fauna, buyer: &Buyer<'_>) -> Option<Good> {
    let wish = PetWish::read(buyer.text)?;
    let species: i32 = article.to_lowercase().replace("a0 pet", "").parse().ok()?;
    let breed: i32 = wish.breed.parse().ok()?;
    let is_colour =
        wish.colour.len() == 6 && wish.colour.bytes().all(|sign| sign.is_ascii_hexdigit());
    let is_sold = fauna.sells(species, breed, buyer.is_in_club);
    if species == MONSTER_PLANT || !is_colour || !is_sold || !fauna.knows(species) {
        return None;
    }
    Some(Good::Pet {
        name: wish.name.to_owned(),
        species,
        breed,
        colour: wish.colour.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::PetWish;

    #[test]
    fn a_pet_takes_three_lines() {
        let wish = PetWish {
            name: "Rex",
            breed: "2",
            colour: "FFFFFF",
        };
        for one in ["Rex\n2\nFFFFFF", "Rex\n2\nFFFFFF\n"] {
            assert_eq!(PetWish::read(one), Some(wish));
        }
        for not_one in ["", "Rex\n2", "Rex\n2\nFFFFFF\nmore"] {
            assert_eq!(PetWish::read(not_one), None, "{not_one:?}");
        }
    }
}
