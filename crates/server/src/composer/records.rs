//! What the hotel keeps of it.

use super::Refusal;
use crate::music::Song;
use crate::purse::Booking;
use crate::shop::Receipt;
use crate::store::StoreError;

/// Somebody who wants another song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composing {
    /// Who.
    pub user: i32,
    /// What they are called.
    pub author: String,
    /// What it is to be called.
    pub name: String,
    /// What is written on the disc before what it is of: who had it made and when.
    pub signed: String,
    /// The piece of furniture that is the disc, if there is one.
    pub disc: Option<i32>,
    /// What it costs, if anything.
    pub price: Option<Booking>,
    /// How many they may have.
    pub most: i32,
    /// When it is, in seconds since 1970.
    pub now: i64,
}

/// The database, for songs people make.
pub trait ComposerRecords {
    /// The songs somebody has made, by number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn own_songs(&self, user: i32) -> Result<Vec<i32>, StoreError>;

    /// Somebody pays for an empty song, and gets the disc, or neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn compose(&self, wish: &Composing) -> Result<Result<(Song, Receipt), Refusal>, StoreError>;

    /// Notes what somebody has made of a song. Says whether it is theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn rework(&self, user: i32, song: &Song, now: i64) -> Result<bool, StoreError>;

    /// Does away with a song, if it is somebody's. Says whether it was.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn give_up_song(&self, user: i32, song: i32) -> Result<bool, StoreError>;
}
