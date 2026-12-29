//! Why nothing comes of what somebody wants of a chest.

/// Why nothing comes of what somebody wants of a chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// They have had enough of it, or have not agreed to it. A client says nothing of that.
    NotAgreed,
    /// They take too long.
    TooLate,
    /// They have called it off, or have left.
    CalledOff,
    /// They are busy with another.
    Busy,
    /// Whatever asks for it is not set up as it should be.
    Misconfigured,
    /// There is not enough of it.
    TooLittle,
    /// The chests do not have any longer what they would give.
    FundsGone,
    /// They may not trade.
    MayNotTrade,
    /// Whoever a chest belongs to may not trade.
    OwnerMayNotTrade,
    /// There is nothing on the table.
    Empty,
    /// There is no room left for it.
    Full,
    /// There is no such chest.
    NoChest,
    /// The chest is not there any more.
    ChestGone,
    /// They may not, or no chest can be used, as it may be locked.
    Forbidden,
    /// Everything there is cannot be given to more than one.
    AllForMany,
    /// They have not taken the time to look at it once more.
    TooFast,
    /// There has to be one contract, and no more.
    NotOneContract,
}

impl Refusal {
    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::NotAgreed => 0,
            Self::TooLate => 2,
            Self::CalledOff => 3,
            Self::Busy => 4,
            Self::Misconfigured => 5,
            Self::TooLittle => 6,
            Self::FundsGone => 7,
            Self::MayNotTrade => 8,
            Self::OwnerMayNotTrade => 9,
            Self::Empty => 10,
            Self::Full => 11,
            Self::NoChest => 12,
            Self::ChestGone => 13,
            Self::Forbidden => 15,
            Self::AllForMany => 16,
            Self::TooFast => 18,
            Self::NotOneContract => 21,
        }
    }
}
