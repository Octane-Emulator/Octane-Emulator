//! What boxes are set to that have people asked to join a group, or put out of one.
//!
//! Such a box does something with a group of whoever has the box, so nobody else may look into it or set it.

use super::source::UserSource;

/// What a box does about a group with people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Enrolling {
    /// The group, or 0 as long as nobody has chosen one.
    pub guild: i32,
    /// Who.
    pub users: UserSource,
    /// What.
    pub what: Enrolment,
}

/// What becomes of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Enrolment {
    /// They are asked to join it.
    #[default]
    Invited,
    /// They are not in it any more.
    Removed {
        /// What says whether they are not asked to join it any more either, by the client's number. Only 1 says so.
        withdraws: i32,
    },
}

/// The sorts of such boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnrollingKind {
    /// It has people asked.
    Invite,
    /// It puts them out.
    Remove,
}

/// A group that somebody has, as it can be chosen on a form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnGuild {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
}

/// Why a box about a group cannot be set or looked into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuildFault {
    /// It is somebody else's box.
    NotTheirs,
    /// It is not a group of whoever has the box.
    NotOwned,
    /// It is to wait for less than nothing, or longer than it can.
    Delay,
}

impl GuildFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NotTheirs => "wiredfurni.error.owner_only",
            Self::NotOwned => "wiredfurni.error.group_not_owned",
            Self::Delay => "Delay too long",
        }
    }
}

impl Enrolling {
    pub(super) const fn fresh(kind: EnrollingKind) -> Self {
        Self {
            guild: 0,
            users: UserSource::Trigger,
            what: match kind {
                EnrollingKind::Invite => Enrolment::Invited,
                EnrollingKind::Remove => Enrolment::Removed { withdraws: 0 },
            },
        }
    }

    pub(super) const fn kind(&self) -> EnrollingKind {
        match self.what {
            Enrolment::Invited => EnrollingKind::Invite,
            Enrolment::Removed { .. } => EnrollingKind::Remove,
        }
    }
}
