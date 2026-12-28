//! What somebody is to a room.

use polaris_game::Rights;
use polaris_game::room::profile::GroupRole;

use super::RoomRecord;
use crate::account::Rank;

/// Somebody's place in a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupRank {
    /// It is theirs.
    Owner,
    /// They run it.
    Admin,
    /// They are in it.
    Member,
}

/// What somebody is to a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a question the door asks, and any of them may be true with any other"
)]
pub struct Standing {
    /// The room is theirs.
    pub is_owner: bool,
    /// The owner has given them rights.
    pub has_rights: bool,
    /// Their place in the room's group.
    pub group: Option<GroupRank>,
    /// They are banned from the room.
    pub is_banned: bool,
    /// The owner has blocked them.
    pub is_blocked: bool,
    /// They are a friend of the owner.
    pub is_friend: bool,
    /// They have liked the room.
    pub has_voted: bool,
    /// They have answered the room's poll, or do not want to.
    pub has_answered: bool,
}

impl Standing {
    /// What they may do in the room.
    #[must_use]
    pub fn rights(self, room: &RoomRecord, rank: &Rank) -> Rights {
        if self.is_owner || rank.holds("acc_anyroomowner") {
            return Rights::Owner;
        }
        let members_decorate = room.group.as_ref().is_some_and(|g| g.members_decorate);
        let through_group = match self.group {
            Some(GroupRank::Owner | GroupRank::Admin) => Rights::GroupAdmin,
            Some(GroupRank::Member) if members_decorate => Rights::GroupMember,
            _ => Rights::None,
        };
        let given = if self.has_rights {
            Rights::Given
        } else {
            Rights::None
        };
        given.max(through_group)
    }

    /// Whether they may still like the room: it is not their own, and they have not yet.
    #[must_use]
    pub const fn may_like(self) -> bool {
        !self.is_owner && !self.has_voted
    }

    /// What the others in the room see them as in its group.
    #[must_use]
    pub const fn group_role(self) -> GroupRole {
        match self.group {
            None => GroupRole::None,
            Some(GroupRank::Owner) => GroupRole::Owner,
            Some(GroupRank::Admin) => GroupRole::Admin,
            Some(GroupRank::Member) => GroupRole::Member,
        }
    }
}
