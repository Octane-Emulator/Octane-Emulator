//! What the hotel reads from its database before it opens, and keeps.

use std::collections::HashMap;
use std::sync::Arc;

use polaris_game::room::bot::{Manners, Serve};

use crate::account::Ranks;
use crate::achievement::Achievements;
use crate::calendar::Campaign;
use crate::chat::{Bubble, Word};
use crate::clothing::Clothing;
use crate::craft::Recipes;
use crate::front::{Choices, Front, View};
use crate::furniture::Catalogue;
use crate::gamedata::{Gamedata, GamedataCare};
use crate::goal::Goal;
use crate::guild::badge::Parts;
use crate::house::House;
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
use crate::treasure::Hunts;
use crate::wheel::{Wheel, WheelCare};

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
    /// What Frank says.
    pub manners: Arc<Manners>,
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
    /// What people see who are in no room.
    pub front: Front,
    /// The calendars with doors.
    pub calendars: Vec<Campaign>,
    /// What everybody works for together.
    pub goal: Option<Goal>,
    /// What clients know of furniture.
    pub gamedata: Gamedata,
    /// What is hidden in the rooms.
    pub hunts: Hunts,
}

/// What people see who are in no room. A hotel can do without any part of it.
fn look_at_front(store: &dyn Store) -> Front {
    let care = store.rules().map(|rules| rules.front).unwrap_or_default();
    Front {
        view: store.front_view(&care.countdown).unwrap_or_else(|error| {
            tracing::error!(%error, "it is not known what the front of the hotel looks like");
            View::default()
        }),
        winners: store.winners(&care.question).unwrap_or_else(|error| {
            tracing::error!(%error, "it is not known who has done best");
            Vec::new()
        }),
        news: store.front_news().unwrap_or_else(|error| {
            tracing::error!(%error, "it is not known what is new");
            Vec::new()
        }),
    }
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
            manners: Arc::new(manners(store)),
            fauna: store.fauna()?,
            directory: store.directory()?,
            assortment: store.assortment()?,
            guild_parts: store.guild_parts()?.into_iter().collect(),
            manual: store.manual()?,
            tickets: store.open_tickets()?,
            front: look_at_front(store),
            calendars: store.campaigns().unwrap_or_else(|error| {
                tracing::error!(%error, "it is not known what calendars there are");
                Vec::new()
            }),
            goal: store.goal().unwrap_or_else(|error| {
                tracing::error!(%error, "it is not known what everybody works for");
                None
            }),
            gamedata: Gamedata::default(),
            hunts: store.hunts().unwrap_or_else(|error| {
                tracing::warn!(%error, "there are no treasure hunts");
                Hunts::default()
            }),
        })
    }

    /// Learns what clients know of furniture as well, which may be clothing nobody has listed.
    #[must_use]
    pub fn with_gamedata(mut self, care: &GamedataCare, store: &dyn Store) -> Self {
        self.gamedata = Gamedata::open(care);
        if let Some(clothing) = listed(store, &self.gamedata.learned.clothing) {
            self.clothing = clothing;
        }
        self
    }
}

/// Lists clothing that is not listed yet, and gives back all there is then. Nothing if there was nothing to list.
pub(crate) fn listed(store: &dyn Store, found: &[(String, String)]) -> Option<Clothing> {
    if found.is_empty() {
        return None;
    }
    let read = || -> Result<Option<Clothing>, StoreError> {
        if store.list_clothing(found)? == 0 {
            return Ok(None);
        }
        Ok(Some(store.clothing()?.into_iter().collect()))
    };
    read().unwrap_or_else(|error| {
        tracing::warn!(%error, "clothing that only the client knows of is not listed");
        None
    })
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
    /// The campaigns, with the quests and the reward tracks that belong to them.
    Campaigns,
    /// The polls there are.
    Polls,
    /// The quests there are.
    Quests,
    /// The tasks of the day.
    Tasks,
    /// What is on the wheel of fortune, with the settings that go for it.
    Wheel,
    /// The pads of the soundboard, with the ranks that may press them.
    Pads,
    /// What furniture there is, the songs for discs, and all that is made of furniture.
    Furniture,
    /// What people see who are in no room.
    Front,
    /// The calendars with doors.
    Calendars,
    /// The hotel's settings.
    Rules,
}

/// What is in its shop and what goes with that.
#[derive(Debug, Clone)]
pub struct Stock {
    /// What is in its shop.
    pub assortment: Assortment,
    /// The clothing that is sold as furniture.
    pub clothing: Clothing,
    /// What can be made out of furniture.
    pub recipes: Recipes,
    /// What there is to win from the recycler, each with its level.
    pub prizes: Vec<(i32, Prize)>,
}

/// What furniture there is, and what goes with that.
#[derive(Debug, Clone)]
pub struct Warehouse {
    /// What furniture there is.
    pub catalogue: Catalogue,
    /// The songs that may be on a disc.
    pub songs: Songs,
    /// What people become, for which some of it is given.
    pub talents: Vec<StoredLevel>,
    /// What is sold and made of it.
    pub stock: Stock,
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
    Menu(Arc<[Serve]>, Arc<Manners>),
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
    /// The quests there are and the reward tracks.
    Campaigns(Quests, Vec<Track>),
    /// The polls there are.
    Polls(Polls),
    /// The quests there are.
    Quests(Quests),
    /// The tasks of the day.
    Tasks(Tasks),
    /// What is on the wheel of fortune, with the settings that go for it.
    Wheel(Wheel, WheelCare),
    /// The pads of the soundboard, with the ranks that may press them.
    Pads(Vec<Sound>, Ranks),
    /// What furniture there is, and what goes with that.
    Furniture(Box<Warehouse>),
    /// What people see who are in no room, and what each has chosen there.
    Front(Box<Front>, HashMap<i32, Choices>),
    /// The calendars with doors.
    Calendars(Vec<Campaign>),
    /// The hotel's settings.
    Rules(Box<House>),
}

impl Stock {
    fn read(store: &dyn Store) -> Result<Self, StoreError> {
        Ok(Self {
            assortment: store.assortment()?,
            clothing: store.clothing()?.into_iter().collect(),
            recipes: store.recipes()?,
            prizes: store.recycler_prizes()?,
        })
    }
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
            Self::Menu => Lesson::Menu(store.serves()?.into(), Arc::new(manners(store))),
            Self::Fauna => Lesson::Fauna(store.fauna()?),
            Self::Directory => Lesson::Directory(store.directory()?),
            Self::GuildParts => Lesson::GuildParts(store.guild_parts()?.into_iter().collect()),
            Self::Achievements => {
                let achievements = store.achievements()?.into_iter().collect();
                Lesson::Achievements(achievements, store.talents()?)
            }
            Self::Tracks => Lesson::Tracks(store.tracks()?),
            Self::Campaigns => {
                Lesson::Campaigns(store.quests()?.into_iter().collect(), store.tracks()?)
            }
            Self::Polls => Lesson::Polls(store.polls()?),
            Self::Quests => Lesson::Quests(store.quests()?.into_iter().collect()),
            Self::Tasks => Lesson::Tasks(store.tasks()?.into_iter().collect()),
            Self::Wheel => Lesson::Wheel(store.wheel()?, store.rules()?.wheel),
            Self::Pads => Lesson::Pads(store.sounds()?, store.ranks()?),
            Self::Front => {
                Lesson::Front(Box::new(look_at_front(store)), store.front_choices(None)?)
            }
            Self::Calendars => Lesson::Calendars(store.campaigns()?),
            Self::Rules => Lesson::Rules(store.rules()?),
            Self::Furniture => Lesson::Furniture(Box::new(Warehouse {
                catalogue: store.catalogue()?.into_iter().collect(),
                songs: store.songs()?.into_iter().collect(),
                talents: store.talents()?,
                stock: Stock::read(store)?,
            })),
            Self::Assortment => Lesson::Assortment(Box::new(Stock::read(store)?)),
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

/// What Frank says. A hotel that has nothing of it has him say what he always has.
fn manners(store: &dyn Store) -> Manners {
    let answers = store.answers().unwrap_or_else(|error| {
        tracing::warn!(%error, "Frank has no answers");
        Vec::new()
    });
    crate::bot::manners(&answers)
}
