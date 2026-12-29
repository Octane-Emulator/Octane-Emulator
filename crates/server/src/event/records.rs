//! What events ask of the database.

use super::{Hosted, Hosting, RoomEvent};
use crate::store::StoreError;

/// The questions about them.
pub trait EventRecords {
    /// Has an event begin, or the one that is on go on for longer, and takes what it costs. All of it is done, or none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn host(&self, hosting: &Hosting, now: i64) -> Result<Hosted, StoreError>;

    /// Has an event begin that nobody pays for, in place of any that was on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn advertise(&self, room: i32, event: &RoomEvent) -> Result<(), StoreError>;

    /// Changes what an event is called and what is said of it, and until when it is on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn change_event(&self, room: i32, event: &RoomEvent) -> Result<(), StoreError>;

    /// Notes that nothing is on in a room any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mark_event_over(&self, room: i32) -> Result<(), StoreError>;

    /// The rooms of somebody, those they have rights in and those of the groups they own, each with its name.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn places_for_events(&self, user: i32) -> Result<Vec<(i32, String)>, StoreError>;
}
