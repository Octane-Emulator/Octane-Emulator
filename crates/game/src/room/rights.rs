//! What somebody may do in a room.

/// How far somebody's rights in a room go. A later one holds everything an earlier one does, except
/// that a group's member may only build: showing people out takes rights given by the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Rights {
    /// None: a visitor.
    #[default]
    None,
    /// Given by the owner.
    Given,
    /// A member of the room's group, where members may decorate.
    GroupMember,
    /// An admin of the room's group.
    GroupAdmin,
    /// The room is theirs, or they are staff to whom every room is.
    Owner,
}

impl Rights {
    /// The number the client knows them by.
    ///
    /// The client has a four as well, between the last two, which the reference implementation never
    /// sends: it tells owners and staff alike that they are moderators, which is a five.
    #[must_use]
    pub const fn level(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Given => 1,
            Self::GroupMember => 2,
            Self::GroupAdmin => 3,
            Self::Owner => 5,
        }
    }
}

/// What somebody may do with bots and pets whatever their [`Rights`] in a room are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Licence {
    /// They may put them down and take them out in rooms of others.
    pub anywhere: bool,
    /// No limit stands in their way: on how many there are in the room when they put one down, or on
    /// how many they keep when they take one of theirs out.
    pub without_limit: bool,
}
