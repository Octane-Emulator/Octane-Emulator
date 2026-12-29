//! Naming people in what is said aloud: `@` and a name tells whoever is called that, wherever they are, and `@` and
//! one of a few words tells the whole room, all friends or everybody.
//!
//! What is said is read by [`Calling::read`], and [`choose`] says who hears of it. It is kept in the database, where
//! people look up later who has named them.

pub mod packet;
pub mod records;
mod table;

use std::collections::HashSet;

use crate::house::Settings;
use crate::navigator::{cut, is_same, trim};

/// How many of them a client is shown at once, at most.
const LARGEST_PAGE: i32 = 200;
/// The same, when the settings make no sense.
const USUAL_PAGE: i32 = 50;
/// How much of a room's name is kept.
const LONGEST_ROOM: usize = 64;
/// How much of what is said.
const LONGEST_TEXT: usize = 255;
/// What may follow a name without being part of it.
const PUNCTUATION: &[char] = &['.', ',', '!', '?', ';', ':', ')', ']', '}', '"', '\''];

/// Whoever holds this may name everybody.
pub const NAMES_EVERYBODY: &str = "acc_mention_everyone";
/// Whoever holds this may name all their friends.
pub const NAMES_FRIENDS: &str = "acc_mention_friends";

/// What is settled about naming people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionCare {
    /// Whether anybody is told.
    pub is_on: bool,
    /// The words that name more than one.
    pub words: Words,
    /// How many people one line can tell.
    pub most: usize,
    /// How many milliseconds somebody waits between two.
    pub pause: i64,
    /// The same between two that name more than one.
    pub crowd_pause: i64,
    /// The same between two looks at the list.
    pub list_pause: i64,
    /// The same between two looks further back.
    pub page_pause: i64,
    /// How many are shown at once.
    pub page: i32,
    /// After how many days one that has been read is thrown away, or 0 for never.
    pub kept_for: i64,
}

/// The words that name more than one, in small letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// Everybody in the hotel.
    pub everybody: Vec<String>,
    /// All friends.
    pub friends: Vec<String>,
    /// Everybody in the room.
    pub room: Vec<String>,
}

impl MentionCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        Self {
            is_on: settings.number("mentions.enabled", 1) == 1,
            words: Words {
                everybody: words(&settings.text("mentions.everyone.aliases", "all,everyone,tutti")),
                friends: words(&settings.text("mentions.friends.aliases", "friends,amici")),
                room: words(&settings.text("mentions.room.aliases", "room,stanza")),
            },
            most: usize::try_from(settings.number("mentions.max.targets", 50))
                .map_or(1, |most| most.max(1)),
            pause: settings.number("mentions.cooldown.ms", 3000),
            crowd_pause: settings.number("mentions.room.cooldown.ms", 15000),
            list_pause: settings.number("mentions.request.cooldown.ms", 2000),
            page_pause: settings.number("mentions.page.cooldown.ms", 300),
            page: page(settings.number("mentions.store.limit", USUAL_PAGE)),
            kept_for: settings.number("mentions.retention.days", 0),
        }
    }
}

impl Default for MentionCare {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

fn page(wanted: i32) -> i32 {
    if wanted <= 0 {
        USUAL_PAGE
    } else {
        wanted.min(LARGEST_PAGE)
    }
}

/// The words in a setting that has them with commas between, each once and in small letters.
#[must_use]
pub fn words(setting: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in setting.split(',') {
        let word = trim(word).to_lowercase();
        if !word.is_empty() && !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// Who is meant when it is more than one. Of two in a line the later one here counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Crowd {
    /// Everybody in the room.
    Room,
    /// All friends.
    Friends,
    /// Everybody in the hotel.
    Everybody,
}

/// Whom a line names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calling {
    /// More than one, by one of the words for that.
    pub crowd: Option<Crowd>,
    /// These, as they are written there.
    pub names: Vec<String>,
}

impl Calling {
    /// Reads what somebody says.
    #[must_use]
    pub fn read(text: &str, words: &Words) -> Self {
        let mut calling = Self::default();
        for name in text.split(' ').filter_map(|word| word.strip_prefix('@')) {
            if name.is_empty() {
                continue;
            }
            let word = bare(name).to_lowercase();
            if let Some(crowd) = words.meaning(&word) {
                calling.crowd = calling.crowd.max(Some(crowd));
            } else if !calling.names.iter().any(|known| known == name) {
                calling.names.push(name.to_owned());
            }
        }
        calling
    }
}

impl Words {
    fn meaning(&self, word: &str) -> Option<Crowd> {
        let has = |words: &[String]| words.iter().any(|known| known == word);
        if has(&self.everybody) {
            Some(Crowd::Everybody)
        } else if has(&self.friends) {
            Some(Crowd::Friends)
        } else if has(&self.room) {
            Some(Crowd::Room)
        } else {
            None
        }
    }
}

/// A name without what follows it in a sentence.
#[must_use]
pub fn bare(name: &str) -> &str {
    name.trim_end_matches(PUNCTUATION)
}

/// Somebody who is in the hotel, as far as it matters to who names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Present<'a> {
    /// Who.
    pub id: i32,
    /// Their name.
    pub name: &'a str,
    /// Whether they are in the room it is said in.
    pub is_here: bool,
    /// Whether they are a friend of whoever says it.
    pub is_friend: bool,
    /// What they are told of.
    pub hears: Hears,
}

/// What somebody is told of who is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hears {
    /// Nothing at all.
    Nothing,
    /// That they are named themselves.
    Names,
    /// That they are one of many as well.
    Crowds,
}

/// Who hears that they are named.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chosen {
    /// These, who are in the hotel.
    pub present: Vec<i32>,
    /// Whoever is called one of these and is not.
    pub absent: Vec<String>,
}

/// Decides who hears that they are named by this user, and at most how many.
///
/// `beasts` are the bots and pets in the room: whoever says the name of one means it, and not somebody of that name.
#[must_use]
pub fn choose(
    calling: &Calling,
    by: i32,
    people: &[Present<'_>],
    beasts: &[String],
    most: usize,
) -> Chosen {
    if let Some(crowd) = calling.crowd {
        let is_meant = |person: &&Present<'_>| match crowd {
            Crowd::Room => person.is_here,
            Crowd::Friends => person.is_friend,
            Crowd::Everybody => true,
        };
        let is_told = |person: &&Present<'_>| person.id != by && person.hears == Hears::Crowds;
        let told = people.iter().filter(is_meant).filter(is_told);
        return Chosen {
            present: told.map(|person| person.id).take(most).collect(),
            absent: Vec::new(),
        };
    }

    let mut chosen = Chosen::default();
    let mut seen = HashSet::new();
    let mut unknown: Vec<&str> = Vec::new();
    for name in calling.names.iter().take(most) {
        let is_beast = |called: &str| beasts.iter().any(|beast| is_same(beast, called));
        if is_beast(name) || is_beast(bare(name)) {
            continue;
        }
        let called = |name: &str| people.iter().find(|person| is_same(person.name, name));
        let Some(person) = called(name).or_else(|| called(bare(name))) else {
            unknown.push(name);
            continue;
        };
        if person.id != by && person.hears >= Hears::Names && seen.insert(person.id) {
            chosen.present.push(person.id);
        }
        if chosen.present.len() >= most {
            return chosen;
        }
    }
    for name in unknown {
        for name in [name, bare(name)] {
            if !name.is_empty() && !chosen.absent.iter().any(|known| known == name) {
                chosen.absent.push(name.to_owned());
            }
        }
    }
    chosen
}

/// Somebody has been named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Its number.
    pub id: i32,
    /// Who has said it.
    pub by: i32,
    /// Their name then.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// The room it was said in.
    pub room: i32,
    /// What that was called then.
    pub room_name: String,
    /// What was said.
    pub text: String,
    /// Whether more than one was meant, as a number.
    pub kind: i32,
    /// When.
    pub at: i32,
    /// Whether whoever is named has read it.
    pub is_read: bool,
}

impl Mention {
    /// The same, with no more of the room's name and of what is said than is kept.
    #[must_use]
    pub fn shortened(self) -> Self {
        Self {
            room_name: cut(&self.room_name, LONGEST_ROOM).to_owned(),
            text: cut(&self.text, LONGEST_TEXT).to_owned(),
            ..self
        }
    }
}
