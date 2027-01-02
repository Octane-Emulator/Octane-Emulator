//! What the reception asks of the database.

use serde::Serialize;

use super::care::{Secret, Welcome};
use crate::store::StoreError;

/// Somebody with an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// Who.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What their password comes to.
    pub password: Secret,
    /// Their rank.
    pub rank: i32,
    /// How often everything they were let in with has been called in.
    pub version: i64,
    /// Where they get their mail, or nothing.
    pub mail: String,
    /// When they last took another name, in seconds since 1970, or 0.
    pub renamed_at: i64,
}

/// A ban, as a page is told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    /// What is banned: `account`, `ip` or `super`.
    pub kind: String,
    /// Why.
    pub reason: String,
    /// Until when, in seconds since 1970.
    pub until: i64,
}

/// What a ban is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Barred<'a> {
    /// Somebody's account.
    User(i32),
    /// Everybody at an address.
    Address(&'a str),
}

/// Something to come in with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    /// Whose.
    pub user: i32,
    /// The ticket.
    pub ticket: Secret,
    /// Until when it is good, in seconds since 1970.
    pub until: i64,
    /// Where they are.
    pub address: String,
}

/// All that follows on one login that is to be remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Family {
    /// How many tokens there have been.
    pub version: i32,
    /// Whether it is over.
    pub is_over: bool,
    /// Until when it is good, in seconds since 1970.
    pub until: i64,
}

/// A link for a forgotten password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reset {
    /// Whose.
    pub user: i32,
    /// Until when it is good, in seconds since 1970.
    pub until: i64,
}

/// Somebody gets another password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPassword {
    /// Who.
    pub user: i32,
    /// What it comes to.
    pub password: Secret,
    /// The link they have for that, which is used up. Without one they knew the last.
    pub reset: Option<String>,
}

/// What comes of taking another name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renaming {
    /// They have it.
    Done,
    /// Somebody was just before them with it.
    Taken,
    /// They have just taken another.
    TooSoon,
    /// As many of their old names are kept as can be.
    Full,
}

/// Something a name or an address for mail is looked up for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trait {
    /// What somebody is called.
    Name,
    /// Where they get their mail.
    Mail,
}

/// Somebody who wants an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newcomer {
    /// What they want to be called.
    pub name: String,
    /// Where they get their mail.
    pub mail: String,
    /// What their password comes to.
    pub password: Secret,
    /// What they look like.
    pub look: String,
    /// `M` or `F`.
    pub gender: String,
    /// Where they are.
    pub address: String,
    /// The room they want, or 0.
    pub template: i32,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// Why somebody gets no account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Objection {
    /// Nobody may be called this.
    Forbidden,
    /// There are enough accounts from their address.
    TooMany,
    /// Somebody has the name, the address for mail, or both.
    Taken {
        /// Whether it is the name.
        name: bool,
        /// Whether it is the address.
        mail: bool,
    },
}

/// A room somebody can begin with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Template {
    /// Its number.
    #[serde(rename = "templateId")]
    pub id: i32,
    /// What it is called.
    pub title: String,
    /// What is said of it.
    pub description: String,
    /// A picture of it.
    pub thumbnail: String,
}

/// Something that is new.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub title: String,
    /// What there is to say.
    pub body: String,
    /// A picture with it.
    pub image: Option<String>,
    /// What the link says.
    pub link_text: String,
    /// Where it goes.
    pub link_url: String,
}

/// The questions. Every one of them waits for the database.
pub trait ReceptionRecords {
    /// Who somebody is that calls themselves this, in whatever case unless that would be two people.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn holder_named(&self, name: &str) -> Result<Option<Holder>, StoreError>;

    /// Who this is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn holder(&self, user: i32) -> Result<Option<Holder>, StoreError>;

    /// Who has this very ticket, if it is still good.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn ticket_holder(&self, ticket: &str) -> Result<Option<i32>, StoreError>;

    /// The ban that lasts longest.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn bar(&self, who: Barred<'_>, now: i64) -> Result<Option<Bar>, StoreError>;

    /// Gives somebody a ticket. The one they had is no longer good.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn admit(&self, admission: &Admission) -> Result<(), StoreError>;

    /// Takes somebody's ticket, and has them be out.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn leave(&self, user: i32) -> Result<(), StoreError>;

    /// Calls in everything somebody was let in with, so that none of it is good any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn call_in(&self, user: i32) -> Result<(), StoreError>;

    /// Begins remembering somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn begin_family(
        &self,
        family: &str,
        user: i32,
        address: &str,
        lasts: (i64, i64),
    ) -> Result<(), StoreError>;

    /// How it is with one of somebody's.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn family(&self, family: &str, user: i32) -> Result<Option<Family>, StoreError>;

    /// Goes on from this version to the next. Says whether nobody else had done so.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn extend_family(
        &self,
        family: &str,
        version: i32,
        address: &str,
        until: i64,
    ) -> Result<bool, StoreError>;

    /// Ends one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn end_family(&self, family: &str) -> Result<(), StoreError>;

    /// Whether somebody has this already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_taken(&self, what: Trait, value: &str) -> Result<bool, StoreError>;

    /// Whether somebody other than this has it, in whatever case.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_of_another(&self, what: Trait, value: &str, user: i32) -> Result<bool, StoreError>;

    /// Whether nobody may be called this.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_forbidden(&self, name: &str) -> Result<bool, StoreError>;

    /// Who gets their mail here.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn holder_at(&self, mail: &str) -> Result<Option<Holder>, StoreError>;

    /// Until when the last link is good that somebody was mailed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn last_reset(&self, user: i32) -> Result<Option<i64>, StoreError>;

    /// Has this be the only link somebody can use.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_reset(
        &self,
        user: i32,
        token: &str,
        until: i64,
        address: &str,
    ) -> Result<(), StoreError>;

    /// Whose link this very one is, good or not.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn reset(&self, token: &str) -> Result<Option<Reset>, StoreError>;

    /// Gives somebody another password, and ends all they were let in or remembered with. Says whether the
    /// link they had for it was still there; without that nothing is changed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn renew_password(&self, new: &NewPassword) -> Result<bool, StoreError>;

    /// Has somebody get their mail elsewhere.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_mail(&self, user: i32, mail: &str) -> Result<(), StoreError>;

    /// Gives somebody another name, on their rooms as well, unless they took one less than `pause` seconds
    /// ago. All they were let in or remembered with ends. The name they had is kept for them, if fewer than `kept`
    /// are already, and 0 keeps none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn rename(
        &self,
        user: i32,
        name: &str,
        now: i64,
        pause: i64,
        kept: i32,
    ) -> Result<Renaming, StoreError>;

    /// What there is against an account, if anything. `most` is how many there may be from one address,
    /// or 0 for any number, and `is_full` whether it is known that there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn objection(
        &self,
        newcomer: &Newcomer,
        most: i64,
        is_full: bool,
    ) -> Result<Option<Objection>, StoreError>;

    /// Makes an account, with what everybody begins with and the room they want.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn join(&self, newcomer: &Newcomer, welcome: &Welcome) -> Result<i32, StoreError>;

    /// The rooms somebody can begin with.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn templates(&self) -> Result<Vec<Template>, StoreError>;

    /// What is new, and this much of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn news(&self, most: i64) -> Result<Vec<Story>, StoreError>;
}
