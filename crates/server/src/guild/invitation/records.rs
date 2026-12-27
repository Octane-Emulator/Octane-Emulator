//! What the database is asked about invitations.

use super::super::{Leaf, Tie};
use super::{Invitation, Invited, Openness, Search};
use crate::store::StoreError;

/// What the hotel has to be told, and to keep, about invitations to groups.
pub trait InvitationRecords {
    /// Writes down that somebody was asked, and gives back the number of that. The number of the
    /// invitation is not looked at.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn invite(&self, invitation: &Invitation) -> Result<i32, StoreError>;

    /// Makes an invitation one of somebody else, from another room or time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn renew_invitation(&self, invitation: &Invitation) -> Result<(), StoreError>;

    /// The invitation with this number. It does not say what whoever asked is called.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn invitation(&self, id: i32) -> Result<Option<Invitation>, StoreError>;

    /// That somebody was asked to join a group. It does not say what whoever asked is called.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn invitation_to(&self, guild: i32, user: i32) -> Result<Option<Invitation>, StoreError>;

    /// All invitations somebody has, the newest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn invitations_of(&self, user: i32) -> Result<Vec<Invitation>, StoreError>;

    /// Everybody who was asked to join a group, with the number of that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn asked_to_join(&self, guild: i32) -> Result<Vec<(i32, i32)>, StoreError>;

    /// How many invitations somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn count_invitations(&self, user: i32) -> Result<i32, StoreError>;

    /// Is rid of an invitation. Says whether there was one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_invitation(&self, id: i32) -> Result<bool, StoreError>;

    /// Is rid of all invitations somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_invitations_of(&self, user: i32) -> Result<(), StoreError>;

    /// Whoever was asked is in the group, and the invitation is gone. `was` is what they were to the
    /// group.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and then neither is so.
    fn accept_invitation(
        &self,
        invitation: &Invitation,
        was: Option<Tie>,
        now: i64,
    ) -> Result<(), StoreError>;

    /// A page of those who were asked to join a group, the newest first, and how many there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn invited(&self, guild: i32, leaf: &Leaf) -> Result<(Vec<Invited>, i32), StoreError>;

    /// Who may ask somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn may_be_invited(&self, user: i32) -> Result<Openness, StoreError>;

    /// Writes down who may ask somebody. Says whether anything is kept of them at all.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_may_be_invited(&self, user: i32, by: Openness) -> Result<bool, StoreError>;

    /// Whether somebody has said something about a friend, such as that they love them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_close(&self, user: i32, friend: i32) -> Result<bool, StoreError>;

    /// Whether one of two people has blocked the other.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_blocked(&self, user: i32, other: i32) -> Result<bool, StoreError>;

    /// The groups somebody is in, by their numbers, with what they are to each and since when.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn ties_of(&self, user: i32) -> Result<Vec<(i32, Tie, i64)>, StoreError>;

    /// Some of the groups that most have joined since then, with how many, and how many groups there
    /// are of those.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn trending(&self, search: &Search, since: i64) -> Result<(Vec<(i32, i32)>, i32), StoreError>;

    /// Some of the groups there are, the newest first, and how many there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn newest(&self, search: &Search) -> Result<(Vec<i32>, i32), StoreError>;
}
