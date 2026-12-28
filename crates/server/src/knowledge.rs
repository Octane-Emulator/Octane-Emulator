//! What the hotel reads from its database before it opens, and keeps.

use std::collections::HashMap;
use std::sync::Arc;

use polaris_game::room::bot::Serve;

use crate::account::Ranks;
use crate::achievement::Achievements;
use crate::chat::{Bubble, Word};
use crate::clothing::Clothing;
use crate::craft::Recipes;
use crate::furniture::Catalogue;
use crate::guild::badge::Parts;
use crate::moderation::{Manual, Ticket};
use crate::music::Songs;
use crate::navigator::Directory;
use crate::pet::Fauna;
use crate::poll::Polls;
use crate::quest::Quests;
use crate::recycler::Prize;
use crate::shop::Assortment;
use crate::soundboard::Sound;
use crate::store::{Store, StoreError};
use crate::talent::StoredLevel;
use crate::task::Tasks;
use crate::track::{Track, Tracks};
use crate::wheel::Wheel;

/// Everything the hotel has to know before anybody comes in.
#[derive(Debug, Default)]
pub struct Knowledge {
    /// What furniture there is.
    pub catalogue: Catalogue,
    /// The songs that may be on a disc.
    pub songs: Songs,
    /// The clothing that is sold as furniture.
    pub clothing: Clothing,
    /// What can be made out of furniture.
    pub recipes: Recipes,
    /// What there is to win from the recycler, each with its level.
    pub prizes: Vec<(i32, Prize)>,
    /// The wheel of fortune.
    pub wheel: Wheel,
    /// The polls there are.
    pub polls: Polls,
    /// The pads of the soundboard.
    pub sounds: Vec<Sound>,
    /// What there is to achieve.
    pub achievements: Achievements,
    /// What people become by that.
    pub talents: Vec<StoredLevel>,
    /// The quests there are.
    pub quests: Quests,
    /// The tasks of the day.
    pub tasks: Tasks,
    /// The reward tracks.
    pub tracks: Tracks,
    /// The words it does not want to read.
    pub words: Vec<Word>,
    /// The speech bubbles it has listed.
    pub bubbles: Vec<Bubble>,
    /// What it says.
    pub texts: Texts,
    /// The ranks people have in it.
    pub ranks: Ranks,
    /// What barkeepers have.
    pub menu: Arc<[Serve]>,
    /// The animals there are.
    pub fauna: Fauna,
    /// How it sorts its rooms.
    pub directory: Directory,
    /// What is in its shop.
    pub assortment: Assortment,
    /// What the badges of groups can be made of.
    pub guild_parts: Parts,
    /// What those who look after the hotel go by.
    pub manual: Manual,
    /// The calls for help nobody has seen to yet.
    pub tickets: Vec<Ticket>,
}

impl Knowledge {
    /// Reads all of it, which takes as long as the database does.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    pub fn gather(store: &dyn Store) -> Result<Self, StoreError> {
        Ok(Self {
            catalogue: store.catalogue()?.into_iter().collect(),
            songs: store.songs()?.into_iter().collect(),
            clothing: store.clothing()?.into_iter().collect(),
            recipes: store.recipes()?,
            prizes: store.recycler_prizes()?,
            // A hotel can do without.
            sounds: store.sounds().unwrap_or_else(|error| {
                tracing::error!(%error, "it is not known which sounds there are");
                Vec::new()
            }),
            wheel: store.wheel().unwrap_or_else(|error| {
                tracing::error!(%error, "it is not known what is on the wheel of fortune");
                Wheel::default()
            }),
            polls: store.polls().unwrap_or_else(|error| {
                tracing::error!(%error, "it is not known which polls there are");
                Polls::default()
            }),
            achievements: store.achievements()?.into_iter().collect(),
            talents: store.talents()?,
            quests: store.quests()?.into_iter().collect(),
            tasks: store.tasks()?.into_iter().collect(),
            tracks: store.tracks()?.into_iter().collect(),
            words: store.words()?,
            bubbles: store.bubbles()?,
            texts: Texts(store.texts()?),
            ranks: store.ranks()?,
            menu: store.serves()?.into(),
            fauna: store.fauna()?,
            directory: store.directory()?,
            assortment: store.assortment()?,
            guild_parts: store.guild_parts()?.into_iter().collect(),
            manual: store.manual()?,
            tickets: store.open_tickets()?,
        })
    }
}

/// Something the hotel can read again while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// The words it does not want to read.
    Words,
    /// The speech bubbles it has listed.
    Bubbles,
    /// What it says.
    Texts,
    /// The ranks people have in it.
    Ranks,
    /// What barkeepers have.
    Menu,
    /// The animals there are.
    Fauna,
    /// How it sorts its rooms.
    Directory,
    /// What is in its shop, what can be made out of furniture and what there is to win from the recycler.
    Assortment,
    /// What the badges of groups can be made of.
    GuildParts,
    /// What there is to achieve.
    Achievements,
    /// The reward tracks.
    Tracks,
    /// The polls there are.
    Polls,
}

/// What is in its shop and what goes with that.
#[derive(Debug, Clone)]
pub struct Stock {
    /// What is in its shop.
    pub assortment: Assortment,
    /// What can be made out of furniture.
    pub recipes: Recipes,
    /// What there is to win from the recycler, each with its level.
    pub prizes: Vec<(i32, Prize)>,
}

/// What came of reading it again.
#[derive(Debug, Clone)]
pub enum Lesson {
    /// The words it does not want to read.
    Words(Vec<Word>),
    /// The speech bubbles it has listed.
    Bubbles(Vec<Bubble>),
    /// What it says.
    Texts(Texts),
    /// The ranks people have in it.
    Ranks(Ranks),
    /// What barkeepers have.
    Menu(Arc<[Serve]>),
    /// The animals there are.
    Fauna(Fauna),
    /// How it sorts its rooms.
    Directory(Directory),
    /// What is in its shop and what goes with that.
    Assortment(Box<Stock>),
    /// What the badges of groups can be made of.
    GuildParts(Parts),
    /// What there is to achieve, and what people become by that.
    Achievements(Achievements, Vec<StoredLevel>),
    /// The reward tracks.
    Tracks(Vec<Track>),
    /// The polls there are.
    Polls(Polls),
}

impl Subject {
    /// Reads it, which takes as long as the database does.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    pub fn learn(self, store: &dyn Store) -> Result<Lesson, StoreError> {
        Ok(match self {
            Self::Words => Lesson::Words(store.words()?),
            Self::Bubbles => Lesson::Bubbles(store.bubbles()?),
            Self::Texts => Lesson::Texts(Texts(store.texts()?)),
            Self::Ranks => Lesson::Ranks(store.ranks()?),
            Self::Menu => Lesson::Menu(store.serves()?.into()),
            Self::Fauna => Lesson::Fauna(store.fauna()?),
            Self::Directory => Lesson::Directory(store.directory()?),
            Self::GuildParts => Lesson::GuildParts(store.guild_parts()?.into_iter().collect()),
            Self::Achievements => {
                let achievements = store.achievements()?.into_iter().collect();
                Lesson::Achievements(achievements, store.talents()?)
            }
            Self::Tracks => Lesson::Tracks(store.tracks()?),
            Self::Polls => Lesson::Polls(store.polls()?),
            Self::Assortment => Lesson::Assortment(Box::new(Stock {
                assortment: store.assortment()?,
                recipes: store.recipes()?,
                prizes: store.recycler_prizes()?,
            })),
        })
    }
}

/// What the hotel says to people, in the words its owner has chosen.
#[derive(Debug, Clone, Default)]
pub struct Texts(HashMap<String, String>);

impl Texts {
    /// These texts, by their names.
    #[must_use]
    pub const fn new(texts: HashMap<String, String>) -> Self {
        Self(texts)
    }

    /// The text of this name, or, in a hotel that does not have it, this one.
    #[must_use]
    pub fn say(&self, name: &str, otherwise: &str) -> String {
        self.0
            .get(name)
            .map_or(otherwise, String::as_str)
            .to_owned()
    }
}
