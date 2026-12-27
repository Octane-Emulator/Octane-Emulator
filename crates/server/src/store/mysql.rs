//! [`Store`] over the database the Java emulator uses.

use std::collections::HashMap;

use polaris_game::furniture::Record;
use polaris_game::furniture::wired::SharedId;
use polaris_game::room::bot::{Bot, BotId, Lodger, Serve};
use polaris_game::room::pet::{Lodging, Pet, PetId};
use polaris_game::{Item, ItemId, VariableEntry};
use polaris_persistence::Database;
use polaris_session::Ticket;

use super::{Caller, Login, Store, StoreError};
use crate::account::{Ban, Ranks, table as accounts};
use crate::bot::{Visitor, table as bots};
use crate::chat::{Bubble, Entry, Word, table as chat};
use crate::command::{self, table as commands};
use crate::commons::{NeighbourRoom, SharedValue, table as commons};
use crate::furniture::{Article, StoredItem, table as furniture};
use crate::link::{Endpoint, Networks, table as link};
use crate::navigator::{Directory, Listing, Seeker, Shelf, Shown, Window, table as navigator};
use crate::pet::{Fauna, Whereabouts, table as pets};
use crate::room::estate::{NewRoom, table as estate};
use crate::room::regime::{Named, table as regime};
use crate::room::settings::table as settings;
use crate::room::{RoomRecord, Standing, table as rooms};
use crate::wired::{Remembered, table as wired};

/// Answers from the hotel's database.
#[derive(Debug, Clone)]
pub struct MySqlStore {
    database: Database,
    keep_tickets: bool,
}

impl MySqlStore {
    /// Answers from this database.
    #[must_use]
    pub const fn new(database: Database) -> Self {
        Self {
            database,
            keep_tickets: false,
        }
    }

    /// Leaves tickets good after they have been used, for working on the client. Never on a hotel
    /// with people in it: whoever sees a ticket can then come in as its owner.
    #[must_use]
    pub const fn keeping_tickets(mut self, keep: bool) -> Self {
        self.keep_tickets = keep;
        self
    }

    /// The hotel's settings, by their names.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    pub fn settings(&self) -> Result<HashMap<String, String>, StoreError> {
        let rows: Vec<(String, String)> = self
            .database
            .conn()?
            .exec("SELECT `key`, `value` FROM emulator_settings", ())?;
        Ok(rows.into_iter().collect())
    }

    /// Notes that nobody is in, which is so when the hotel opens, whatever it said when it was last
    /// closed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    pub fn nobody_is_in(&self) -> Result<(), StoreError> {
        let mut conn = self.database.conn()?;
        conn.exec_drop("UPDATE users SET online = '0' WHERE online = '1'", ())?;
        Ok(conn.exec_drop("UPDATE rooms SET users = 0 WHERE users > 0", ())?)
    }
}

impl Store for MySqlStore {
    fn redeem(&self, ticket: &Ticket, caller: &Caller, now: i64) -> Result<Login, StoreError> {
        let mut conn = self.database.conn()?;
        let Some(user) = accounts::redeem(&mut conn, ticket, self.keep_tickets)? else {
            return Ok(Login::UnknownTicket);
        };
        if let Some(ban) = accounts::ban(&mut conn, user, caller, now)? {
            return Ok(Login::Banned(ban));
        }
        let account = accounts::find(&mut conn, user)?;
        Ok(account.map_or(Login::UnknownTicket, |account| {
            Login::Known(Box::new(account))
        }))
    }

    fn ban(&self, user: i32, caller: &Caller, now: i64) -> Result<Option<Ban>, StoreError> {
        accounts::ban(&mut self.database.conn()?, user, caller, now)
    }

    fn came_in(&self, user: i32, caller: &Caller, now: i64) -> Result<(), StoreError> {
        // A client says what its machine is around the time it logs in, before or after: what is not
        // known yet leaves what was known before.
        Ok(self.database.conn()?.exec_drop(
            "UPDATE users SET online = '1', last_login = ?, ip_current = ?, \
             machine_id = IF(? = '', machine_id, ?) WHERE id = ?",
            (
                now,
                caller.address.to_string(),
                &caller.machine,
                &caller.machine,
                user,
            ),
        )?)
    }

    fn is_on_machine(&self, user: i32, machine: &str) -> Result<(), StoreError> {
        Ok(self.database.conn()?.exec_drop(
            "UPDATE users SET machine_id = ? WHERE id = ?",
            (machine, user),
        )?)
    }

    fn went_out(&self, user: i32, now: i64) -> Result<(), StoreError> {
        Ok(self.database.conn()?.exec_drop(
            "UPDATE users SET online = '0', last_online = ? WHERE id = ?",
            (now, user),
        )?)
    }

    fn room(
        &self,
        room: i32,
        user: i32,
        now: i64,
    ) -> Result<Option<(RoomRecord, Standing)>, StoreError> {
        let mut conn = self.database.conn()?;
        let Some(room) = rooms::find(&mut conn, room)? else {
            return Ok(None);
        };
        let standing = rooms::standing(&mut conn, &room, user, now)?;
        Ok(Some((room, standing)))
    }

    fn catalogue(&self) -> Result<Vec<Article>, StoreError> {
        furniture::catalogue(&mut self.database.conn()?)
    }

    fn furniture_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError> {
        furniture::in_room(&mut self.database.conn()?, room)
    }

    fn furniture_of(&self, user: i32) -> Result<Vec<StoredItem>, StoreError> {
        furniture::of_user(&mut self.database.conn()?, user)
    }

    fn put(&self, room: i32, record: &Record) -> Result<(), StoreError> {
        furniture::put(&mut self.database.conn()?, room, record)
    }

    fn put_away(&self, item: &Item) -> Result<(), StoreError> {
        furniture::put_away(&mut self.database.conn()?, item)
    }

    fn wire(&self, item: ItemId, setup: &str) -> Result<(), StoreError> {
        furniture::wire(&mut self.database.conn()?, item, setup)
    }

    fn variables_in(&self, room: i32) -> Result<Vec<Remembered>, StoreError> {
        wired::in_room(&mut self.database.conn()?, room)
    }

    fn note_variable(&self, room: i32, entry: VariableEntry) -> Result<(), StoreError> {
        wired::note(&mut self.database.conn()?, room, entry)
    }

    fn boxes_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError> {
        furniture::boxes_in(&mut self.database.conn()?, room)
    }

    fn neighbour_rooms(&self, owner: i32, but: i32) -> Result<Vec<NeighbourRoom>, StoreError> {
        commons::rooms(&mut self.database.conn()?, owner, but)
    }

    fn owner_of(&self, room: i32) -> Result<Option<i32>, StoreError> {
        commons::owner_of(&mut self.database.conn()?, room)
    }

    fn shared(&self, of: SharedId) -> Result<Vec<SharedValue>, StoreError> {
        commons::shared(&mut self.database.conn()?, of)
    }

    fn networks_of(&self, user: i32) -> Result<Networks, StoreError> {
        link::of(&mut self.database.conn()?, user)
    }

    fn found_network(&self, user: i32, name: &str) -> Result<i32, StoreError> {
        link::found(&mut self.database.conn()?, user, name)
    }

    fn rename_network(&self, network: i32, name: &str) -> Result<(), StoreError> {
        link::rename(&mut self.database.conn()?, network, name)
    }

    fn dissolve_network(&self, network: i32) -> Result<(), StoreError> {
        link::dissolve(&mut self.database.conn()?, network)
    }

    fn connect_link(&self, user: i32, set: &Endpoint) -> Result<Networks, StoreError> {
        link::connect(&mut self.database.conn()?, user, set)
    }

    fn room_name(&self, room: i32) -> Result<Option<String>, StoreError> {
        link::room_name(&mut self.database.conn()?, room)
    }

    fn bots_in(&self, room: i32) -> Result<Vec<Lodger>, StoreError> {
        bots::in_room(&mut self.database.conn()?, room)
    }

    fn bots_of(&self, user: i32) -> Result<Vec<Bot>, StoreError> {
        bots::of_user(&mut self.database.conn()?, user)
    }

    fn put_bot(&self, room: i32, lodger: &Lodger) -> Result<(), StoreError> {
        bots::put(&mut self.database.conn()?, room, lodger)
    }

    fn put_bot_away(&self, bot: &Bot) -> Result<(), StoreError> {
        bots::put_away(&mut self.database.conn()?, bot)
    }

    fn delete_bots(&self, bots: &[BotId]) -> Result<(), StoreError> {
        bots::delete(&mut self.database.conn()?, bots)
    }

    fn serves(&self) -> Result<Vec<Serve>, StoreError> {
        bots::serves(&mut self.database.conn()?)
    }

    fn pets_in(&self, room: i32, fauna: &Fauna) -> Result<Vec<Lodging>, StoreError> {
        pets::in_room(&mut self.database.conn()?, room, fauna)
    }

    fn pets_of(&self, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError> {
        pets::of_user(&mut self.database.conn()?, user, fauna)
    }

    fn pets_out(&self, user: i32) -> Result<Vec<Whereabouts>, StoreError> {
        pets::whereabouts(&mut self.database.conn()?, user)
    }

    fn put_pet(&self, room: i32, lodging: &Lodging) -> Result<(), StoreError> {
        pets::put(&mut self.database.conn()?, room, lodging)
    }

    fn put_pet_away(&self, pet: &Pet) -> Result<(), StoreError> {
        pets::put_away(&mut self.database.conn()?, pet)
    }

    fn delete_pets(&self, pets: &[PetId]) -> Result<(), StoreError> {
        pets::delete(&mut self.database.conn()?, pets)
    }

    fn fauna(&self) -> Result<Fauna, StoreError> {
        pets::fauna(&mut self.database.conn()?)
    }

    fn texts(&self) -> Result<HashMap<String, String>, StoreError> {
        let rows: Vec<(String, String)> = self
            .database
            .conn()?
            .exec("SELECT `key`, `value` FROM emulator_texts", ())?;
        Ok(rows.into_iter().collect())
    }

    fn words(&self) -> Result<Vec<Word>, StoreError> {
        chat::words(&mut self.database.conn()?)
    }

    fn bubbles(&self) -> Result<Vec<Bubble>, StoreError> {
        chat::bubbles(&mut self.database.conn()?)
    }

    fn banned_words(&self, room: i32) -> Result<Vec<String>, StoreError> {
        chat::banned_words(&mut self.database.conn()?, room)
    }

    fn log(&self, entry: &Entry) -> Result<(), StoreError> {
        chat::log(&mut self.database.conn()?, entry)
    }

    fn mute(&self, user: i32, until: i64) -> Result<(), StoreError> {
        chat::mute(&mut self.database.conn()?, user, until)
    }

    fn ignore(&self, user: i32, other: i32, no_longer: Option<i32>) -> Result<(), StoreError> {
        chat::ignore(&mut self.database.conn()?, user, other, no_longer)
    }

    fn stop_ignoring(&self, user: i32, other: i32) -> Result<(), StoreError> {
        chat::stop_ignoring(&mut self.database.conn()?, user, other)
    }

    fn choose_bubble(
        &self,
        user: i32,
        bubble: i32,
        text_size: Option<i32>,
    ) -> Result<(), StoreError> {
        chat::choose_bubble(&mut self.database.conn()?, user, bubble, text_size)
    }

    fn ranks(&self) -> Result<Ranks, StoreError> {
        accounts::ranks(&mut self.database.conn()?)
    }

    fn log_command(&self, entry: &command::Entry) -> Result<(), StoreError> {
        commands::log(&mut self.database.conn()?, entry)
    }

    fn block_alerts(&self, user: i32, are_blocked: bool) -> Result<(), StoreError> {
        accounts::block_alerts(&mut self.database.conn()?, user, are_blocked)
    }

    fn ignore_bots(&self, user: i32, are_ignored: bool) -> Result<(), StoreError> {
        accounts::ignore_bots(&mut self.database.conn()?, user, are_ignored)
    }

    fn ignore_pets(&self, user: i32, are_ignored: bool) -> Result<(), StoreError> {
        accounts::ignore_pets(&mut self.database.conn()?, user, are_ignored)
    }

    fn keep_pet_respects(&self, user: i32, left: i32) -> Result<(), StoreError> {
        accounts::keep_pet_respects(&mut self.database.conn()?, user, left)
    }

    fn entered(&self, room: i32, user: i32, at: i64) -> Result<(), StoreError> {
        rooms::entered(&mut self.database.conn()?, room, user, at)
    }

    fn left(&self, room: i32, user: i32, came_at: i64, now: i64) -> Result<(), StoreError> {
        rooms::left(&mut self.database.conn()?, room, user, came_at, now)
    }

    fn visitors(&self, room: i32, except: i32, since: i64) -> Result<Vec<Visitor>, StoreError> {
        rooms::visitors(&mut self.database.conn()?, room, except, since)
    }

    fn set_max_users(&self, room: i32, max_users: i32) -> Result<(), StoreError> {
        rooms::set_max_users(&mut self.database.conn()?, room, max_users)
    }

    fn allow_diagonals(&self, room: i32, are_allowed: bool) -> Result<(), StoreError> {
        rooms::allow_diagonals(&mut self.database.conn()?, room, are_allowed)
    }
    fn count_people(&self, room: i32, people: i32) -> Result<(), StoreError> {
        rooms::count_people(&mut self.database.conn()?, room, people)
    }

    fn count_rooms(&self, owner: i32) -> Result<i32, StoreError> {
        estate::count(&mut self.database.conn()?, owner)
    }

    fn create_room(&self, room: &NewRoom, now: i64) -> Result<i32, StoreError> {
        estate::create(&mut self.database.conn()?, room, now)
    }

    fn end_loans(&self, room: i32) -> Result<(), StoreError> {
        estate::end_loans(&mut self.database.conn()?, room)
    }

    fn delete_room(&self, room: i32) -> Result<(), StoreError> {
        estate::delete(&mut self.database.conn()?, room)
    }

    fn classify_room(&self, room: i32, category: i32, trade_mode: i32) -> Result<(), StoreError> {
        estate::classify(&mut self.database.conn()?, room, category, trade_mode)
    }

    fn set_room(&self, room: &RoomRecord) -> Result<(), StoreError> {
        settings::save(&mut self.database.conn()?, room)
    }

    fn like_room(&self, room: i32, user: i32) -> Result<(), StoreError> {
        estate::like(&mut self.database.conn()?, room, user)
    }

    fn right_holders(&self, room: i32) -> Result<Vec<Named>, StoreError> {
        regime::right_holders(&mut self.database.conn()?, room)
    }

    fn give_rights(&self, room: i32, user: i32) -> Result<(), StoreError> {
        regime::give_rights(&mut self.database.conn()?, room, user)
    }

    fn take_rights(&self, room: i32, user: i32) -> Result<bool, StoreError> {
        regime::take_rights(&mut self.database.conn()?, room, user)
    }

    fn take_all_rights(&self, room: i32) -> Result<Vec<i32>, StoreError> {
        regime::take_all_rights(&mut self.database.conn()?, room)
    }

    fn banned_from(&self, room: i32, now: i64) -> Result<Vec<Named>, StoreError> {
        regime::banned(&mut self.database.conn()?, room, now)
    }

    fn ban_from(&self, room: i32, user: i32, until: i64) -> Result<(), StoreError> {
        regime::ban(&mut self.database.conn()?, room, user, until)
    }

    fn pardon(&self, room: i32, user: i32) -> Result<(), StoreError> {
        regime::pardon(&mut self.database.conn()?, room, user)
    }

    fn rank_of(&self, user: i32) -> Result<Option<i32>, StoreError> {
        regime::rank_of(&mut self.database.conn()?, user)
    }

    fn friend(&self, user: i32, friend: i32) -> Result<Option<String>, StoreError> {
        regime::friend(&mut self.database.conn()?, user, friend)
    }

    fn set_home(&self, user: i32, room: i32) -> Result<(), StoreError> {
        estate::set_home(&mut self.database.conn()?, user, room)
    }

    fn set_favourite(&self, user: i32, room: i32, is_one: bool) -> Result<(), StoreError> {
        estate::set_favourite(&mut self.database.conn()?, user, room, is_one)
    }

    fn directory(&self) -> Result<Directory, StoreError> {
        navigator::directory(&mut self.database.conn()?)
    }

    fn shelf(&self, which: &Shelf, seeker: &Seeker) -> Result<Vec<Listing>, StoreError> {
        navigator::shelf(&mut self.database.conn()?, which, seeker)
    }

    fn welcoming(
        &self,
        rooms: &[i32],
        categories: &[i32],
        user: i32,
        now: i64,
    ) -> Result<Option<i32>, StoreError> {
        navigator::welcoming(&mut self.database.conn()?, rooms, categories, user, now)
    }

    fn keep_window(&self, user: i32, window: &Window) -> Result<(), StoreError> {
        navigator::keep_window(&mut self.database.conn()?, user, window)
    }

    fn keep_block(&self, user: i32, block: &str, shown: Shown) -> Result<(), StoreError> {
        navigator::keep_block(&mut self.database.conn()?, user, block, shown)
    }

    fn keep_search(&self, user: i32, view: &str, text: &str) -> Result<i32, StoreError> {
        navigator::keep_search(&mut self.database.conn()?, user, view, text)
    }

    fn forget_search(&self, user: i32, search: i32) -> Result<(), StoreError> {
        navigator::forget_search(&mut self.database.conn()?, user, search)
    }
}
