//! The lists that older clients ask for, one at a time. Newer ones open a tab instead, see [`browse`](super::browse()).

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::browse::{Shelf, busiest, is_listed};
use super::personal::cut;
use super::search::{is_same, trim};
use super::{Directory, Listing};

/// How much of what is typed is looked at.
const TEXT_LENGTH: usize = 64;
/// How many rooms a name finds at hand before those that are not are looked at as well.
const ENOUGH: usize = 25;
/// How many visits are listed.
const VISITS: usize = 25;

/// A list somebody asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Older {
    /// Rooms at hand, those with most people in them first.
    Popular,
    /// The same, those most people like first.
    BestLiked,
    /// Their own.
    Own,
    /// Those their friends are in, once for each friend.
    FriendsHere,
    /// Those of their friends.
    FriendsOwn,
    /// Those of their group, of which the emulator never has any.
    OfGroup,
    /// Those they have rights in.
    WithRights,
    /// Those they like best.
    Favourites,
    /// Those they have been to of late.
    Visited,
    /// What a text finds: `owner:`, `tag:` and `group:` look for one thing only, and anything else is part of a name.
    Named(String),
    /// What the hotel lists itself, and where something is on.
    Official,
    /// What rooms can be found by.
    Tags,
}

/// What only the hotel knows of where people are.
#[derive(Debug, Clone, Default)]
pub struct Around {
    /// The room of each friend who is to be seen.
    pub rooms: Vec<i32>,
    /// Those friends.
    pub friends: Vec<i32>,
    /// Whoever is in and called what somebody looks for.
    pub owner: Option<i32>,
}

/// What there is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    /// Rooms.
    Rooms(Vec<Listing>),
    /// The headings of the hotel with their rooms, and the rooms where something is on.
    Official(Vec<(String, Vec<Listing>)>, Vec<Listing>),
    /// Words.
    Tags(Vec<String>),
}

/// A text as it is looked for.
#[must_use]
pub fn typed(text: &str) -> &str {
    cut(trim(text), TEXT_LENGTH)
}

/// Whose rooms a text asks for, if it does.
#[must_use]
pub fn owner_in(text: &str) -> Option<&str> {
    typed(text).strip_prefix("owner:").map(typed)
}

/// Looks up a list. Hidden rooms are only among those that somebody has to do with themselves, unless they see all there
/// are.
///
/// # Errors
///
/// Whatever fetching rooms fails with.
pub fn list<E>(
    what: &Older,
    (around, sees_hidden): (&Around, bool),
    directory: &Directory,
    mut fetch: impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Listed, E> {
    let mut fetch_listed = |shelf| {
        let mut rooms = fetch(shelf)?;
        rooms.retain(|room| sees_hidden || is_listed(room));
        Ok(rooms)
    };
    let mut rooms = match what {
        Older::Official => return official(directory, &mut fetch_listed),
        Older::Tags => return Ok(Listed::Tags(tags(&fetch_listed(Shelf::AtHand)?))),
        Older::Named(text) => {
            let mut rooms = find(typed(text), around.owner, &mut fetch)?;
            rooms.retain(|room| sees_hidden || is_listed(room));
            return Ok(Listed::Rooms(rooms));
        }
        Older::OfGroup => Vec::new(),
        Older::Popular | Older::BestLiked => fetch_listed(Shelf::AtHand)?,
        Older::Own => fetch(Shelf::Own)?,
        Older::FriendsHere => {
            let there = by_number(fetch_listed(Shelf::These(around.rooms.clone()))?);
            let there = around.rooms.iter().filter_map(|room| there.get(room));
            there.cloned().collect()
        }
        Older::FriendsOwn => fetch_listed(Shelf::OfPeople(around.friends.clone()))?,
        Older::WithRights => fetch(Shelf::WithRights)?,
        Older::Favourites => fetch(Shelf::Favourites)?,
        Older::Visited => fetch(Shelf::Visited(VISITS))?,
    };
    match what {
        Older::BestLiked => rooms.sort_by_key(|room| (Reverse(room.score), room.id)),
        Older::Own => rooms.sort_by_key(|room| Reverse(room.id)),
        Older::WithRights | Older::Favourites => {}
        _ => rooms.sort_by_key(busiest),
    }
    Ok(Listed::Rooms(rooms))
}

fn by_number(rooms: Vec<Listing>) -> BTreeMap<i32, Listing> {
    rooms.into_iter().map(|room| (room.id, room)).collect()
}

fn find<E>(
    text: &str,
    owner: Option<i32>,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Vec<Listing>, E> {
    if let Some(name) = text.strip_prefix("owner:") {
        let shelf = owner.map_or_else(
            || Shelf::NewestOf(typed(name).to_owned()),
            |owner| Shelf::OfPeople(vec![owner]),
        );
        let mut rooms = fetch(shelf)?;
        rooms.sort_by_key(|room| Reverse(room.id));
        return Ok(rooms);
    }
    if let Some(tag) = text.strip_prefix("tag:") {
        let tag = without_hash(typed(tag));
        let mut rooms = fetch(Shelf::AtHand)?;
        rooms.retain(|room| all_tags(room).any(|other| is_same(without_hash(other), tag)));
        rooms.sort_by_key(busiest);
        return Ok(rooms);
    }
    let (text, of_groups) = text
        .strip_prefix("group:")
        .map_or((text, false), |text| (typed(text), true));
    let part = text.to_lowercase();
    let mut rooms = fetch(Shelf::AtHand)?;
    rooms.retain(|room| {
        (!of_groups || room.group.is_some()) && room.name.to_lowercase().contains(&part)
    });
    if rooms.len() < ENOUGH {
        let more = fetch(Shelf::Newest {
            text: text.to_owned(),
            of_groups,
        })?;
        let mut known = by_number(rooms);
        for room in more {
            known.entry(room.id).or_insert(room);
        }
        rooms = known.into_values().collect();
    }
    rooms.sort_by_key(busiest);
    Ok(rooms)
}

fn without_hash(tag: &str) -> &str {
    tag.strip_prefix('#').unwrap_or(tag)
}

/// What a room can be found by. One without any can be found by nothing at all, as in the reference implementation.
fn all_tags(room: &Listing) -> impl Iterator<Item = &str> {
    let nothing = room.tags.is_empty().then_some("");
    room.tags.iter().map(String::as_str).chain(nothing)
}

fn tags(rooms: &[Listing]) -> Vec<String> {
    let mut tags: Vec<String> = rooms.iter().flat_map(all_tags).map(str::to_owned).collect();
    tags.sort_by(|one, other| one.encode_utf16().cmp(other.encode_utf16()));
    tags.dedup();
    tags
}

fn official<E>(
    directory: &Directory,
    fetch: &mut impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Listed, E> {
    let mut wanted: Vec<i32> = directory
        .publics
        .iter()
        .flat_map(|p| p.rooms.clone())
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    let rooms = by_number(fetch(Shelf::These(wanted))?);
    let mut headings: Vec<_> = directory.publics.iter().collect();
    headings.sort_by_key(|heading| heading.order);
    let headings = headings.into_iter().filter_map(|heading| {
        let rooms = heading.rooms.iter().filter_map(|id| rooms.get(id).cloned());
        let rooms: Vec<Listing> = rooms.collect();
        (!rooms.is_empty()).then(|| (heading.name.clone(), rooms))
    });
    let headings = headings.collect();
    let mut events = fetch(Shelf::WithEvents)?;
    events.sort_by_key(|room| room.id);
    Ok(Listed::Official(headings, events))
}

/// The room somebody means by a number or by the whole of a name.
///
/// # Errors
///
/// Whatever fetching rooms fails with.
pub fn meant<E>(
    text: &str,
    mut fetch: impl FnMut(Shelf) -> Result<Vec<Listing>, E>,
) -> Result<Option<i32>, E> {
    let text = typed(text);
    if text.is_empty() {
        return Ok(None);
    }
    if let Some(room) = text.parse().ok().filter(|&room| room > 0) {
        return Ok(Some(room));
    }
    let at_hand = fetch(Shelf::AtHand)?;
    let named = at_hand
        .iter()
        .filter(|room| is_listed(room) && is_same(&room.name, text))
        .map(|room| room.id)
        .min();
    if named.is_some() {
        return Ok(named);
    }
    let found = fetch(Shelf::Called(text.to_owned()))?;
    Ok(found.first().map(|room| room.id))
}
