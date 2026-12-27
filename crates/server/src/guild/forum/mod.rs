//! The forum of a group: what those who may have written there, and who may.

pub mod affairs;
pub mod packet;
pub mod records;
pub(crate) mod table;

use super::{Guild, Tie};

/// How many forums and threads a client is told of at once.
pub const PER_PAGE: i32 = 20;
/// How many forums are listed at most, but for those somebody is in the groups of.
pub const MOST_LISTED: i32 = 100;
/// For how long a thread or a visit makes a forum one to be listed, in seconds.
pub const RECENT: i64 = 7 * 24 * 60 * 60;

/// Who may do something in a forum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reach {
    /// Everybody.
    #[default]
    Everyone,
    /// Those who are in the group.
    Members,
    /// Those who run it.
    Admins,
    /// Whose it is.
    Owner,
}

impl Reach {
    /// The one with this number, if there is one.
    #[must_use]
    pub const fn numbered(number: i32) -> Option<Self> {
        match number {
            0 => Some(Self::Everyone),
            1 => Some(Self::Members),
            2 => Some(Self::Admins),
            3 => Some(Self::Owner),
            _ => None,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Everyone => 0,
            Self::Members => 1,
            Self::Admins => 2,
            Self::Owner => 3,
        }
    }

    /// What it is called in the database.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Everyone => "EVERYONE",
            Self::Members => "MEMBERS",
            Self::Admins => "ADMINS",
            Self::Owner => "OWNER",
        }
    }

    /// The one that is called this in the database, if there is one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let all = [Self::Everyone, Self::Members, Self::Admins, Self::Owner];
        all.into_iter().find(|reach| reach.name() == name)
    }
}

/// Who may do what in the forum of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rules {
    /// Who may read it.
    pub read: Reach,
    /// Who may answer.
    pub post: Reach,
    /// Who may start a thread.
    pub start: Reach,
    /// Who may hide what others have written, and pin and lock threads.
    pub moderate: Reach,
}

impl Rules {
    /// The rules with these numbers, in the order in which a client has them. There are none that let
    /// only the owner read, or anybody but those who run the group moderate.
    #[must_use]
    pub fn numbered([read, post, start, moderate]: [i32; 4]) -> Option<Self> {
        let read = Reach::numbered(read).filter(|&reach| reach != Reach::Owner)?;
        let moderate = Reach::numbered(moderate)
            .filter(|reach| matches!(reach, Reach::Admins | Reach::Owner))?;
        Some(Self {
            read,
            post: Reach::numbered(post)?,
            start: Reach::numbered(start)?,
            moderate,
        })
    }
}

/// How a thread or a post is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Condition {
    /// As it was written.
    #[default]
    Open,
    /// Shown once more after it was hidden.
    Restored,
    /// Hidden by somebody who runs the group.
    Hidden,
    /// Hidden by staff.
    HiddenByStaff,
}

impl Condition {
    /// The one with this number. The emulator takes those it does not know for restored.
    #[must_use]
    pub const fn numbered(number: i32) -> Self {
        match number {
            0 => Self::Open,
            10 => Self::Hidden,
            20 => Self::HiddenByStaff,
            _ => Self::Restored,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Open => 0,
            Self::Restored => 1,
            Self::Hidden => 10,
            Self::HiddenByStaff => 20,
        }
    }

    /// The one somebody wants something to be in, if anybody can want that.
    #[must_use]
    pub const fn wanted(number: i32) -> Option<Self> {
        match number {
            1 | 10 | 20 => Some(Self::numbered(number)),
            _ => None,
        }
    }
}

/// Somebody with what they are to a group and its forum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reader {
    /// Who.
    pub user: i32,
    /// Whether they are staff, who may do everything in every forum.
    pub is_staff: bool,
    /// Whether the group is theirs.
    pub is_owner: bool,
    /// What they are to it. Whoever may not come back is nothing.
    pub tie: Option<Tie>,
}

impl Reader {
    /// Whether they run the group with its owner, or are that.
    #[must_use]
    pub fn runs(self) -> bool {
        self.is_owner || self.tie == Some(Tie::Admin)
    }

    /// Whether they are in the group. Whoever has only asked to be is not.
    #[must_use]
    pub fn is_in(self) -> bool {
        self.tie.is_some_and(|tie| tie.rank().is_some())
    }

    /// Whether they are among those who may.
    #[must_use]
    pub fn is_within(self, reach: Reach) -> bool {
        self.is_staff
            || match reach {
                Reach::Everyone => true,
                Reach::Members => self.is_in(),
                Reach::Admins => self.tie.is_some_and(Tie::runs),
                Reach::Owner => self.is_owner,
            }
    }

    /// Whether they may read the forum of a group.
    #[must_use]
    pub fn may_read(self, guild: &Guild) -> bool {
        self.is_owner || self.is_within(guild.rules.read)
    }

    /// Whether they may hide what others have written.
    #[must_use]
    pub fn may_moderate(self, guild: &Guild) -> bool {
        self.is_staff || self.is_owner || (self.runs() && guild.rules.moderate != Reach::Owner)
    }

    /// Whether they see something that is like this.
    #[must_use]
    pub fn sees(self, condition: Condition) -> bool {
        match condition {
            Condition::Open | Condition::Restored => true,
            Condition::Hidden => self.is_staff || self.runs(),
            Condition::HiddenByStaff => self.is_staff,
        }
    }
}

/// The last that was written somewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Last {
    /// Its number.
    pub id: i32,
    /// Who has written it.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// A thread in a forum.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Thread {
    /// Its number.
    pub id: i32,
    /// The group in whose forum it is.
    pub guild: i32,
    /// Who has started it, and what they are called.
    pub opener: (i32, String),
    /// What it is about.
    pub subject: String,
    /// When it was started, in seconds since 1970.
    pub started: i64,
    /// When something was written in it last, likewise.
    pub updated: i64,
    /// How it is.
    pub condition: Condition,
    /// Whether it stays above the others.
    pub is_pinned: bool,
    /// Whether nobody may answer but those who moderate.
    pub is_locked: bool,
    /// Who has moderated it, and what they are called.
    pub admin: (i32, String),
    /// How much is written in it.
    pub posts: i32,
    /// How much of that whoever looks has not seen.
    pub unread: i32,
    /// The last of it.
    pub last: Option<Last>,
}

/// Something written in a thread.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Post {
    /// Its number.
    pub id: i32,
    /// How many there are before it.
    pub place: i32,
    /// Who has written it.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// How much they have written in all forums.
    pub written: i32,
    /// When, in seconds since 1970.
    pub at: i64,
    /// What.
    pub text: String,
    /// How it is.
    pub condition: Condition,
    /// Who has moderated it, and what they are called.
    pub admin: (i32, String),
}

/// How much there is in a forum.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Totals {
    /// How many threads.
    pub threads: i32,
    /// How many posts in them.
    pub posts: i32,
    /// How many of those whoever looks has not seen.
    pub unread: i32,
    /// The last of them.
    pub last: Option<Last>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn reader(is_staff: bool, is_owner: bool, tie: Option<Tie>) -> Reader {
        Reader {
            user: 1,
            is_staff,
            is_owner,
            tie,
        }
    }

    #[test]
    fn what_is_hidden_is_seen_by_those_who_may() {
        let staff = reader(true, false, None);
        let admin = reader(false, false, Some(Tie::Admin));
        let member = reader(false, false, Some(Tie::Member));
        let seen = |condition| [staff, admin, member].map(|reader| reader.sees(condition));
        assert_eq!(seen(Condition::Open), [true, true, true]);
        assert_eq!(seen(Condition::Restored), [true, true, true]);
        assert_eq!(seen(Condition::Hidden), [true, true, false]);
        assert_eq!(seen(Condition::HiddenByStaff), [true, false, false]);
    }

    #[test]
    fn whoever_only_asked_to_be_in_a_group_is_no_member() {
        let asking = reader(false, false, Some(Tie::Asking));
        assert!(asking.is_within(Reach::Everyone));
        assert!(!asking.is_within(Reach::Members));
        assert!(!reader(false, false, Some(Tie::Admin)).is_within(Reach::Owner));
    }

    #[test]
    fn not_every_rule_can_be_made() {
        assert!(Rules::numbered([2, 3, 0, 3]).is_some());
        assert_eq!(Rules::numbered([3, 0, 0, 2]), None);
        assert_eq!(Rules::numbered([0, 0, 0, 1]), None);
        assert_eq!(Rules::numbered([0, 4, 0, 2]), None);
    }
}
