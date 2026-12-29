//! Why a program gets nothing.

/// What is wrong with what a program wants, as it is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Refusal {
    /// It makes no sense.
    Request,
    /// It is about no such sort of thing.
    Target,
    /// It is no number a variable can be, or the variable is none.
    Value,
    /// Nothing is said to be cleared.
    NothingToClear,
    /// More than can be cleared at once.
    TooMuchToClear,
    /// There is no such variable to clear.
    NoneToClear,
    /// Nothing is wanted.
    NothingAtOnce,
    /// More than can be done at once.
    TooMuchAtOnce,
    /// A key is needed that was not sent.
    KeyMissing,
    /// It is no key of the room.
    KeyInvalid,
    /// The box is not of whoever has the room.
    Off,
    /// Somebody who has nothing in this room.
    NotTakingPart,
    /// The key is not good for clearing.
    MayNotClear,
    /// There is no such room.
    NoRoom,
    /// There is no such variable, or it is not had.
    NotFound,
    /// There is no such pet, bot or piece in the room.
    NoEntity,
    /// There is nothing to be asked by that name.
    Nowhere,
    /// It cannot be asked that way, but in these.
    Method(String),
    /// The number was not kept.
    Conflict,
    /// Too much is sent along.
    TooLong,
    /// They ask too much.
    TooMany {
        /// In how many seconds they may ask again.
        seconds: u64,
        /// How often they may, if that is said.
        most: Option<u32>,
    },
    /// Something went wrong here.
    Trouble,
}

impl Refusal {
    /// The number web requests have for it.
    pub(super) const fn status(&self) -> u16 {
        match self {
            Self::Request
            | Self::Target
            | Self::Value
            | Self::NothingToClear
            | Self::TooMuchToClear
            | Self::NoneToClear
            | Self::NothingAtOnce
            | Self::TooMuchAtOnce => 400,
            Self::KeyMissing
            | Self::KeyInvalid
            | Self::Off
            | Self::NotTakingPart
            | Self::MayNotClear => 403,
            Self::NoRoom | Self::NotFound | Self::NoEntity | Self::Nowhere => 404,
            Self::Method(_) => 405,
            Self::Conflict => 409,
            Self::TooLong => 413,
            Self::TooMany { .. } => 429,
            Self::Trouble => 500,
        }
    }

    /// The name programs know it by.
    pub(super) const fn code(&self) -> &'static str {
        match self {
            Self::Request => "wired.variables.invalid_request",
            Self::Target => "wired.variables.invalid_target",
            Self::Value => "wired.variables.invalid_value",
            Self::NothingToClear => "wired.variables.bulk_delete_empty",
            Self::TooMuchToClear => "wired.variables.bulk_delete_limit_exceeded",
            Self::NoneToClear => "wired.variables.bulk_delete_invalid_variable",
            Self::NothingAtOnce => "wired.variables.batch_empty",
            Self::TooMuchAtOnce => "wired.variables.batch_limit_exceeded",
            Self::KeyMissing => "wired.variables.key_missing",
            Self::KeyInvalid => "wired.variables.key_invalid",
            Self::Off => "wired.variables.api_disabled",
            Self::NotTakingPart => "wired.variables.user_not_participating",
            Self::MayNotClear => "wired.variables.bulk_delete_not_enabled",
            Self::NoRoom => "room.not_found",
            Self::NotFound => "wired.variables.not_found",
            Self::NoEntity => "wired.variables.entity_not_found",
            Self::Nowhere => "wired.variables.unknown_endpoint",
            Self::Method(_) => "wired.variables.method_not_allowed",
            Self::Conflict => "wired.variables.conflict",
            Self::TooLong => "wired.variables.payload_too_large",
            Self::TooMany { .. } => "wired.variables.too_many_requests",
            Self::Trouble => "wired.variables.internal_error",
        }
    }
}
