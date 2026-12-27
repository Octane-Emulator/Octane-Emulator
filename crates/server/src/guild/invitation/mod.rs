//! Asking others to join a group, and the window with all groups there are.

pub mod affairs;
pub mod packet;
pub mod records;
pub(crate) mod table;
mod throttle;

use std::cmp::Ordering;

use super::{Guild, Tie};
use crate::chat::shorten;

pub use throttle::Throttle;

/// How many groups the window is told of at once.
pub const PER_CHUNK: i32 = 100;
/// How long what somebody looks for there may be, as a client counts.
const LONGEST_QUERY: usize = 30;
/// For how long whoever has joined a group makes it popular, in seconds.
const TREND: i64 = 7 * 24 * 60 * 60;

/// Somebody has been asked to join a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    /// Its number.
    pub id: i32,
    /// The group.
    pub guild: i32,
    /// Who has been asked.
    pub user: i32,
    /// Who has asked them, or 0 when it was wired.
    pub inviter: i32,
    /// What that one is called, or nothing.
    pub inviter_name: String,
    /// The room they were asked in, or 0.
    pub room: i32,
    /// Since when, in seconds since 1970.
    pub since: i64,
}

/// Somebody who has been asked to join a group, for those who run it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invited {
    /// That they were.
    pub invitation: Invitation,
    /// What they are called.
    pub name: String,
    /// What they look like.
    pub figure: String,
}

/// An invitation that is no more, which whoever was asked is to hear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Withdrawn {
    /// Its number.
    pub id: i32,
    /// The group.
    pub guild: i32,
    /// Who had been asked.
    pub user: i32,
    /// How many others they still have.
    pub left: i32,
}

/// What came of something about invitations. Clients know each by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It is done.
    Done,
    /// There is no such invitation any more, or whoever was meant is gone.
    InvitationGone,
    /// There is no such group any more, or they may not come back to it.
    GroupGone,
    /// They may not.
    NotAllowed,
    /// There are too many in the group.
    GroupFull,
    /// Whoever would join is in too many.
    InTooMany,
    /// It makes no sense.
    Nonsense,
    /// Something went wrong.
    TryAgain,
    /// They are in it.
    IsIn,
    /// It is not the group of the room they are in.
    NotHere,
    /// Whoever was asked does not want to be.
    NotWanted,
    /// They have been asked.
    WasAsked,
    /// Only friends can be asked.
    NoFriend,
    /// Too many have been asked of late.
    TooMany,
    /// One of the two has blocked the other.
    Blocked,
    /// Only the owner may.
    OwnerOnly,
}

impl Outcome {
    /// The number by which clients know it.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Done => 0,
            Self::InvitationGone => 1,
            Self::GroupGone => 2,
            Self::NotAllowed => 3,
            Self::GroupFull => 4,
            Self::InTooMany => 5,
            Self::Nonsense => 7,
            Self::TryAgain => 8,
            Self::IsIn => 9,
            Self::NotHere => 10,
            Self::NotWanted => 11,
            Self::WasAsked => 12,
            Self::NoFriend => 13,
            Self::TooMany => 14,
            Self::Blocked => 15,
            Self::OwnerOnly => 16,
        }
    }
}

/// Who may ask somebody to join a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Openness {
    /// All of their friends.
    #[default]
    Friends,
    /// Friends they have said something about, such as that they love them.
    Close,
    /// Nobody.
    Nobody,
}

impl Openness {
    /// The one with this number, if there is one.
    #[must_use]
    pub const fn numbered(number: i32) -> Option<Self> {
        match number {
            0 => Some(Self::Friends),
            1 => Some(Self::Close),
            2 => Some(Self::Nobody),
            _ => None,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Friends => 0,
            Self::Close => 1,
            Self::Nobody => 2,
        }
    }
}

/// Which groups somebody wants to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    /// Those they are in.
    All,
    /// Those that are theirs.
    Owned,
    /// Those they run with somebody.
    Run,
    /// Those they have been asked to join.
    Invitations,
    /// Those that most have joined of late.
    Trending,
    /// The newest.
    Newest,
}

impl Shelf {
    /// The one with this number, if there is one.
    #[must_use]
    pub const fn numbered(number: i32) -> Option<Self> {
        match number {
            0 => Some(Self::All),
            1 => Some(Self::Owned),
            2 => Some(Self::Run),
            3 => Some(Self::Invitations),
            4 => Some(Self::Trending),
            5 => Some(Self::Newest),
            _ => None,
        }
    }
}

/// What somebody wants to see in the window with groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// The number the client gave to its question.
    pub request: i32,
    /// Which groups, by its number.
    pub shelf: i32,
    /// Which hundred of them.
    pub chunk: i32,
    /// What is to be in their names.
    pub query: String,
    /// In which order, for those that somebody is in.
    pub order: i32,
}

impl Search {
    /// Leaves of what somebody looks for what there may be of it.
    #[must_use]
    pub fn trimmed(mut self) -> Self {
        let query = self.query.trim_matches(|letter: char| letter <= ' ');
        self.query = shorten(query, LONGEST_QUERY).to_owned();
        self
    }

    fn matches(&self, guild: &Guild) -> bool {
        self.query.is_empty()
            || guild
                .name
                .to_lowercase()
                .contains(&self.query.to_lowercase())
    }
}

/// What a group in the window has besides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extra {
    /// Nothing.
    None,
    /// That they were asked to join it.
    Invitation(Invitation),
    /// How many have joined it of late.
    Joined(i32),
    /// When it was made.
    Made(i64),
}

/// A group in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The group.
    pub guild: Guild,
    /// What whoever looks is to it.
    pub tie: Option<Tie>,
    /// What it has besides.
    pub extra: Extra,
}

/// Some of the groups somebody wanted to see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What they wanted.
    pub search: Search,
    /// Whether they get it.
    pub outcome: Outcome,
    /// How many there are in all.
    pub count: i32,
    /// These.
    pub rows: Vec<Row>,
}

/// Puts the groups somebody is in the way they want them, with since when they are in each. Without a
/// wish, and where two are alike, they stay as they are.
fn sort(rows: &mut [(Guild, i64)], order: i32) {
    let by_name = |a: &(Guild, i64), b: &(Guild, i64)| compare(&a.0.name, &b.0.name);
    match order {
        0 => rows.sort_by(by_name),
        1 => rows.sort_by(|a, b| by_name(b, a)),
        2 => rows.sort_by_key(|row| row.1),
        3 => rows.sort_by_key(|row| std::cmp::Reverse(row.1)),
        4 => rows.sort_by_key(|row| std::cmp::Reverse(row.0.members)),
        5 => rows.sort_by_key(|row| row.0.members),
        _ => {}
    }
}

/// Compares two names as if there were no large letters.
fn compare(first: &str, second: &str) -> Ordering {
    let plain = |name: &str| -> Vec<char> {
        name.chars()
            .map(|letter| {
                let large = letter.to_uppercase().next().unwrap_or(letter);
                large.to_lowercase().next().unwrap_or(large)
            })
            .collect()
    };
    plain(first).cmp(&plain(second))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_order(order: i32) -> Vec<i32> {
        let mut rows: Vec<(Guild, i64)> = [("b", 5, 30), ("A", 5, 20), ("C", 9, 10), ("a", 1, 40)]
            .into_iter()
            .zip(1..)
            .map(|((name, members, since), id)| {
                let guild = Guild {
                    id,
                    name: name.to_owned(),
                    members,
                    ..Guild::default()
                };
                (guild, since)
            })
            .collect();
        sort(&mut rows, order);
        rows.into_iter().map(|(guild, _)| guild.id).collect()
    }

    #[test]
    fn groups_go_in_the_order_somebody_wants() {
        assert_eq!(in_order(-1), [1, 2, 3, 4]);
        assert_eq!(in_order(0), [2, 4, 1, 3]);
        assert_eq!(in_order(1), [3, 1, 2, 4]);
        assert_eq!(in_order(2), [3, 2, 1, 4]);
        assert_eq!(in_order(3), [4, 1, 2, 3]);
        assert_eq!(in_order(4), [3, 1, 2, 4]);
        assert_eq!(in_order(5), [4, 1, 2, 3]);
    }

    #[test]
    fn what_somebody_looks_for_is_cut_to_what_fits() {
        let search = |query: &str| {
            let search = Search {
                request: 1,
                shelf: 0,
                chunk: 0,
                query: query.to_owned(),
                order: -1,
            };
            search.trimmed().query
        };
        assert_eq!(search("  a b\n"), "a b");
        assert_eq!(search(&"x".repeat(40)), "x".repeat(30));
    }
}
