//! What the database is asked, and told, about looking after the hotel.

use super::{
    Dossier, Drawer, Line, Manual, Origin, Outcome, Penalty, Portrait, Record, Subject, Ticket,
    Visit,
};
use crate::store::StoreError;

/// Whose chat is looked into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Log {
    /// What was said in a room.
    Room(i32),
    /// What somebody said in rooms.
    User(i32),
    /// What these two wrote each other.
    Letters(i32, i32),
}

/// Something that was done to somebody and stays with them for a while.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sanction {
    /// Its number.
    pub id: i32,
    /// Which step it was, or 0.
    pub level: i32,
    /// Until when it counts, in seconds since 1970, or 0.
    pub counts_until: i64,
    /// Why it was done.
    pub reason: String,
    /// Until when they may not trade, or 0.
    pub trade_locked_until: i64,
    /// Whether they were muted.
    pub is_mute: bool,
    /// Until when they were, or 0.
    pub muted_until: i64,
}

/// How often something has been done, which is kept with each user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tally {
    /// They were warned or muted.
    Cautions,
    /// They were banned.
    Bans,
    /// They have called for help for nothing.
    AbusiveCalls,
    /// They were kept from trading.
    TradeLocks,
}

/// Something somebody is warned or muted for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caution {
    /// Who.
    pub user: i32,
    /// Who has done it.
    pub staff: i32,
    /// Which of the two.
    pub penalty: Penalty,
    /// Why.
    pub reason: String,
    /// For how many hours.
    pub hours: i32,
}

/// Whom a ban keeps out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// One user.
    Account,
    /// Whoever comes from the same address.
    Address,
    /// Whoever is on the same machine.
    Machine,
    /// All of these.
    Everything,
}

impl Reach {
    /// By what it goes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Address => "ip",
            Self::Machine => "machine",
            Self::Everything => "super",
        }
    }
}

/// A ban that is to be written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBan {
    /// Who is banned.
    pub whom: Subject,
    /// Who has done it.
    pub staff: i32,
    /// When, in seconds since 1970.
    pub at: i64,
    /// Until when.
    pub until: i64,
    /// Why.
    pub reason: String,
    /// Whom it keeps out.
    pub reach: Reach,
    /// What they were reported for, or 0.
    pub topic: i32,
}

/// Something staff have done, for the hotel's own book.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deed {
    /// Who.
    pub staff: (i32, String),
    /// What, in a word.
    pub action: String,
    /// To what: `user`, `room` or `hotel`.
    pub target: String,
    /// To which.
    pub id: i32,
    /// What that is called.
    pub label: String,
    /// What there is to say of it.
    pub detail: String,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// What the hotel has to be told, and to keep, to be looked after.
pub trait ModerationRecords {
    /// What moderators go by.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn manual(&self) -> Result<Manual, StoreError>;

    /// The calls for help nobody has seen to yet.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn open_tickets(&self) -> Result<Vec<Ticket>, StoreError>;

    /// Writes down a call for help, and gives back its number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn file_ticket(&self, ticket: &Ticket) -> Result<i32, StoreError>;

    /// Notes how far a call for help is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_ticket(&self, ticket: &Ticket) -> Result<(), StoreError>;

    /// Whoever has this number, for something to be done to them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn subject(&self, user: i32) -> Result<Option<Subject>, StoreError>;

    /// Whoever is called this, for something to be done to them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn subject_called(&self, name: &str) -> Result<Option<Subject>, StoreError>;

    /// All that is told of somebody who is called this.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn portrait(&self, name: &str, now: i64) -> Result<Option<Portrait>, StoreError>;

    /// Ends the bans of whoever is called this, but for those by somebody else of a rank above this
    /// one. Says whether there were any.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn lift_bans(
        &self,
        name: &str,
        by: (i32, i32),
        remark: &str,
        now: i64,
    ) -> Result<bool, StoreError>;

    /// What there is to know of somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn dossier(&self, user: i32, now: i64) -> Result<Option<Dossier>, StoreError>;

    /// The records of one kind on somebody, the newest first, and how many more there have been of
    /// which nothing is written down.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn records_on(&self, user: i32, drawer: Drawer) -> Result<(i32, Vec<Record>), StoreError>;

    /// The last that was said in a room, the newest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn room_log(&self, room: i32) -> Result<Vec<Line>, StoreError>;

    /// What was said up to a moment and just after it, the newest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn log_around(&self, log: Log, at: i64) -> Result<Vec<Line>, StoreError>;

    /// In which rooms somebody was last, without what they said there.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn visits_of(&self, user: i32) -> Result<Vec<Visit>, StoreError>;

    /// In which rooms somebody has said something, and what.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn said_on_visits(&self, user: i32) -> Result<Vec<Visit>, StoreError>;

    /// What was done to somebody, the oldest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn sanctions_on(&self, user: i32) -> Result<Vec<Sanction>, StoreError>;

    /// Notes that something was done to somebody. Its number is not looked at.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn sanction(&self, user: i32, sanction: &Sanction) -> Result<(), StoreError>;

    /// Makes a sanction what it is now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_sanction(&self, sanction: &Sanction) -> Result<(), StoreError>;

    /// Notes that something has been done to somebody once more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn count_up(&self, user: i32, what: Tally) -> Result<(), StoreError>;

    /// Notes that somebody was warned or muted, and why.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn caution(&self, caution: &Caution, now: i64) -> Result<(), StoreError>;

    /// Mutes somebody who is not in the hotel, for so many seconds more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mute_absent(&self, user: i32, seconds: i32, now: i64) -> Result<(), StoreError>;

    /// Keeps somebody from trading. Their place on the steps stays what it was.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn lock_trading(&self, user: i32, reason: &str, until: i64) -> Result<(), StoreError>;

    /// Bans somebody, and has whatever they are logged in with elsewhere end.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn banish(&self, ban: &NewBan) -> Result<(), StoreError>;

    /// Notes where somebody has the window with the calls for help: where from the left and the top,
    /// and how wide and high.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn move_window(&self, user: i32, place: [i32; 4]) -> Result<(), StoreError>;

    /// What has become of the calls for help somebody made, the newest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn calls_of(&self, user: i32) -> Result<Vec<Outcome>, StoreError>;

    /// Notes that somebody does not agree with what became of a call for help of theirs, and gives that back, open
    /// again. `None` if they cannot any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn appeal(&self, user: i32, number: i32, now: i64) -> Result<Option<Ticket>, StoreError>;

    /// Puts something in the hotel's own book.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn enter(&self, deed: &Deed) -> Result<(), StoreError>;
}

impl Sanction {
    /// What is written down of a measure.
    #[must_use]
    pub fn new(origin: Origin, reason: &str, muted_until: Option<i64>, now: i64) -> Self {
        Self {
            level: match origin {
                Origin::Step { level, .. } => level,
                Origin::Preset => 0,
            },
            counts_until: origin.counts_until(now),
            reason: reason.to_owned(),
            is_mute: muted_until.is_some(),
            muted_until: muted_until.unwrap_or(0),
            ..Self::default()
        }
    }
}
