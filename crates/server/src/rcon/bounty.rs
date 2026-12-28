//! What a website's [gifts](super::Gift) ask of the database.

use crate::achievement::Achievement;
use crate::club::{Club, Membership};
use crate::effect::Owned;
use crate::furniture::StoredItem;
use crate::pet::Fauna;
use crate::room::replica::{Kept, Replica};
use crate::shop::{Good, NewBadge, Parcel, Receipt};
use crate::store::StoreError;

/// A rank somebody has for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lent {
    /// Which.
    pub rank: i32,
    /// Which they have after that.
    pub then: i32,
    /// Until when, in seconds since 1970.
    pub until: i64,
}

/// What comes of having somebody be in a guild.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// They are in it.
    Made,
    /// They are not, because of this.
    Refused(&'static str),
}

/// In how many guilds somebody may be.
pub const MOST_GUILDS: i32 = 100;

/// How many may be in a guild.
pub const MOST_MEMBERS: i32 = 50_000;

/// The questions about them.
pub trait BountyRecords {
    /// Gives somebody badges, all of them or none. Says for each which it is now, unless they had it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_badges(&self, user: i32, codes: &[String])
    -> Result<Vec<Option<NewBadge>>, StoreError>;

    /// Gives somebody achievement points. Says how many they have now, or nothing if there is no such user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_score(&self, user: i32, points: i32) -> Result<Option<i32>, StoreError>;

    /// Gives somebody points on a reward track. Says how many they have now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_track_points(&self, user: i32, track: &str, points: i32) -> Result<i32, StoreError>;

    /// Lets somebody spin the wheel more often. Whoever never has begins today, with what everybody has for nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_spins(&self, user: i32, more: i32, today: (i32, i32)) -> Result<(), StoreError>;

    /// Lets somebody talk in a bubble. Says whether they could not before.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_bubble(&self, user: i32, bubble: i32, now: i64) -> Result<bool, StoreError>;

    /// Gives somebody so many of an effect, each of which lasts this long, or for good if that is 0. For whoever is in
    /// the hotel, what they have already lasts as long as it did. Gives back what they have of it now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_effects(
        &self,
        user: i32,
        effect: (i32, i32),
        count: i32,
        is_here: bool,
    ) -> Result<Owned, StoreError>;

    /// Tells somebody a recipe. Says whether they did not know it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_recipe(&self, user: i32, recipe: i32) -> Result<bool, StoreError>;

    /// Gives somebody tokens for the marketplace.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_tokens(&self, user: i32, tokens: i32) -> Result<(), StoreError>;

    /// Gives somebody all of this, or nothing if there is something among it that cannot be made.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn hand_goods(
        &self,
        user: i32,
        goods: &[Good],
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError>;

    /// How many pets and how many bots somebody has that are in no room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn kept(&self, user: i32) -> Result<(usize, usize), StoreError>;

    /// Makes a room of somebody's own that is like this one, and says its number. `None` when there is no such room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn copy_room(&self, room: i32, owner: i32, name: &str) -> Result<Option<Replica>, StoreError>;

    /// Keeps a room, with the furniture in it, as one that newcomers can begin with. `None` when there is no such room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not answer. Then nothing is kept.
    fn keep_as_template(&self, room: i32) -> Result<Option<Kept>, StoreError>;

    /// Has somebody be in a guild, or run it, whether they have asked or not. It is not theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_in_guild(
        &self,
        guild: i32,
        user: i32,
        runs_it: bool,
        now: i64,
    ) -> Result<Entry, StoreError>;

    /// Gives somebody a box with a copy of a piece of furniture in it, or with none. Gives back the box.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn send_present(
        &self,
        article: Option<i32>,
        parcel: &Parcel,
    ) -> Result<Vec<StoredItem>, StoreError>;

    /// The rank somebody has for a while, if that is so.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn lent_rank(&self, user: i32) -> Result<Option<Lent>, StoreError>;

    /// How far somebody is with an achievement, and how much of it waits for them besides.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn counted_for(&self, user: i32, achievement: &Achievement) -> Result<(i32, i32), StoreError>;

    /// Puts clothing in somebody's wardrobe. Says whether it was not there, or nothing if there is no such clothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_clothing(&self, user: i32, cloth: i32) -> Result<Option<bool>, StoreError>;

    /// Makes settings for somebody who has none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn settle_in(&self, user: i32) -> Result<(), StoreError>;

    /// Takes this many seconds from somebody's time in a club, or all that is left. Says how they stand then, or nothing
    /// if they are not in it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn shorten_club(
        &self,
        user: i32,
        club: Club,
        by: Option<i32>,
        now: i64,
    ) -> Result<Option<Membership>, StoreError>;
}
