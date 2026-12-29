//! What the staff's own window asks of the database.

use super::{Citizen, LogLine, Sheet, Tallies};
use crate::club::Membership;
use crate::shop::NewBadge;
use crate::store::StoreError;
use crate::wired::api::Enough;

/// How a temporary rank is said to have been given in the [records](RankChange) of who had which.
pub const TEMPORARY: &str = "temporary";

/// Somebody has another rank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankChange {
    /// Who.
    pub user: i32,
    /// Which rank they have now.
    pub rank: i32,
    /// Who has given it to them. Nobody is 0.
    pub by: (i32, String),
    /// How that came about.
    pub via: String,
    /// For how long, unless it is for good.
    pub term: Option<RankTerm>,
    /// The badges of the rank they had and of the one they have, which may be nothing. Those who are not
    /// in the hotel keep what they have.
    pub badges: Option<(String, String)>,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// For how long somebody has a rank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankTerm {
    /// Until when, in seconds since 1970.
    pub until: i64,
    /// Which rank they have after that.
    pub then: i32,
    /// Why, in a word.
    pub why: String,
}

/// A permission as it is in the database.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permission {
    /// Its name.
    pub name: String,
    /// What is said of it.
    pub comment: String,
    /// The most there is of it.
    pub most: i32,
    /// How much of it each rank has, by their numbers. A rank that is not there has none.
    pub ranks: Vec<(i32, i32)>,
}

/// The names of the ranks there are, and every permission.
pub type Permissions = (Vec<(i32, String)>, Vec<Permission>);

/// The questions about it.
pub trait HousekeepingRecords {
    /// The last things that were done, the newest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn deeds(&self, most: i32) -> Result<Vec<LogLine>, StoreError>;

    /// Who this user is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn citizen(&self, user: i32, now: i64) -> Result<Option<Citizen>, StoreError>;

    /// How much there is of everything.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn tallies(&self, now: i64) -> Result<Tallies, StoreError>;

    /// A sheet of somebody, of a room or of the hotel, or a page of it. `None` when what it would be of
    /// is not there.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn sheet(
        &self,
        sheet: Sheet,
        target: i32,
        now: i64,
    ) -> Result<Option<Vec<Vec<String>>>, StoreError>;

    /// The rooms with this name, or whose name begins like it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn rooms_called(&self, name: &str, is_whole: bool, most: i32) -> Result<Vec<i32>, StoreError>;

    /// When a room was made, in seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn room_made(&self, room: i32) -> Result<i64, StoreError>;

    /// Gives a room to somebody else. Says whether there is such a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn hand_over_room(&self, room: i32, user: i32, name: &str) -> Result<bool, StoreError>;

    /// Gives somebody so many of a piece of furniture.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Then they have none of them.
    fn give_items(
        &self,
        user: i32,
        article: i32,
        count: i32,
    ) -> Result<Result<(), Enough>, StoreError>;

    /// Has somebody not be in the club any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn end_club(&self, user: i32, now: i64) -> Result<Membership, StoreError>;

    /// Keeps somebody from trading until then. Says whether there is such a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn forbid_trading(&self, user: i32, reason: &str, until: i64) -> Result<bool, StoreError>;

    /// Gives somebody another password, as it is kept, and has them log in anew everywhere. Says whether
    /// there is such a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_password(&self, user: i32, hash: &str) -> Result<bool, StoreError>;

    /// Which rank somebody goes back to who has another for a while.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn rank_to_return_to(&self, user: i32) -> Result<Option<i32>, StoreError>;

    /// Gives somebody another rank. Gives back the badge they have got with it, if any.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_rank(&self, change: &RankChange) -> Result<Option<NewBadge>, StoreError>;

    /// Who had a rank for a while that is over, and which they go back to.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn ranks_over(&self, now: i64) -> Result<Vec<(i32, i32)>, StoreError>;

    /// The names of the ranks there are, and every permission.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn permissions(&self) -> Result<Permissions, StoreError>;

    /// One of them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn permission(&self, name: &str) -> Result<Option<Permission>, StoreError>;

    /// How many users are of one of these ranks, but for one of them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn count_ranked(&self, ranks: &[i32], except: i32) -> Result<i32, StoreError>;

    /// Has a rank have so much of a permission.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_permission(&self, name: &str, rank: i32, value: i32) -> Result<(), StoreError>;

    /// Whose ban this is, if it holds.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn banned_by(&self, ban: i32, now: i64) -> Result<Option<i32>, StoreError>;

    /// Lifts a ban. Says whether it still held.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn revoke_ban(&self, ban: i32, now: i64) -> Result<bool, StoreError>;

    /// Notes something about somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_note(&self, user: i32, by: (i32, &str), text: &str, now: i64) -> Result<(), StoreError>;

    /// Throws away a note about somebody that this member of the staff has written. Says whether there
    /// was one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_note(&self, note: i32, user: i32, by: Option<i32>) -> Result<bool, StoreError>;

    /// Has a word be read as another.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_word(&self, word: &str, replacement: &str) -> Result<(), StoreError>;

    /// Has a word be read as another that was read as it is so far, or only in what is before a name.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, as it does not when it has the word.
    fn coin_word(
        &self,
        word: &str,
        replacement: &str,
        is_for_prefixes: bool,
    ) -> Result<(), StoreError>;

    /// Has a word be read as it is. Says whether it was not.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_word(&self, word: &str) -> Result<bool, StoreError>;

    /// Writes down some of the hotel's settings.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take them.
    fn keep_settings(&self, settings: &[(&'static str, String)]) -> Result<(), StoreError>;
}
