//! What a tab of the navigator shows, and what a text finds in it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use super::personal::cut;
use super::{Category, Directory, ListMode, Listing, NavigatorCare, Personal, Search};
use crate::room::Access;

/// How many rooms a text finds at most.
pub const MOST_FOUND: usize = 100;

/// How long the name of a tab may be, and how much of what is typed is looked at.
const VIEW_LENGTH: usize = 128;
const TEXT_LENGTH: usize = 64;
/// How many of the rooms somebody has been to are listed.
const VISITS: usize = 10;

/// Some rooms, to be fetched from wherever they are. In what order they come does not matter, except for
/// [`Shelf::Found`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shelf {
    /// Those at hand: the hotel's own, those with people in them, those with something on, and those
    /// whose owners are in.
    AtHand,
    /// Those among them with people in them.
    Crowded,
    /// Those among them that are the hotel's own.
    Public,
    /// Those among them with something on.
    WithEvents,
    /// The rooms of whoever asks.
    Own,
    /// Those they like best. Not those that are hidden from them.
    Favourites,
    /// Those of others that they have been to of late, up to so many.
    Visited(usize),
    /// Those of the groups they are in.
    OfGroups,
    /// Those they have rights in.
    WithRights,
    /// Those their friends are in, if they have rights there.
    WithFriends,
    /// Those that most people like.
    BestLiked {
        /// Whether hidden ones are among them.
        with_hidden: bool,
    },
    /// These.
    These(Vec<i32>),
    /// Those of these people.
    OfPeople(Vec<i32>),
    /// The newest of whoever is called this.
    NewestOf(String),
    /// The newest that have this anywhere in their names, those of groups or all of them.
    Newest {
        /// The part of a name.
        text: String,
        /// Whether only those that belong to a group count.
        of_groups: bool,
    },
    /// The first that is called this and is not hidden.
    Called(String),
    /// What a text finds among all there are, in the order it is to be shown in.
    Found {
        /// The text.
        search: Search,
        /// Whether to find hidden ones too.
        with_hidden: bool,
        /// The category to stay in.
        category: Option<i32>,
        /// How many at most.
        limit: usize,
    },
}

/// What the button beside a block does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum More {
    /// There is none.
    None,
    /// Shows more.
    More,
    /// Goes back.
    Back,
}

/// Some rooms under a heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// What the client knows it by.
    pub code: String,
    /// What is written above it, if that is for the hotel to say.
    pub caption: String,
    /// What the button beside it does.
    pub more: More,
    /// Whether it is folded up.
    pub is_closed: bool,
    /// How it is drawn.
    pub mode: ListMode,
    /// The rooms.
    pub rooms: Vec<Listing>,
}

/// What a client is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Results {
    /// The tab.
    pub view: String,
    /// What was typed.
    pub text: String,
    /// What there is.
    pub blocks: Vec<Block>,
}

/// Whoever looks for a room.
#[derive(Debug, Clone)]
pub struct Browser {
    /// Their rank.
    pub rank: i32,
    /// Whether hidden rooms are shown to them.
    pub sees_hidden: bool,
    /// How they have their navigator.
    pub personal: Personal,
}

/// A block that is not finished: where it stands, and whether hidden rooms stay in it.
struct Draft {
    block: Block,
    order: i32,
    keeps_hidden: bool,
}

impl Draft {
    /// Its block, without the rooms that are hidden from whoever looks.
    fn shown(mut self) -> Block {
        if !self.keeps_hidden {
            self.block.rooms.retain(is_listed);
        }
        self.block
    }
}

/// What somebody sees who opens a tab, or types something in it. `None` is no answer at all, which a tab
/// gets that there is not.
///
/// # Errors
///
/// Whatever fetching rooms fails with.
pub fn browse<E>(
    browser: &Browser,
    directory: &Directory,
    care: &NavigatorCare,
    view: &str,
    text: &str,
    mut fetch: impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Option<Results>, E> {
    if view.encode_utf16().count() > VIEW_LENGTH {
        return Ok(None);
    }
    let text = cut(text, TEXT_LENGTH);
    // "Show more" beside what a text has found asks for the block it was in.
    let wants_all = view == "query";
    let view = match view {
        "query" | "groups" => "hotel_view",
        view => view,
    };
    let category = directory.meant(view, browser.rank);

    let tab = match view {
        "official_view" => Some(official(browser, directory, &mut fetch)?),
        "hotel_view" => None,
        "roomads_view" => Some(events(browser, &mut fetch)?),
        "myworld_view" => Some(own(browser, &mut fetch)?),
        "favorites" => Some(favourites(browser, &mut fetch)?),
        view => single(browser, care, view, &mut fetch)?,
    };

    let blocks = match (tab, category) {
        (Some(tab), _) if text.is_empty() => finish(tab),
        (Some(tab), _) => {
            let rooms = tab.into_iter().flat_map(|draft| draft.shown().rooms);
            find_among(rooms, text)
        }
        (None, _) if !text.is_empty() => {
            find_anywhere(browser, care, category, text, wants_all, &mut fetch)?
        }
        (None, Some(category)) => open_category(browser, category, view, &mut fetch)?,
        (None, None) if view == "hotel_view" => {
            finish(hotel(browser, directory, care, &mut fetch)?)
        }
        (None, None) => return Ok(None),
    };
    Ok(Some(Results {
        view: view.to_owned(),
        text: text.to_owned(),
        blocks,
    }))
}

/// Puts blocks in their order, and the rooms in each: those with most people in them first.
fn finish(mut drafts: Vec<Draft>) -> Vec<Block> {
    drafts.sort_by_key(|draft| draft.order);
    drafts
        .into_iter()
        .map(|draft| {
            let mut block = draft.shown();
            block.rooms.sort_by_key(busiest);
            block
        })
        .collect()
}

/// Whether a room is listed for everybody.
pub(super) fn is_listed(room: &Listing) -> bool {
    room.access != Access::Invisible
}

pub(crate) const fn busiest(room: &Listing) -> (Reverse<i32>, i32) {
    (Reverse(room.people), room.id)
}

/// The busiest of some rooms.
pub(super) fn top(mut rooms: Vec<Listing>, count: usize) -> Vec<Listing> {
    rooms.sort_by_key(busiest);
    rooms.truncate(count);
    rooms
}

impl Browser {
    /// A block that has no heading of the hotel's, and goes by one name throughout.
    fn block(&self, code: &str, mode: ListMode, rooms: Vec<Listing>) -> Block {
        Block {
            code: code.to_owned(),
            caption: String::new(),
            more: More::None,
            is_closed: self.personal.is_closed(code),
            mode: self.personal.mode(code, mode),
            rooms,
        }
    }
}

/// The hotel's own rooms, and then whatever it lists besides.
fn official<E>(
    browser: &Browser,
    directory: &Directory,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Draft>, E> {
    let rooms = fetch(Shelf::Public)?;
    let mut drafts = vec![Draft {
        block: browser.block("official-root", ListMode::Thumbnails, rooms),
        order: -1,
        keeps_hidden: browser.sees_hidden,
    }];

    let mut wanted: Vec<i32> = directory
        .publics
        .iter()
        .flat_map(|c| c.rooms.clone())
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    if wanted.is_empty() {
        return Ok(drafts);
    }
    let rooms: BTreeMap<i32, Listing> = fetch(Shelf::These(wanted))?
        .into_iter()
        .map(|room| (room.id, room))
        .collect();
    for category in &directory.publics {
        let rooms: Vec<_> = category
            .rooms
            .iter()
            .filter_map(|id| rooms.get(id).cloned())
            .collect();
        if rooms.is_empty() {
            continue;
        }
        drafts.push(Draft {
            block: Block {
                code: String::new(),
                caption: category.name.clone(),
                ..browser.block(&category.name, category.mode, rooms)
            },
            order: category.order,
            keeps_hidden: browser.sees_hidden,
        });
    }
    Ok(drafts)
}

/// What is popular, and then what there is in each category.
fn hotel<E>(
    browser: &Browser,
    directory: &Directory,
    care: &NavigatorCare,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Draft>, E> {
    let mut at_hand = fetch(Shelf::AtHand)?;
    // Only so many are shown, and one that is hidden does not take the place of another.
    at_hand.retain(|room| browser.sees_hidden || is_listed(room));
    let mut drafts = vec![Draft {
        block: browser.block("popular", care.popular_mode, popular(at_hand.clone(), care)),
        order: -1,
        keeps_hidden: browser.sees_hidden,
    }];
    let mut sorted: BTreeMap<i32, Vec<Listing>> = BTreeMap::new();
    for room in at_hand.into_iter().filter(|room| !room.is_public) {
        sorted.entry(room.category).or_default().push(room);
    }
    for category in &directory.categories {
        // One that is for other ranks is shown like any other here, as in the reference implementation.
        let Some(rooms) = sorted.remove(&category.id) else {
            continue;
        };
        let rooms = top(rooms, care.per_category);
        if rooms.is_empty() {
            continue;
        }
        drafts.push(Draft {
            block: Block {
                code: category.caption.clone(),
                caption: category.caption.clone(),
                more: More::More,
                ..browser.block(&category.saved_as, ListMode::List, rooms)
            },
            order: category.order,
            keeps_hidden: browser.sees_hidden,
        });
    }
    Ok(drafts)
}

fn popular(mut rooms: Vec<Listing>, care: &NavigatorCare) -> Vec<Listing> {
    rooms.retain(|room| room.people > 0 && (care.popular_publics || !room.is_public));
    top(rooms, care.popular)
}

/// Where something is on.
fn events<E>(
    browser: &Browser,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Draft>, E> {
    let rooms = fetch(Shelf::WithEvents)?;
    Ok(vec![Draft {
        block: Block {
            // It folds up together with the hotel's own rooms.
            is_closed: browser.personal.is_closed("official-root"),
            ..browser.block("categories", ListMode::List, rooms)
        },
        order: 0,
        keeps_hidden: browser.sees_hidden,
    }])
}

/// The rooms somebody has something to do with. Those they do not have are left out, but for their own.
fn own<E>(
    browser: &Browser,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Draft>, E> {
    let mut drafts = Vec::new();
    for (order, code, shelf) in [
        (0, "my", Shelf::Own),
        (1, "favorites", Shelf::Favourites),
        (2, "history_freq", Shelf::Visited(VISITS)),
        (3, "my_groups", Shelf::OfGroups),
        (4, "with_friends", Shelf::WithFriends),
        (5, "with_rights", Shelf::WithRights),
    ] {
        let is_own = shelf == Shelf::Own;
        let rooms = fetch(shelf)?;
        if is_own || !rooms.is_empty() {
            drafts.push(Draft {
                block: browser.block(code, ListMode::List, rooms),
                order,
                keeps_hidden: true,
            });
        }
    }
    Ok(drafts)
}

fn favourites<E>(
    browser: &Browser,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Draft>, E> {
    let rooms = fetch(Shelf::Favourites)?;
    Ok(vec![Draft {
        block: Block {
            // It folds up together with what is popular.
            is_closed: browser.personal.is_closed("popular"),
            ..browser.block("favorites", ListMode::List, rooms)
        },
        order: 0,
        keeps_hidden: true,
    }])
}

/// One of the blocks by itself. What has nothing to do with whoever looks hides from them what it hides in its tab.
fn single<E>(
    browser: &Browser,
    care: &NavigatorCare,
    view: &str,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Option<Vec<Draft>>, E> {
    let shelf = match view {
        "my" => Shelf::Own,
        "history_freq" => Shelf::Visited(VISITS),
        "my_groups" => Shelf::OfGroups,
        "with_rights" => Shelf::WithRights,
        "official-root" => Shelf::Public,
        "popular" => Shelf::Crowded,
        "categories" => Shelf::WithEvents,
        "with_friends" => Shelf::WithFriends,
        "highest_score" => Shelf::BestLiked {
            with_hidden: browser.sees_hidden,
        },
        _ => return Ok(None),
    };
    let is_for_all = matches!(
        view,
        "official-root" | "popular" | "categories" | "highest_score"
    );
    let keeps_hidden = browser.sees_hidden || !is_for_all;
    let mut rooms = fetch(shelf)?;
    rooms.retain(|room| keeps_hidden || is_listed(room));
    if view == "popular" {
        rooms = popular(rooms, care);
    }
    Ok(Some(vec![Draft {
        block: browser.block(view, ListMode::List, rooms),
        order: 0,
        keeps_hidden,
    }]))
}

/// Everything in one category.
fn open_category<E>(
    browser: &Browser,
    category: &Category,
    view: &str,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Block>, E> {
    let mut rooms = fetch(Shelf::AtHand)?;
    rooms.retain(|room| room.category == category.id && !room.is_public);
    if rooms.is_empty() {
        return Ok(Vec::new());
    }
    Ok(finish(vec![Draft {
        block: Block {
            code: view.to_owned(),
            caption: category.caption.clone(),
            more: More::Back,
            is_closed: false,
            ..browser.block(&category.saved_as, ListMode::List, rooms)
        },
        order: 0,
        keeps_hidden: browser.sees_hidden,
    }]))
}

/// The block of what a text has found, in the order it was found in. None when that is nothing.
fn found(rooms: Vec<Listing>, more: More) -> Vec<Block> {
    if rooms.is_empty() {
        return Vec::new();
    }
    vec![Block {
        code: "query".to_owned(),
        caption: String::new(),
        more,
        is_closed: false,
        mode: ListMode::List,
        rooms,
    }]
}

fn find_among(rooms: impl Iterator<Item = Listing>, text: &str) -> Vec<Block> {
    let search = Search::parse(text);
    let mut seen = HashSet::new();
    let mut rooms: Vec<_> = rooms
        .filter(|room| search.finds(room) && seen.insert(room.id))
        .collect();
    rooms.sort_by_key(|room| (!search.names_owner(room), busiest(room)));
    rooms.truncate(MOST_FOUND);
    found(rooms, More::None)
}

fn find_anywhere<E>(
    browser: &Browser,
    care: &NavigatorCare,
    category: Option<&Category>,
    text: &str,
    wants_all: bool,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Block>, E> {
    let search = Search::parse(text);
    if search.text.is_empty() {
        return Ok(Vec::new());
    }
    let shown = if wants_all {
        MOST_FOUND
    } else {
        care.results.clamp(1, MOST_FOUND)
    };
    let mut rooms = fetch(Shelf::Found {
        search,
        with_hidden: browser.sees_hidden,
        category: category.map(|category| category.id),
        // One more than is shown tells whether there are more.
        limit: shown.saturating_add(1),
    })?;
    let more = match (wants_all, rooms.len() > shown) {
        (true, _) => More::Back,
        (false, true) => More::More,
        (false, false) => More::None,
    };
    rooms.truncate(shown);
    Ok(found(rooms, more))
}
