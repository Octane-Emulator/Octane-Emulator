//! What calendars ask of the database.

use super::{Campaign, Opened};
use crate::club::{Joining, Membership};
use crate::pet::Fauna;
use crate::purse::Booking;
use crate::shop::{Good, Receipt};
use crate::store::StoreError;

/// Somebody opens a door, and what they get for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    /// Who.
    pub user: i32,
    /// Of which campaign.
    pub campaign: i32,
    /// Which door, and what is behind it.
    pub door: Opened,
    /// What they get.
    pub goods: Vec<Good>,
    /// The money they get.
    pub pay: Vec<Booking>,
    /// The club they are in from then on, or for longer.
    pub club: Option<Joining>,
    /// When.
    pub now: i64,
}

/// What has come of it: what they have got, and, if they were let in a club, how they stand with it and whether they
/// were not in it before.
pub type Found = (Receipt, Option<(Membership, bool)>);

/// The questions about them.
pub trait CalendarRecords {
    /// The calendars the hotel has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn campaigns(&self) -> Result<Vec<Campaign>, StoreError>;

    /// The doors of a calendar somebody has opened.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn opened_doors(&self, user: i32, campaign: i32) -> Result<Vec<Opened>, StoreError>;

    /// Has somebody open a door and get what is behind it, or neither when they have opened it before.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it could not be written down.
    fn open_door(&self, opening: &Opening, fauna: &Fauna) -> Result<Option<Found>, StoreError>;
}
