//! Who may do what in a room: rights given and taken, and who shows out, bans and mutes whom.
//!
//! What is decided here needs neither a database nor a room that is open. What comes of it is the
//! hotel's business.

pub mod packet;

pub(crate) mod table;

use polaris_game::Rights;

use super::{GroupRank, Moderation, Standing};
use crate::account::Rank;
pub use packet::Named;

/// Whoever holds this is never shown out, banned from a room or muted in one.
pub(crate) const UNKICKABLE: &str = "acc_unkickable";
/// Whoever holds this shows people out and mutes them wherever they are.
pub(crate) const AMBASSADOR: &str = "acc_ambassador";
/// Whoever holds this mutes people wherever they are.
const MUTES_ANYWHERE: &str = "cmd_mute";

/// For how many minutes somebody may be muted in a room: a day.
const LONGEST_MUTE: i32 = 1_440;
/// The same for those who may mute people anywhere: three days.
const LONGEST_MUTE_BY_STAFF: i32 = 4_320;

const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;

/// For how long somebody is banned from a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sentence {
    /// An hour.
    Hour,
    /// A day.
    Day,
    /// Ten years, which is as good as for ever.
    ForGood,
}

impl Sentence {
    /// What a client calls it. `None` is none there is.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "RWUAM_BAN_USER_HOUR" => Some(Self::Hour),
            "RWUAM_BAN_USER_DAY" => Some(Self::Day),
            "RWUAM_BAN_USER_PERM" => Some(Self::ForGood),
            _ => None,
        }
    }

    /// When a ban ends that begins now, in seconds since 1970. The database cannot tell a time after
    /// January 2038.
    #[must_use]
    pub fn until(self, now: i64) -> i64 {
        let length = match self {
            Self::Hour => HOUR,
            Self::Day => DAY,
            Self::ForGood => 10 * 365 * DAY,
        };
        now.saturating_add(length).min(i64::from(i32::MAX))
    }
}

/// Somebody in a room, and what they may do in it.
#[derive(Debug, Clone, Copy)]
pub struct Party<'a> {
    /// What their rank lets them do.
    pub rank: &'a Rank,
    /// What they are to the room.
    pub standing: Standing,
    /// What they may do in the room, of all that together.
    pub rights: Rights,
}

/// Why somebody is not shown out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spared {
    /// Nobody shows them out, which whoever tries is told.
    Unkickable,
    /// It is not for whoever tries to do. They are not told.
    NotAllowed,
}

impl Party<'_> {
    /// Whether the room leaves something to them, given to whom it leaves it: 0 for the owner, 1 for
    /// those with rights, 2 for everybody, 4 for the admins of its group, and 5 for them and those
    /// with rights.
    fn is_trusted(self, to_whom: i32, with_everybody: bool) -> bool {
        let runs_group = matches!(
            self.standing.group,
            Some(GroupRank::Owner | GroupRank::Admin)
        );
        let has_rights = self.standing.has_rights;
        self.rights == Rights::Owner
            || match to_whom {
                1 => has_rights,
                // Of muting and banning nobody can say that it is for everybody.
                2 => with_everybody || has_rights || runs_group,
                4 => runs_group,
                5 => has_rights || runs_group,
                _ => false,
            }
    }

    /// Whether they may show somebody out of the room.
    ///
    /// # Errors
    ///
    /// [`Spared`] when they may not.
    pub fn may_kick(self, other: Party<'_>, moderation: Moderation) -> Result<(), Spared> {
        if other.rank.holds(UNKICKABLE) {
            return Err(Spared::Unkickable);
        }
        let may = self.is_trusted(moderation.kick, true) || self.rank.holds(AMBASSADOR);
        if other.rights == Rights::Owner || !may {
            return Err(Spared::NotAllowed);
        }
        Ok(())
    }

    /// Whether they may have somebody say nothing for this many minutes. Whoever has rights can always
    /// speak.
    #[must_use]
    pub fn may_mute(self, other: Party<'_>, moderation: Moderation, minutes: i32) -> bool {
        let is_staff = self.rank.holds(MUTES_ANYWHERE) || self.rank.holds(AMBASSADOR);
        let longest = if is_staff {
            LONGEST_MUTE_BY_STAFF
        } else {
            LONGEST_MUTE
        };
        (is_staff || self.is_trusted(moderation.mute, false))
            && (1..=longest).contains(&minutes)
            && !other.rank.holds(UNKICKABLE)
            && other.rights == Rights::None
    }

    /// Whether they may ban people from the room. Whom is another question: neither its owner nor
    /// whoever cannot be shown out either.
    #[must_use]
    pub fn may_ban(self, moderation: Moderation) -> bool {
        self.is_trusted(moderation.ban, false)
    }
}

#[cfg(test)]
mod tests {
    use super::Sentence;

    #[test]
    fn a_ban_ends_while_there_still_is_a_time_to_write_down() {
        assert_eq!(Sentence::Hour.until(1_000), 4_600);
        assert_eq!(Sentence::Day.until(1_000), 87_400);
        assert_eq!(Sentence::ForGood.until(1_000), 315_361_000);
        assert_eq!(
            Sentence::ForGood.until(1_900_000_000),
            i64::from(i32::MAX),
            "in ten years there is none"
        );
    }

    #[test]
    fn a_length_goes_by_its_exact_name() {
        assert_eq!(Sentence::parse("RWUAM_BAN_USER_DAY"), Some(Sentence::Day));
        assert_eq!(Sentence::parse("rwuam_ban_user_day"), None);
    }
}
