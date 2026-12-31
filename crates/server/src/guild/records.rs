//! What the hotel asks of its database about groups.

use super::badge::Part;
use super::{Candidate, Charter, Guild, Leaf, Member, Tie};
use crate::purse::{Booked, Currency};
use crate::store::StoreError;

/// A group somebody has had made, and what they paid for it.
pub type Made = (Guild, Vec<(Currency, i32, Booked)>);

/// The questions about groups. Each waits for the database. `now` is seconds since 1970.
///
/// All that changes a group is asked one after the other, so nobody else comes between two of them.
pub trait GuildRecords {
    /// What badges can be made of.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guild_parts(&self) -> Result<Vec<Part>, StoreError>;

    /// The badges of all groups.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guild_badges(&self) -> Result<Vec<String>, StoreError>;

    /// Those of these groups that have an owner and a room, in this order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guilds(&self, guilds: &[i32]) -> Result<Vec<Guild>, StoreError>;

    /// A group, if there is such a one with an owner and a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guild(&self, guild: i32) -> Result<Option<Guild>, StoreError>;

    /// The groups somebody is in, by their numbers.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guilds_of(&self, user: i32) -> Result<Vec<i32>, StoreError>;

    /// The groups that are somebody's own, by their numbers.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guilds_owned_by(&self, owner: i32) -> Result<Vec<Guild>, StoreError>;

    /// How many groups somebody is in.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn count_guilds_of(&self, user: i32) -> Result<i32, StoreError>;

    /// What somebody is to a group, if anything.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn tie(&self, guild: i32, user: i32) -> Result<Option<Member>, StoreError>;

    /// Some of those who are something to a group, and how many there are in all.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guild_members(&self, guild: i32, leaf: &Leaf) -> Result<(Vec<Member>, i32), StoreError>;

    /// So many of those who are waiting to be let into a group.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn asking(&self, guild: i32, most: i32) -> Result<Vec<i32>, StoreError>;

    /// The rooms of somebody that have no group, the last first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn rooms_without_guild(&self, owner: i32) -> Result<Vec<Candidate>, StoreError>;

    /// Whose a room is and the number of its group, which is 0 when it has none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guild_of_room(&self, room: i32) -> Result<Option<(i32, i32)>, StoreError>;

    /// Has a group made and takes what it costs, or neither: then there is none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn found_guild(&self, charter: &Charter, now: i64) -> Result<Option<Made>, StoreError>;

    /// Writes down how a group is set.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_guild(&self, guild: &Guild) -> Result<(), StoreError>;

    /// Has somebody be something to a group they were nothing to.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn enter_guild(&self, guild: i32, user: i32, tie: Tie, now: i64) -> Result<(), StoreError>;

    /// Lets somebody in who has asked. Says whether they had.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn let_into_guild(&self, guild: i32, user: i32, now: i64) -> Result<bool, StoreError>;

    /// Has somebody be something else to a group than they were. Says whether they were that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn change_tie(&self, guild: i32, user: i32, from: Tie, to: Tie) -> Result<bool, StoreError>;

    /// Has somebody be nothing to a group any more, nor show it. Says whether they were what they are said to
    /// have been.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn leave_guild(&self, guild: i32, user: i32, was: Tie) -> Result<bool, StoreError>;

    /// Has somebody show a group with their name, or none for 0.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn wear_guild(&self, user: i32, guild: i32) -> Result<(), StoreError>;

    /// Deletes a group and all that goes with it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn delete_guild(&self, guild: i32) -> Result<(), StoreError>;

    /// Deletes what has been written in the forum of a group.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn clear_forum(&self, guild: i32) -> Result<(), StoreError>;

    /// How much furniture somebody has in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn count_furniture(&self, room: i32, user: i32) -> Result<i32, StoreError>;

    /// Whether a piece of furniture is in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_in_room(&self, item: i32, room: i32) -> Result<bool, StoreError>;

    /// Whether somebody is in the club.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_in_club(&self, user: i32, now: i64) -> Result<bool, StoreError>;
}
