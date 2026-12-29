//! Every piece of furniture there is, and what is made of a stored copy of one.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;

use jiff::tz::TimeZone;
use polaris_game::furniture::chest::{Chest, Inside, Seeds, Stowed};
use polaris_game::furniture::details::{Details, coloured};
use polaris_game::furniture::highscore::{self, HighScores, Marks};
use polaris_game::furniture::window::Window;
use polaris_game::furniture::wired::contract::{Ware, Wares};
use polaris_game::furniture::{
    Articles, Crest, FloorItem, Limited, Mount, Nature, Owner, Shown, WallItem, WallPlace, rarity,
    seeded,
};
use polaris_game::{Arrangement, Definition, Direction, Item, ItemId, Position};

use super::{Category, Make, window};
use crate::chest::{self, ChestCare, StoredChest, StoredPiece, settings};

/// What the piece is called that every poster is a copy of.
const POSTER: &str = "poster";

/// Furniture that stands for money, which nobody sells for money.
const MONEY_NAMES: [&str; 4] = ["CF_", "CFC_", "PF_", "DF_"];

/// The behaviours of what is for pets.
const FOR_PETS: [&str; 9] = [
    "breeding_nest",
    "monsterplant_seed",
    "nest",
    "obstacle",
    "pet_drink",
    "pet_food",
    "pet_toy",
    "pet_trampoline",
    "pet_tree",
];

/// Whether what behaves like this is for pets.
pub(super) fn is_for_pets(behaviour: &str) -> bool {
    FOR_PETS.contains(&behaviour)
}

/// A piece of furniture as a hotel has it: what a room has to know of it, and what may be done with
/// a copy of it outside one.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the hotel's catalogue"
)]
pub struct Article {
    /// What it is.
    pub definition: Arc<Definition>,
    /// What people call it.
    pub title: String,
    /// What an inventory shows it among.
    pub category: Category,
    /// Whether it may be traded.
    pub is_tradable: bool,
    /// Whether it may go into the recycler. It has to be tradable as well.
    pub is_recyclable: bool,
    /// Whether it may be put up for sale. It has to be tradable as well.
    pub is_sellable: bool,
    /// Whether an inventory shows copies of it as one pile.
    pub is_stackable: bool,
    /// Whether it may be given to somebody.
    pub is_giftable: bool,
    /// Whether it may go into a chest. It has to be tradable as well.
    pub is_storable: bool,
    /// Whether it is made for a guild.
    pub is_of_a_guild: bool,
    /// Whether it is something for pets.
    pub is_for_pets: bool,
    /// What sort of thing it is.
    pub sort: Sort,
    /// What else there is to know of it, such as which poster it is.
    pub details: String,
    /// The effect that it is on a man, or 0.
    pub effect: i32,
    /// The effect that it is on a woman, or 0.
    pub effect_on_women: i32,
    /// What the database says it does.
    pub behaviour: String,
    /// How a new copy of it is made.
    pub make: Make,
}

/// What sort of thing there is to have. Not all of it is furniture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// Something for the floor.
    #[default]
    Floor,
    /// Something for a wall.
    Wall,
    /// An effect on whoever has it.
    Effect,
    /// A badge.
    Badge,
    /// A bot.
    Robot,
    /// Membership of the club.
    Club,
    /// A pet.
    Pet,
}

impl Sort {
    /// The sort a letter stands for, which is something for the floor if there is none.
    #[must_use]
    pub fn of(letter: &str) -> Self {
        match letter.to_ascii_lowercase().as_str() {
            "i" => Self::Wall,
            "e" => Self::Effect,
            "b" => Self::Badge,
            "r" => Self::Robot,
            "h" => Self::Club,
            "p" => Self::Pet,
            _ => Self::Floor,
        }
    }

    /// The letter a client knows it by.
    #[must_use]
    pub const fn letter(self) -> &'static str {
        match self {
            Self::Floor => "s",
            Self::Wall => "i",
            Self::Effect => "e",
            Self::Badge => "b",
            Self::Robot => "r",
            Self::Club => "h",
            Self::Pet => "p",
        }
    }
}

impl Article {
    /// Whether a copy can be put up for sale.
    #[must_use]
    pub fn goes_to_market(&self) -> bool {
        let name = &self.definition.name;
        let is_money = MONEY_NAMES.iter().any(|start| name.starts_with(start));
        self.is_sellable && self.is_tradable && !is_money
    }

    /// Whether it is a pet and no furniture.
    #[must_use]
    pub fn is_pet(&self) -> bool {
        self.definition.name.to_lowercase().starts_with("a0 pet")
    }

    /// Whether it is a bot and no furniture.
    #[must_use]
    pub fn is_bot(&self) -> bool {
        let name = &self.definition.name;
        name.starts_with("bot_") || name.starts_with("rentable_bot_")
    }
}

/// Every piece of furniture there is.
#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    pieces: HashMap<i32, Article>,
    /// The number of each by its name in small letters. Of several with the same the first counts.
    names: HashMap<String, i32>,
    /// What the hotel says about chests.
    chests: ChestCare,
    /// The clocks of the hotel, which boards for the best scores go by. `None` is UTC.
    zone: Option<TimeZone>,
    /// What the rooms have to know of all of it.
    wares: Arc<Wares>,
    /// All of it that is furniture, for rooms in which boxes make more of it.
    articles: Articles,
}

/// Where a stored copy is.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The room it is in, or 0 when its owner has it.
    pub room: i32,
    /// The square its corner is on, across.
    pub x: i32,
    /// The square its corner is on, down.
    pub y: i32,
    /// How high it stands.
    pub z: f64,
    /// Which way it faces.
    pub rotation: i32,
    /// Where on a wall it hangs.
    pub wall: String,
}

/// A copy of a piece of furniture as it is stored.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredItem {
    /// Its number.
    pub id: i32,
    /// Which piece in the catalogue it is a copy of.
    pub article: i32,
    /// Whose it is.
    pub owner: i32,
    /// What they are called.
    pub owner_name: String,
    /// On whose account it is on loan from the builders' club, if it is.
    pub borrower: Option<i32>,
    /// Where it is.
    pub place: Place,
    /// Its state.
    pub state: String,
    /// The teleporter it leads to, if it is one that leads anywhere.
    pub leads_to: Option<i32>,
    /// The group it belongs to, if it belongs to one.
    pub crest: Option<Arc<Crest>>,
    /// What is in it, if it is a chest that has been put to use.
    pub chest: Option<StoredChest>,
    /// What is written on it, if it is a board for the best scores with anything on it.
    pub scores: Option<Box<Marks>>,
    /// What it is set to, if it is a wired box that somebody has set, or what is in its window, if it has one.
    pub setup: String,
    /// Which copy of a limited edition it is, if it is one.
    pub limited: Option<Limited>,
    /// Until when it is rented, in seconds since 1970, or nothing when it is its owner's for good.
    pub rented_until: Option<i64>,
    /// Whether people may walk under it.
    pub allows_underpass: bool,
}

/// What the builders' club goes by as the owner of what it lends.
const LENDER: (i32, &str) = (1, "Builders Club");

impl FromIterator<Article> for Catalogue {
    fn from_iter<T: IntoIterator<Item = Article>>(articles: T) -> Self {
        let mut catalogue = Self::default();
        let mut wares = Vec::new();
        for article in articles {
            let id = article.definition.id;
            let name = article.definition.name.to_lowercase();
            let first = catalogue.names.entry(name).or_insert(id);
            *first = id.min(*first);
            let definition = &article.definition;
            let is_chest = matches!(definition.kind.nature, Nature::Chest(_));
            let ware = Ware {
                is_wall: definition.mount == Mount::Wall,
                sprite: definition.sprite,
                is_fit: article.is_tradable && article.is_storable && !is_chest,
            };
            wares.push((id, ware));
            catalogue.pieces.insert(id, article);
        }
        catalogue.wares = Arc::new(wares.into_iter().collect());
        let pieces = catalogue.pieces.values();
        let furniture = pieces.filter(|article| matches!(article.sort, Sort::Floor | Sort::Wall));
        catalogue.articles = furniture
            .map(|article| Arc::clone(&article.definition))
            .collect();
        catalogue
    }
}

/// A number that has nothing to do with the number of a copy, but is always the same for it.
fn luck(item: i32) -> u64 {
    let mut mixed = u64::from(item.unsigned_abs()).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed ^ (mixed >> 31)
}

/// The window a copy has that is written down with this, if it is furniture with one.
fn window_of(nature: Nature, text: &str) -> Option<Window> {
    let Nature::Window(kind) = nature else {
        return None;
    };
    (!text.is_empty()).then(|| window::read(kind, text))
}

impl Catalogue {
    /// The same in a hotel that says this about chests.
    #[must_use]
    pub const fn with_chests(mut self, chests: ChestCare) -> Self {
        self.chests = chests;
        self
    }

    /// The same in a hotel with these clocks.
    #[must_use]
    pub fn with_zone(mut self, zone: TimeZone) -> Self {
        self.zone = Some(zone);
        self
    }

    /// What the rooms have to know of all of it.
    #[must_use]
    pub fn wares(&self) -> Arc<Wares> {
        Arc::clone(&self.wares)
    }

    /// All of it that is furniture.
    #[must_use]
    pub fn articles(&self) -> Articles {
        self.articles.clone()
    }

    /// The chest that a copy is, if it is one.
    fn chest(&self, id: i32, article: &Article, stored: Option<StoredChest>) -> Option<Chest> {
        let Nature::Chest(keeps) = article.definition.kind.nature else {
            return None;
        };
        let size = chest::size(keeps, &article.definition.name);
        let stored = stored.unwrap_or_default();
        let (care, history) = settings::read(&stored.settings);
        let lot = RandomState::new();
        let inside = Inside {
            level: stored.level.clamp(0, size.most_levels()),
            care,
            coins: stored.coins.max(0),
            furniture: stored
                .furniture
                .into_iter()
                .map(|piece| self.stow(piece))
                .collect(),
            history,
            ..Inside::default()
        };
        Some(Chest::new(
            ItemId::new(id),
            size,
            self.chests.is_for_its_owner,
            Seeds {
                shown: lot.hash_one(0).cast_signed(),
                given: lot.hash_one(1).cast_signed(),
            },
            inside,
        ))
    }

    /// What a chest has to know of a piece of furniture in it. One of a piece that is no longer in the catalogue is
    /// something plain on the floor.
    fn stow(&self, piece: StoredPiece) -> Stowed {
        let article = self.article(piece.article);
        let is_wall = article.is_some_and(|article| article.definition.mount == Mount::Wall);
        let is_poster = article.is_some_and(|article| article.definition.name == POSTER);
        let sprite = article.map_or(0, |article| article.definition.sprite);
        Stowed {
            id: piece.id,
            batch: piece.batch,
            article: piece.article,
            sprite: if sprite > 0 { sprite } else { piece.article },
            is_wall,
            poster: if is_wall && is_poster {
                piece.state.clone()
            } else {
                String::new()
            },
            state: piece.state,
            limited: piece.limited,
            category: article.map_or(0, |article| article.category.number()),
            is_stackable: article.is_none_or(|article| article.is_stackable),
        }
    }

    /// Something that is about to go into a chest, with whatever else does.
    pub(crate) fn stow_item(&self, item: &Item, batch: i64) -> Stowed {
        self.stow(StoredPiece {
            id: item.id.get(),
            batch,
            article: item.definition.id,
            state: item.saved_state().into_owned(),
            limited: item.limited,
        })
    }

    /// A piece, by its number.
    #[must_use]
    pub fn article(&self, id: i32) -> Option<&Article> {
        self.pieces.get(&id)
    }

    /// The piece for the floor with the lowest number of those that are like this.
    pub(crate) fn first_on_floor(
        &self,
        is_one: impl Fn(&Definition) -> bool,
    ) -> Option<&Arc<Definition>> {
        let pieces = self.pieces.iter().filter(|(_, piece)| {
            piece.definition.mount == Mount::Floor && is_one(&piece.definition)
        });
        let first = pieces.min_by_key(|&(&id, _)| id);
        first.map(|(_, piece)| &piece.definition)
    }

    /// A piece, by what it is called, in whatever letters. Of several the first counts.
    #[must_use]
    pub fn called(&self, name: &str) -> Option<&Article> {
        self.pieces.get(self.names.get(&name.to_lowercase())?)
    }

    /// The first piece of this sort that is drawn like this.
    pub(crate) fn drawn_as(&self, sprite: i32, sort: Sort) -> Option<&Article> {
        let alike = self.pieces.values().filter(|article| {
            sprite > 0 && article.definition.sprite == sprite && article.sort == sort
        });
        alike.min_by_key(|article| article.definition.id)
    }

    /// Whether a piece is a disc for a song.
    pub(crate) fn is_disc(&self, id: i32) -> bool {
        self.article(id)
            .is_some_and(|article| article.make == Make::Disc)
    }

    /// The disc that new songs come on: this one if it is one, and else the first that the emulator comes by.
    #[must_use]
    pub fn disc(&self, chosen: i32) -> Option<i32> {
        if self.is_disc(chosen) {
            return Some(chosen);
        }
        // The emulator has read them from the last to the first.
        let mut all: Vec<i32> = self.pieces.keys().copied().filter(|&id| id != 0).collect();
        all.sort_unstable_by(|one, other| other.cmp(one));
        let all = crate::shop::in_open_map_order(all);
        all.into_iter().find(|&id| self.is_disc(id))
    }

    /// The number of the first piece whose name begins like this.
    pub(crate) fn first_like(&self, start: &str) -> Option<i32> {
        let alike = self.pieces.values().map(|article| &article.definition);
        let alike = alike.filter(|piece| piece.name.to_lowercase().starts_with(start));
        alike.map(|piece| piece.id).min()
    }

    /// The first pieces with this somewhere in their names, however it is written, by those names. For nothing there are none.
    #[must_use]
    pub fn with_in_name(&self, part: &str) -> Vec<&Article> {
        const MOST: usize = 30;
        let part = part.to_lowercase();
        if part.is_empty() {
            return Vec::new();
        }
        let named = self.pieces.values();
        let named = named.filter(|piece| piece.definition.name.to_lowercase().contains(&part));
        let mut named: Vec<_> = named.collect();
        named.sort_by_key(|piece| piece.definition.id);
        named.truncate(MOST);
        named.sort_by_key(|piece| piece.definition.name.to_lowercase());
        named
    }

    /// Follows another, and gives back what is not as it was there. What was known of drawings is known still.
    pub(crate) fn succeed(&mut self, before: &Self) -> HashMap<i32, Arc<Definition>> {
        let mut changed = HashMap::new();
        for (&id, article) in &mut self.pieces {
            let Some(old) = before.article(id).map(|article| &article.definition) else {
                continue;
            };
            if old.name == article.definition.name {
                Arc::make_mut(&mut article.definition).drawing = old.drawing.clone();
            }
            if *old == article.definition {
                article.definition = Arc::clone(old);
            } else {
                changed.insert(id, Arc::clone(&article.definition));
            }
        }
        changed
    }

    /// How many pieces there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// The copies somebody has. Those of pieces that are no longer in the catalogue stay in the
    /// database and are not among them.
    #[must_use]
    pub fn items(&self, stored: Vec<StoredItem>, now: i64) -> Vec<Item> {
        let mut names = HashMap::new();
        let zone = self.zone.clone().unwrap_or(TimeZone::UTC);
        stored
            .into_iter()
            .filter_map(|stored| self.item(stored, &mut names, now))
            .map(|(mut item, _)| {
                // A room sees to that itself, which has also to forget what will never be shown again.
                if let Some(board) = &mut item.scores {
                    Arc::make_mut(board).show(now, &zone);
                }
                item
            })
            .collect()
    }

    /// The furniture of a room, for now as if nobody could walk under it.
    pub(crate) fn arrange(&self, stored: Vec<StoredItem>, now: i64) -> Arrangement {
        let mut names = HashMap::new();
        let (mut floor, mut walls) = (Vec::new(), Vec::new());
        let mut loans: u16 = 0;
        for stored in stored {
            let Some((mut item, place)) = self.item(stored, &mut names, now) else {
                continue;
            };
            if item.borrower.is_some() {
                item.id = ItemId::on_loan(item.id.get(), loans);
                loans = loans.wrapping_add(1);
            }
            match item.definition.mount {
                Mount::Wall => walls.push(WallItem {
                    item,
                    place: WallPlace::stored(place.wall),
                }),
                Mount::Floor => {
                    let (Ok(x), Ok(y)) = (u16::try_from(place.x), u16::try_from(place.y)) else {
                        tracing::warn!(item = %item.id, "stands on no square, and is left out");
                        continue;
                    };
                    floor.push(FloorItem {
                        item,
                        position: Position::new(x, y),
                        rotation: Direction::from_rotation(place.rotation),
                        z: place.z,
                    });
                }
            }
        }
        Arrangement::new(floor, walls, false)
    }

    /// Something on loan, for the so many-th place among what is on loan in its room.
    pub(crate) fn lent(&self, stored: StoredItem, place: u16, now: i64) -> Option<Item> {
        let (mut item, _) = self.item(stored, &mut HashMap::new(), now)?;
        item.id = ItemId::on_loan(item.id.get(), place);
        Some(item)
    }

    /// A copy, and where it is. A room's worth of them shares the names of their owners.
    fn item(
        &self,
        stored: StoredItem,
        names: &mut HashMap<i32, Arc<str>>,
        now: i64,
    ) -> Option<(Item, Place)> {
        let Some(article) = self.article(stored.article) else {
            tracing::debug!(
                item = stored.id,
                article = stored.article,
                "is a copy of nothing"
            );
            return None;
        };
        // What is on loan is nobody's.
        let (owner, owner_name) = if stored.borrower.is_some() {
            (LENDER.0, LENDER.1.to_owned())
        } else {
            (stored.owner, stored.owner_name)
        };
        let name = names.entry(owner).or_insert_with(|| owner_name.into());
        let is_seed = article.definition.kind.shown == Shown::Details(Details::Rarity);
        let state = if is_seed && rarity(&stored.state).is_none() {
            // It is never written down, and so has to be the same whenever anybody asks.
            seeded(&article.definition.name, luck(stored.id))
        } else if stored.state.is_empty() {
            "0".to_owned()
        } else {
            article.definition.kind.begins_in(stored.state)
        };
        let is_colourable = article.definition.kind.shown == Shown::Details(Details::Colour);
        let (state, colour) = if is_colourable {
            let (state, colour) = coloured(&state);
            (state.to_owned(), colour)
        } else {
            (state, None)
        };
        let item = Item {
            id: ItemId::new(stored.id),
            definition: Arc::clone(&article.definition),
            borrower: stored.borrower,
            owner: Owner {
                id: owner,
                name: Arc::clone(name),
            },
            state,
            colour,
            video: None,
            growth: None,
            chest: self.chest(stored.id, article, stored.chest).map(Arc::new),
            scores: (article.definition.kind.nature == Nature::HighScores).then(|| {
                let sort = highscore::Sort::named(&article.definition.name);
                Arc::new(HighScores::new(sort, *stored.scores.unwrap_or_default()))
            }),
            limited: stored.limited,
            rented_for: stored.rented_until.map_or(-1, |until| {
                i32::try_from(until.saturating_sub(now).max(0)).unwrap_or(i32::MAX)
            }),
            allows_underpass: stored.allows_underpass,
            stage: polaris_game::furniture::Stage::default(),
            leads_to: stored.leads_to.map(ItemId::new),
            crest: stored.crest.filter(|_| article.is_of_a_guild),
            window: window_of(article.definition.kind.nature, &stored.setup).map(Arc::new),
        };
        Some((item, stored.place))
    }
}
