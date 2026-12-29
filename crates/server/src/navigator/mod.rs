//! The navigator: how people find a room to go to.
//!
//! - [`Directory`] is how the hotel sorts its rooms, and is read when it opens.
//! - [`Personal`] is how one user has their navigator.
//! - [`browse()`] decides what a tab shows and what a text finds. It says which rooms it needs by naming a
//!   [`Shelf`], so it knows nothing of the database.
//! - [`Search`] is how a text is read.

pub mod packet;

mod browse;
pub mod older;
mod personal;
mod search;
pub(crate) mod table;

pub(crate) use browse::busiest;
use browse::top;
pub use browse::{Block, Browser, MOST_FOUND, More, Results, Shelf, browse};
pub(crate) use personal::cut;
pub use personal::{MOST_SEARCHES, Personal, Saved, Shown, Window, trimmed};
pub(crate) use search::trim;
pub use search::{Field, Search, is_same};

use std::collections::HashMap;

use crate::room::Access;
use crate::room::estate::Plan;

/// A room as it is listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// Which room.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What its owner says of it.
    pub description: String,
    /// Whose it is.
    pub owner_id: i32,
    /// What they are called.
    pub owner_name: String,
    /// Whom it is open to.
    pub access: Access,
    /// How many people are in it.
    pub people: i32,
    /// How many fit in.
    pub max_users: i32,
    /// How many have liked it.
    pub score: i32,
    /// Which category it is in.
    pub category: i32,
    /// What it can be found by.
    pub tags: Vec<String>,
    /// Whether it is the hotel's own.
    pub is_public: bool,
    /// The group it belongs to.
    pub group: Option<ListedGroup>,
    /// What is on in it.
    pub event: Option<Event>,
}

/// The group of a room. One that is not there any more has no number and no name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListedGroup {
    /// Which group.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// The code of its badge.
    pub badge: String,
}

/// What is on in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// What it is called.
    pub title: String,
    /// What is said of it.
    pub description: String,
    /// When it ends, in seconds since 1970.
    pub until: i64,
}

/// How the rooms of a block are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListMode {
    /// As a list.
    #[default]
    List,
    /// With pictures.
    Thumbnails,
    /// With pictures, and there is no choosing.
    OnlyThumbnails,
}

impl ListMode {
    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::List => 0,
            Self::Thumbnails => 1,
            Self::OnlyThumbnails => 2,
        }
    }

    /// The one with this number, or a list.
    #[must_use]
    pub const fn from_number(number: i32) -> Self {
        match number {
            1 => Self::Thumbnails,
            2 => Self::OnlyThumbnails,
            _ => Self::List,
        }
    }
}

/// Something people put their rooms under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    /// Which.
    pub id: i32,
    /// The lowest rank that sees it.
    pub min_rank: i32,
    /// What it is called.
    pub caption: String,
    /// What it is called where it has to stay the same, whatever the hotel calls it.
    pub saved_as: String,
    /// How many people it is thought to hold.
    pub max_users: i32,
    /// Where it stands among the others.
    pub order: i32,
}

/// A heading that the hotel lists rooms of its choosing under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicCategory {
    /// Which.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// How its rooms are drawn.
    pub mode: ListMode,
    /// Where it stands among the others.
    pub order: i32,
    /// The rooms. One may be there twice: because it was put there, and because staff have picked it.
    pub rooms: Vec<i32>,
}

/// A room that is shown above the others, with a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lifted {
    /// Which room.
    pub room: i32,
    /// The part of the navigator it is for, or 0.
    pub area: i32,
    /// Where its picture is.
    pub image: String,
    /// What is written on it.
    pub caption: String,
}

/// Whoever looks for a room, and what only the hotel knows of where everybody is.
#[derive(Debug, Clone, Default)]
pub struct Seeker {
    /// Who.
    pub user: i32,
    /// Whether every room is as good as theirs.
    pub owns_any: bool,
    /// The room they are in, if they have rights there.
    pub at_home_in: Option<i32>,
    /// What time it is, in seconds since 1970.
    pub now: i64,
    /// How many people are in each room that has any.
    pub crowds: HashMap<i32, i32>,
    /// Which room each of the others is in. Only filled in when it is needed to find their friends.
    pub whereabouts: HashMap<i32, i32>,
}

/// How the hotel sorts its rooms.
#[derive(Debug, Clone, Default)]
pub struct Directory {
    /// What people put their rooms under, by number.
    pub categories: Vec<Category>,
    /// What the hotel lists its own choice under, by number.
    pub publics: Vec<PublicCategory>,
    /// What is shown above everything.
    pub lifted: Vec<Lifted>,
    /// The rooms staff have picked.
    pub picks: Vec<i32>,
    /// The floor plans there are for new rooms.
    pub plans: Vec<Plan>,
}

impl Directory {
    /// The same with what staff have picked listed under one of the hotel's headings, if there is one
    /// of this number.
    #[must_use]
    pub fn with_picks_under(mut self, heading: i32) -> Self {
        if let Some(heading) = self.publics.iter_mut().find(|public| public.id == heading) {
            heading.rooms.append(&mut self.picks);
        } else {
            tracing::warn!(
                heading,
                "there is nothing to list what staff have picked under"
            );
        }
        self
    }

    /// Lists a room under one of the hotel's headings, or no longer.
    pub(crate) fn pick(&mut self, heading: i32, room: i32, is_picked: bool) {
        if let Some(heading) = self.publics.iter_mut().find(|public| public.id == heading) {
            heading.rooms.retain(|&other| other != room);
            if is_picked {
                heading.rooms.push(room);
            }
        }
    }

    /// The categories somebody of this rank sees, in the order the client has them.
    #[must_use]
    pub fn categories_for(&self, rank: i32) -> Vec<&Category> {
        let mut seen: Vec<_> = self
            .categories
            .iter()
            .filter(|c| c.min_rank <= rank)
            .collect();
        seen.sort_by_key(|category| std::cmp::Reverse(category.id));
        seen
    }

    /// The category somebody of this rank means by a name, which is either of the two it has.
    fn meant(&self, name: &str, rank: i32) -> Option<&Category> {
        let is_named = |category: &Category| {
            is_same(name, &category.saved_as) || is_same(name, &category.caption)
        };
        self.categories
            .iter()
            .find(|category| !name.is_empty() && is_named(category) && category.min_rank <= rank)
    }

    /// What a client's name for a category is written down as.
    #[must_use]
    pub fn saved_as<'a>(&'a self, name: &'a str) -> &'a str {
        self.categories
            .iter()
            .find(|category| is_same(name, &category.caption))
            .map_or(name, |category| &category.saved_as)
    }
}

/// A kind of event, as the client offers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventCategory {
    /// Which.
    pub id: i32,
    /// What it is called.
    pub caption: String,
    /// Whether it is offered.
    pub is_visible: bool,
}

impl EventCategory {
    /// Reads a list: `1,Parties,true;2,Games,false`. What is none is left out.
    #[must_use]
    pub fn parse_all(list: &str) -> Vec<Self> {
        list.split(';')
            .filter_map(|event| {
                let parts: Vec<&str> = event.split(',').collect();
                let [id, caption, is_visible] = *parts.as_slice() else {
                    return None;
                };
                Some(Self {
                    id: id.parse().ok()?,
                    caption: caption.to_owned(),
                    is_visible: is_visible.eq_ignore_ascii_case("true"),
                })
            })
            .collect()
    }
}

/// What the hotel's settings say of its navigator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigatorCare {
    /// How many rooms are popular.
    pub popular: usize,
    /// Whether the hotel's own rooms can be.
    pub popular_publics: bool,
    /// How popular rooms are drawn.
    pub popular_mode: ListMode,
    /// How many rooms are shown of each category.
    pub per_category: usize,
    /// How many rooms a text finds before somebody asks for more.
    pub results: usize,
    /// What staff picks are listed under.
    pub staff_picks: i32,
    /// The kinds of events there are.
    pub events: Vec<EventCategory>,
    /// The room for people who are new, or 0.
    pub lobby: i32,
}
