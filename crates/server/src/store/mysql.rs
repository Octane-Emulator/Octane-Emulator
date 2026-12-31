//! [`Store`] over the database the Java emulator uses.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use ::mysql::TxOpts;
use octane_game::furniture::highscore::Marking;
use octane_game::furniture::wired::{SharedId, WebKeys};
use octane_game::furniture::{Lights, Record};
use octane_game::room::bot::{Bot, BotId, Lodger, Serve};
use octane_game::room::pet::{Lodging, Pet, PetId};
use octane_game::room::profile::Gender;
use octane_game::{Face, Item, ItemId, Plant, Results, VariableEntry};
use octane_persistence::{Database, PoolUse, PooledConn, Prepared};
use octane_session::Ticket;

use super::{Caller, Change, Login, Store, StoreError};
use crate::account::{Ban, Ranks, table as accounts};
use crate::achievement::{Achievement, Advance, Due, Step, table as achievements};
use crate::bot::{Visitor, table as bots};
use crate::bundle::{ForSale, Sale, Sold, table as bundles};
use crate::camera::{Exposure, Purchase, table as camera};
use crate::chat::{Bubble, Entry, Word, table as chat};
use crate::chest::Emptied;
use crate::clothing::{Cloth, table as clothing};
use crate::club::payday::{Payday, Payment};
use crate::club::{Choice, Joined, Joining, Limits, table as club};
use crate::collectible::{
    Collector, Gains, Handover, Outfit, Product, Relic, StampOffer, Way, WornOutfit,
    table as collectibles,
};
use crate::command::{self, table as commands};
use crate::commons::{NeighbourRoom, SharedValue, table as commons};
use crate::config::Config;
use crate::craft::{Made, Making, Recipes, table as crafts};
use crate::effect::{Gift as EffectGift, Given, table as effect};
use crate::friend::letter::{Conversation, Draft, Letter, Waiting};
use crate::friend::{
    Asker, Friend, Person, Prospect, Whom, post_table as letters, table as friends,
};
use crate::furniture::letting::{Let, Tenancy};
use crate::furniture::rental::{Extended, Extension};
use crate::furniture::{Article, Haul, Remains, StoredItem, plants, table as furniture};
use crate::games::{boards, table as games};
use crate::habbicon::table as habbicons;
use crate::house::{House, Settings};
use crate::link::{Endpoint, Networks, table as link};
use crate::market::{
    CollectibleErrand, CollectibleUpshot, Errand, Lot, MarketCare, Offer, Posting, PrivateOffer,
    Recall, Search, Stats, Upshot, table as market,
};
use crate::music::{Pause, Song, table as music};
use crate::navigator::{
    Directory, Listing, Saved, Seeker, Shelf, Shown, Window, table as navigator,
};
use crate::pet::{Fauna, Unpacking, Whereabouts, table as pets};
use crate::poll::{Earned, Finish, Polls, Reply, table as poll};
use crate::prize::Present;
use crate::promise::{Kept, Look, Seen, table as promises};
use crate::purse::{Booked, Booking, Currency, Verdict, table as money};
use crate::quest::{self, Completion, Pursuit, Quest, table as quests};
use crate::recycler::{Exchange, Exchanged, Opened, Prize, table as recycling};
use crate::room::estate::{NewRoom, table as estate};
use crate::room::regime::{Named, table as regime};
use crate::room::settings::table as settings;
use crate::room::{RoomRecord, Standing, Surface, table as rooms};
use crate::shop::{
    Addressee, Assortment, Bargain, Dealings, Order, Outcome, Parcel, Receipt, Struck, Unwrapped,
    table as shop, till,
};
use crate::soundboard::{PadDraft, PadVerdict, Pressers, Sound, table as soundboard};
use crate::talent::{Climb, Rewards, StoredLevel, table as talents};
use crate::task::{Effort, OnDay, Task, table as tasks};
use crate::track::edit::Edit;
use crate::track::{Paid, Times, Track, table as tracks};
use crate::trade::{self, Deal};
use crate::video::table as video;
use crate::voucher::{Redeemed, Redemption, Validity, Voucher, table as vouchers};
use crate::wheel::{Balance, Slice, Spin, Wheel, Winner, table as wheel};
use crate::wired::api::boxes;
use crate::wired::{Masks, Remembered, RememberedTable, table as wired};

/// Answers from the hotel's database.
#[derive(Debug, Clone)]
pub struct MySqlStore {
    database: Database,
    keep_tickets: bool,
    /// Where the settings are that the database does not have.
    file: Option<PathBuf>,
}

/// How many changes are written down in one transaction. Others wait for the rows of these for as long.
const CHANGES_AT_ONCE: usize = 500;

fn is_of_wired(name: &str) -> bool {
    name.starts_with("wired.") || name.starts_with("hotel.wired.")
}

/// Does away with what is over when the hotel opens, with how often each asks what time it is.
const OVER: [(&str, usize); 7] = [
    ("DELETE FROM room_mutes WHERE ends < ?", 1),
    ("DELETE FROM room_bans WHERE ends < ?", 1),
    (
        "DELETE users_favorite_rooms FROM users_favorite_rooms \
         LEFT JOIN rooms ON room_id = rooms.id WHERE rooms.id IS NULL",
        0,
    ),
    (
        "UPDATE users_effects SET total = total - 1, activation_timestamp = -1 \
         WHERE activation_timestamp + duration < ? AND activation_timestamp > 0 AND duration > 0",
        1,
    ),
    ("DELETE FROM users_effects WHERE total <= 0", 0),
    // Discs in a jukebox that is gone are nowhere. Whoever has them gets them back.
    (
        "UPDATE items AS disc INNER JOIN trax_playlist AS listed ON listed.item_id = disc.id \
         LEFT JOIN items AS jukebox ON jukebox.id = listed.trax_item_id \
         SET disc.room_id = 0 WHERE disc.room_id = -1 AND jukebox.id IS NULL",
        0,
    ),
    (
        "DELETE listed FROM trax_playlist AS listed \
         LEFT JOIN items AS jukebox ON jukebox.id = listed.trax_item_id \
         LEFT JOIN items AS disc ON disc.id = listed.item_id AND disc.room_id = -1 \
         WHERE jukebox.id IS NULL AND disc.id IS NULL",
        0,
    ),
];

impl MySqlStore {
    /// Answers from this database.
    #[must_use]
    pub const fn new(database: Database) -> Self {
        Self {
            database,
            keep_tickets: false,
            file: None,
        }
    }

    /// Takes the settings that the database does not have from this file, when they are read again.
    #[must_use]
    pub fn beside(mut self, file: Option<PathBuf>) -> Self {
        self.file = file;
        self
    }

    /// Notes some changes, all of them or none.
    fn keep_together(&self, changes: &[Change]) -> Result<(), StoreError> {
        let mut conn = self.database.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        for change in changes {
            match change {
                Change::Furniture(room, record) => furniture::put(&mut work, *room, record)?,
                Change::Variable(room, entry) => wired::note_value(&mut work, *room, entry)?,
            }
        }
        Ok(work.commit()?)
    }

    /// Notes of all of these that they are in no room, or of none of them.
    fn put_together_away(&self, items: &[Item]) -> Result<(), StoreError> {
        let mut conn = self.database.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        for item in items {
            furniture::put_away(&mut work, item)?;
        }
        Ok(work.commit()?)
    }

    /// A connection to it.
    #[track_caller]
    pub(crate) fn conn(&self) -> Result<Prepared<PooledConn>, StoreError> {
        Ok(self.database.conn()?)
    }

    /// Leaves tickets good after they have been used, for working on the client. Never on a hotel
    /// with people in it: whoever sees a ticket can then come in as its owner.
    #[must_use]
    pub const fn keeping_tickets(mut self, keep: bool) -> Self {
        self.keep_tickets = keep;
        self
    }

    /// The hotel's settings, by their names. Those about wired have a table of their own, which goes before the other.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    pub fn settings(&self) -> Result<HashMap<String, String>, StoreError> {
        let mut conn = self.database.conn()?;
        let rows: Vec<(String, String)> =
            conn.exec("SELECT `key`, `value` FROM emulator_settings", ())?;
        let mut settings: HashMap<String, String> = rows.into_iter().collect();
        // Those of wired have a table of their own, which a hotel may do without.
        let wired: Result<Vec<(String, String)>, _> =
            conn.exec("SELECT `key`, `value` FROM wired_emulator_settings", ());
        match wired {
            Ok(rows) => settings.extend(rows.into_iter().filter(|(name, _)| is_of_wired(name))),
            Err(error) => tracing::warn!(%error, "there are no settings of wired apart"),
        }
        Ok(settings)
    }

    /// Notes that nobody is in, which is so when the hotel opens, whatever it said when it was last
    /// closed, and does away with what is over by now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    pub fn begin_anew(&self, now: i64) -> Result<(), StoreError> {
        let mut conn = self.database.conn()?;
        conn.exec_drop("UPDATE users SET online = '0' WHERE online = '1'", ())?;
        conn.exec_drop("UPDATE rooms SET users = 0 WHERE users > 0", ())?;
        for (statement, moments) in OVER {
            // None of it counts any more, whether or not it is still there.
            if let Err(error) = conn.exec_drop(statement, vec![now; moments]) {
                tracing::warn!(%error, statement, "what is over by now stays in the database");
            }
        }
        Ok(())
    }
}

impl Store for MySqlStore {
    fn connections(&self) -> PoolUse {
        self.database.in_use()
    }

    fn rules(&self) -> Result<Box<House>, StoreError> {
        let read = self.file.as_deref().map(|file| Config::read(file, true));
        let config = read.transpose().unwrap_or_else(|error| {
            tracing::error!(%error, "only the settings in the database are read again");
            None
        });
        let settings = config.unwrap_or_default().settings(self.settings()?);
        Ok(Box::new(House::new(&Settings::new(settings))))
    }

    fn redeem(&self, ticket: &Ticket, caller: &Caller, now: i64) -> Result<Login, StoreError> {
        let mut conn = self.database.conn()?;
        let Some(user) = accounts::redeem(&mut conn, ticket, self.keep_tickets)? else {
            return Ok(Login::UnknownTicket);
        };
        drop(conn);
        self.admit(user, caller, now)
    }

    fn ban(&self, user: i32, caller: &Caller, now: i64) -> Result<Option<Ban>, StoreError> {
        accounts::ban(&mut self.database.conn()?, user, caller, now)
    }

    fn achievements(&self) -> Result<Vec<Achievement>, StoreError> {
        achievements::all(&mut self.database.conn()?)
    }

    fn achieve(
        &self,
        user: i32,
        achievement: &Achievement,
        due: Due,
    ) -> Result<Option<Advance>, StoreError> {
        achievements::achieve(&mut self.database.conn()?, user, achievement, due)
    }

    fn put_by(&self, user: i32, achievement: &Achievement, step: Step) -> Result<(), StoreError> {
        achievements::put_by(&mut self.database.conn()?, user, achievement, step)
    }

    fn keep_days(&self, user: i32, days: i32) -> Result<(), StoreError> {
        achievements::keep_days(&mut self.database.conn()?, user, days)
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

    fn went_out(&self, user: i32, seconds: i64, now: i64) -> Result<(), StoreError> {
        let mut conn = self.database.conn()?;
        conn.exec_drop(
            "UPDATE users_settings SET online_time = online_time + ? WHERE user_id = ?",
            (seconds.max(0), user),
        )?;
        Ok(conn.exec_drop(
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

    fn book(&self, bookings: &[Booking]) -> Result<Verdict, StoreError> {
        money::book(&mut self.database.conn()?, bookings)
    }

    fn exchange(&self, item: i32, booking: &Booking) -> Result<Verdict, StoreError> {
        money::exchange(&mut self.database.conn()?, item, booking)
    }

    fn assortment(&self) -> Result<Assortment, StoreError> {
        shop::assortment(&mut self.database.conn()?)
    }

    fn talents(&self) -> Result<Vec<StoredLevel>, StoreError> {
        talents::all(&mut self.database.conn()?)
    }

    fn climb(&self, climb: &Climb) -> Result<Option<Rewards>, StoreError> {
        talents::climb(&mut self.database.conn()?, climb)
    }

    fn quests(&self) -> Result<Vec<Quest>, StoreError> {
        quests::all(&mut self.database.conn()?)
    }

    fn keep_quest(&self, user: i32, which: (i32, bool), how: Pursuit) -> Result<(), StoreError> {
        quests::keep(&mut self.database.conn()?, user, which, how)
    }

    fn complete_quest(&self, done: &Completion) -> Result<Option<quest::Rewards>, StoreError> {
        quests::complete(&mut self.database.conn()?, done)
    }

    fn tasks(&self) -> Result<Vec<Task>, StoreError> {
        tasks::all(&mut self.database.conn()?)
    }

    fn keep_task(&self, user: i32, at: OnDay, how: Effort, now: i64) -> Result<(), StoreError> {
        tasks::keep(&mut self.database.conn()?, user, at, how, now)
    }

    fn claim_task(
        &self,
        present: &Present,
        effort: (OnDay, Effort),
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        tasks::claim(&mut self.database.conn()?, present, effort, fauna, now)
    }

    fn tracks(&self) -> Result<Vec<Track>, StoreError> {
        tracks::all(&mut self.database.conn()?)
    }

    fn prizes_taken(&self) -> Result<BTreeMap<(String, String), i32>, StoreError> {
        tracks::taken(&mut self.database.conn()?)
    }

    fn keep_points(
        &self,
        user: i32,
        track: &str,
        points: i32,
        has_paid: bool,
    ) -> Result<(), StoreError> {
        tracks::keep_points(&mut self.database.conn()?, user, track, points, has_paid)
    }

    fn keep_times(&self, user: i32, task: (&str, &str), times: Times) -> Result<(), StoreError> {
        tracks::keep_times(&mut self.database.conn()?, user, task, times)
    }

    fn claim_prize(
        &self,
        present: &Present,
        prize: (&str, &str),
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        tracks::claim(&mut self.database.conn()?, present, prize, fauna, now)
    }

    fn upgrade_track(
        &self,
        user: i32,
        track: &str,
        price: &[Booking],
        points: i32,
    ) -> Result<Paid, StoreError> {
        tracks::upgrade(&mut self.database.conn()?, user, track, price, points)
    }

    fn buy_photo(&self, purchase: &Purchase) -> Result<Option<Receipt>, StoreError> {
        camera::buy(&mut self.database.conn()?, purchase)
    }

    fn publish_photo(
        &self,
        photo: &Exposure,
        price: &[Booking],
    ) -> Result<Option<Vec<Booked>>, StoreError> {
        camera::publish(&mut self.database.conn()?, photo, price)
    }

    fn enter_photo(&self, photo: &Exposure, most: i32) -> Result<bool, StoreError> {
        camera::enter(&mut self.database.conn()?, photo, most)
    }

    fn copy(&self, item: i32) -> Result<Option<StoredItem>, StoreError> {
        furniture::one(&mut self.database.conn()?, item)
    }

    fn edit_track(&self, edit: &Edit, now: i64) -> Result<bool, StoreError> {
        tracks::edit(&mut self.database.conn()?, edit, now)
    }

    fn see_promise(&self, look: &Look) -> Result<Seen, StoreError> {
        promises::see(&mut self.database.conn()?, look)
    }

    fn take_back_promise(&self, item: i32) -> Result<bool, StoreError> {
        promises::take_back(&mut self.database.conn()?, item)
    }

    fn keep_promises(&self, reached: (i32, i32, i32), now: i64) -> Result<Vec<Kept>, StoreError> {
        promises::kept(&mut self.database.conn()?, reached, now)
    }

    fn engrave(&self, item: i32, state: &str) -> Result<(), StoreError> {
        promises::engrave(&mut self.database.conn()?, item, state)
    }

    fn hand_on_promise(&self, item: i32, state: Option<&str>) -> Result<(), StoreError> {
        promises::hand_on(&mut self.database.conn()?, item, state)
    }

    fn join_club(&self, joining: &Joining) -> Result<Joined, StoreError> {
        club::join(&mut self.database.conn()?, joining)
    }

    fn leave_club(&self, user: i32, limits: Limits, now: i64) -> Result<(), StoreError> {
        club::leave(&mut self.database.conn()?, user, limits, now)
    }

    fn spent_since_payday(&self, user: i32, payday: &Payday) -> Result<i32, StoreError> {
        club::spent(&mut self.database.conn()?, user, payday)
    }

    fn hold_payday(&self, payday: &Payday, next: &str, now: i64) -> Result<Vec<i32>, StoreError> {
        club::hold_payday(&mut self.database.conn()?, payday, next, now)
    }

    fn fetch_paydays(&self, user: i32) -> Result<Vec<Payment>, StoreError> {
        club::fetch(&mut self.database.conn()?, user)
    }

    fn give_club_gift(&self, choice: &Choice) -> Result<Option<Vec<StoredItem>>, StoreError> {
        club::give(&mut self.database.conn()?, choice)
    }

    fn voucher(&self, code: &str, user: i32) -> Result<Option<(Voucher, Validity)>, StoreError> {
        vouchers::find(&mut self.database.conn()?, code, user)
    }

    fn take_voucher(&self, redemption: &Redemption, fauna: &Fauna) -> Result<Redeemed, StoreError> {
        vouchers::redeem(&mut self.database.conn()?, redemption, fauna)
    }

    fn dealings(&self, user: i32, deal: i32) -> Result<Dealings, StoreError> {
        shop::dealings(&mut self.database.conn()?, user, deal)
    }

    fn leave_deal(&self, user: i32, deal: i32, state: i32) -> Result<(), StoreError> {
        shop::leave_deal(&mut self.database.conn()?, user, deal, state)
    }

    fn strike(
        &self,
        order: &Order,
        bargain: &Bargain,
        fauna: &Fauna,
    ) -> Result<Struck, StoreError> {
        till::strike(&mut self.database.conn()?, order, bargain, fauna)
    }

    fn inside(&self, room: i32) -> Result<Option<Vec<(i32, i64)>>, StoreError> {
        bundles::inside(&mut self.database.conn()?, room)
    }

    fn buy_room(&self, sale: &Sale) -> Result<Sold, StoreError> {
        bundles::buy(&mut self.database.conn()?, sale)
    }

    fn list_room(&self, listing: &ForSale) -> Result<Option<i32>, StoreError> {
        bundles::list(&mut self.database.conn()?, listing)
    }

    fn bought_by(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        shop::bought_by(&mut self.database.conn()?, user)
    }

    fn newest_seen(&self, user: i32) -> Result<i32, StoreError> {
        shop::newest_seen(&mut self.database.conn()?, user)
    }

    fn buy(&self, order: &Order, fauna: &Fauna) -> Result<Outcome, StoreError> {
        till::buy(&mut self.database.conn()?, order, fauna)
    }

    fn give(&self, order: &Order, parcel: &Parcel, fauna: &Fauna) -> Result<Outcome, StoreError> {
        till::give(&mut self.database.conn()?, order, parcel, fauna)
    }

    fn addressee(
        &self,
        name: &str,
        sender: i32,
        badges: &[String],
    ) -> Result<Option<Addressee>, StoreError> {
        till::addressee(&mut self.database.conn()?, name, sender, badges)
    }

    fn unwrap_gift(
        &self,
        gift: i32,
        owner: i32,
        contents: &[i32],
        money: Option<&Booking>,
    ) -> Result<Option<Unwrapped>, StoreError> {
        till::unwrap(&mut self.database.conn()?, gift, owner, contents, money)
    }

    fn empty_broken(&self, remains: &Remains) -> Result<Option<Vec<StoredItem>>, StoreError> {
        furniture::empty(&mut self.database.conn()?, remains)
    }

    fn let_space(&self, tenancy: &Tenancy) -> Result<Let, StoreError> {
        furniture::let_space(&mut self.database.conn()?, tenancy)
    }

    fn vacate(&self, item: i32, tenant: i32) -> Result<(), StoreError> {
        furniture::vacate(&mut self.database.conn()?, item, tenant)
    }

    fn plants_in(&self, room: i32) -> Result<HashMap<ItemId, Plant>, StoreError> {
        plants::in_room(&mut self.database.conn()?, room)
    }

    fn keep_plant(&self, plant: ItemId, is: Option<Plant>) -> Result<(), StoreError> {
        plants::keep(&mut self.database.conn()?, plant, is)
    }

    fn keep_scores(&self, room: i32, results: &Results) -> Result<(), StoreError> {
        games::keep(&mut self.database.conn()?, room, results)
    }

    fn mark_scores(&self, board: ItemId, marking: &Marking) -> Result<(), StoreError> {
        boards::write(&mut self.database.conn()?, board, marking)
    }

    fn clear_lost_scores(&self) -> Result<(), StoreError> {
        boards::clear_lost(&mut self.database.conn()?)
    }

    fn playlists(&self) -> Result<Vec<(i32, String)>, StoreError> {
        video::all(&mut self.database.conn()?)
    }

    fn add_playlist(&self, number: i32, playlist: &str) -> Result<(), StoreError> {
        video::add(&mut self.database.conn()?, number, playlist)
    }

    fn songs(&self) -> Result<Vec<Song>, StoreError> {
        music::songs(&mut self.database.conn()?)
    }

    fn music_in(&self, room: i32) -> Result<Option<Pause>, StoreError> {
        music::in_room(&mut self.database.conn()?, room)
    }

    fn set_jukebox(&self, room: i32, jukebox: Option<ItemId>) -> Result<(), StoreError> {
        music::set_jukebox(&mut self.database.conn()?, room, jukebox)
    }

    fn keep_song(&self, room: i32, playing: Option<(ItemId, u32)>) -> Result<(), StoreError> {
        music::keep_song(&mut self.database.conn()?, room, playing)
    }

    fn discs_in(&self, jukebox: ItemId) -> Result<Vec<StoredItem>, StoreError> {
        music::discs_in(&mut self.database.conn()?, jukebox)
    }

    fn put_disc(&self, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError> {
        music::put_disc(&mut self.database.conn()?, jukebox, disc)
    }

    fn take_disc(&self, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError> {
        music::take_disc(&mut self.database.conn()?, jukebox, disc)
    }

    fn name_of(&self, user: i32) -> Result<Option<String>, StoreError> {
        Ok(self
            .database
            .conn()?
            .exec_first("SELECT username FROM users WHERE id = ?", (user,))?)
    }

    fn faces(&self, users: &[i32]) -> Result<Vec<Face>, StoreError> {
        wired::faces(&mut self.database.conn()?, users)
    }

    fn web_keys(&self, room: i32) -> Result<Vec<WebKeys>, StoreError> {
        boxes::keys_in(&mut self.database.conn()?, room)
    }

    fn mysteries(&self, colour: Option<&str>) -> Result<Vec<(i32, i32)>, StoreError> {
        furniture::mysteries(&mut self.database.conn()?, colour)
    }

    fn share_out(&self, haul: &Haul) -> Result<Option<[Vec<StoredItem>; 2]>, StoreError> {
        furniture::share_out(&mut self.database.conn()?, haul)
    }

    fn see_newest(&self, user: i32, offer: i32) -> Result<(), StoreError> {
        shop::see_newest(&mut self.database.conn()?, user, offer)
    }

    fn trade(&self, deal: &Deal) -> Result<Verdict, StoreError> {
        trade::table::trade(&mut self.database.conn()?, deal)
    }

    fn allow_trading(&self, user: i32, is_allowed: bool) -> Result<(), StoreError> {
        let (may, locks) = if is_allowed { ("1", 0) } else { ("0", 1) };
        self.database.conn()?.exec_drop(
            "UPDATE users_settings SET can_trade = ?, tradelock_amount = tradelock_amount + ? \
             WHERE user_id = ?",
            (may, locks, user),
        )?;
        Ok(())
    }

    fn offers_of(&self, user: i32) -> Result<Vec<Offer>, StoreError> {
        market::offers_of(&mut self.database.conn()?, user)
    }

    fn search_market(
        &self,
        search: &Search,
        care: &MarketCare,
        now: i64,
    ) -> Result<Vec<Lot>, StoreError> {
        market::search(&mut self.database.conn()?, search, care, now)
    }

    fn market_stats(&self, sprite: i32, poster: &str, now: i64) -> Result<Stats, StoreError> {
        market::stats(&mut self.database.conn()?, sprite, poster, now)
    }

    fn collectible_stats(&self, name: &str, window: i64, now: i64) -> Result<Stats, StoreError> {
        market::collectible_stats(&mut self.database.conn()?, name, window, now)
    }

    fn buy_offer(&self, errand: &Errand) -> Result<Upshot, StoreError> {
        market::buy(&mut self.database.conn()?, errand)
    }

    fn buy_collectible(&self, errand: &CollectibleErrand) -> Result<CollectibleUpshot, StoreError> {
        market::buy_collectible(&mut self.database.conn()?, errand)
    }

    fn post_offers(&self, posting: &Posting) -> Result<Vec<(i32, i32)>, StoreError> {
        market::post(&mut self.database.conn()?, posting)
    }

    fn take_back(&self, user: i32, offers: &[i32]) -> Result<Vec<(i32, Recall)>, StoreError> {
        Ok(market::take_back(&mut self.database.conn()?, user, offers))
    }

    fn collect_sales(
        &self,
        user: i32,
        offers: &[i32],
        earned: (Currency, i32),
    ) -> Result<Option<Booked>, StoreError> {
        market::collect(&mut self.database.conn()?, user, offers, earned)
    }

    fn market_tokens(&self, user: i32) -> Result<i32, StoreError> {
        market::tokens(&mut self.database.conn()?, user)
    }

    fn buy_market_tokens(
        &self,
        user: i32,
        price: i32,
        batch: i32,
    ) -> Result<Option<(i32, Option<Booked>)>, StoreError> {
        market::buy_tokens(&mut self.database.conn()?, user, price, batch)
    }

    fn private_offers(&self, user: i32, now: i64) -> Result<Vec<PrivateOffer>, StoreError> {
        market::private_offers(&mut self.database.conn()?, user, now)
    }

    fn user_called(&self, name: &str) -> Result<Option<(i32, i32)>, StoreError> {
        Ok(self.database.conn()?.exec_first(
            "SELECT id, `rank` FROM users WHERE username = ? LIMIT 1",
            (name,),
        )?)
    }

    fn clothing(&self) -> Result<Vec<Cloth>, StoreError> {
        clothing::all(&mut self.database.conn()?)
    }

    fn recipes(&self) -> Result<Recipes, StoreError> {
        crafts::all(&mut self.database.conn()?)
    }

    fn recycler_prizes(&self) -> Result<Vec<(i32, Prize)>, StoreError> {
        recycling::all(&mut self.database.conn()?)
    }

    fn recycle(&self, exchange: &Exchange) -> Result<Option<Exchanged>, StoreError> {
        recycling::exchange(&mut self.database.conn()?, exchange)
    }

    fn open_box(&self, gift: i32, user: i32, now: i64) -> Result<Opened, StoreError> {
        recycling::open(&mut self.database.conn()?, gift, user, now)
    }

    fn collectible_products(&self) -> Result<Vec<Product>, StoreError> {
        collectibles::products(&mut self.database.conn()?)
    }

    fn collector(&self, user: i32) -> Result<Collector, StoreError> {
        collectibles::collector(&mut self.database.conn()?, user)
    }

    fn raise_score(&self, user: i32, score: i32) -> Result<i32, StoreError> {
        collectibles::raise(&mut self.database.conn()?, user, score)
    }

    fn collect(
        &self,
        user: i32,
        way: &Way,
        delivers: bool,
        now: i64,
    ) -> Result<Option<Gains>, StoreError> {
        collectibles::acquire(&mut self.database.conn()?, user, way, delivers, now)
    }

    fn relics(&self) -> Result<Vec<Relic>, StoreError> {
        collectibles::relics(&mut self.database.conn()?)
    }

    fn stamp_offers(&self) -> Result<Vec<StampOffer>, StoreError> {
        collectibles::stamp_offers(&mut self.database.conn()?)
    }

    fn buy_stamps(
        &self,
        user: i32,
        amount: i32,
        booking: Option<&Booking>,
    ) -> Result<Option<(Option<Booked>, i32)>, StoreError> {
        collectibles::buy_stamps(&mut self.database.conn()?, user, amount, booking)
    }

    fn pass_collectibles_on(
        &self,
        users: (i32, i32),
        booking: Option<&Booking>,
    ) -> Result<Option<Handover>, StoreError> {
        collectibles::pass_on(&mut self.database.conn()?, users, booking)
    }

    fn outfits(&self, user: i32) -> Result<Vec<Outfit>, StoreError> {
        collectibles::outfits(&mut self.database.conn()?, user)
    }

    fn outfit(&self, user: i32) -> Result<Option<WornOutfit>, StoreError> {
        collectibles::outfit(&mut self.database.conn()?, user)
    }

    fn put_on(
        &self,
        user: i32,
        token: i64,
        look: (&str, Gender),
        now: i64,
    ) -> Result<Option<Outfit>, StoreError> {
        collectibles::wear(&mut self.database.conn()?, user, token, look, now)
    }

    fn wheel(&self) -> Result<Wheel, StoreError> {
        wheel::wheel(&mut self.database.conn()?)
    }

    fn wheel_balance(&self, user: i32, day: i32, free: i32) -> Result<Balance, StoreError> {
        wheel::balance(&mut self.database.conn()?, user, day, free)
    }

    fn spin_wheel(&self, spin: &Spin) -> Result<(Balance, Option<Receipt>), StoreError> {
        wheel::spin(&mut self.database.conn()?, spin)
    }

    fn note_winner(&self, user: i32, winner: &Winner, now: i64) -> Result<(), StoreError> {
        wheel::note_winner(&mut self.database.conn()?, user, winner, now)
    }

    fn buy_spin(
        &self,
        booking: &Booking,
        day: i32,
        free: i32,
    ) -> Result<(Balance, Option<Booked>), StoreError> {
        wheel::buy(&mut self.database.conn()?, booking, day, free)
    }

    fn put_slices(&self, slices: &[Slice]) -> Result<Vec<Slice>, StoreError> {
        wheel::put(&mut self.database.conn()?, slices)
    }

    fn polls(&self) -> Result<Polls, StoreError> {
        poll::all(&mut self.database.conn()?)
    }

    fn answer_poll(
        &self,
        user: i32,
        reply: &Reply,
        finish: Option<&Finish>,
    ) -> Result<Option<Earned>, StoreError> {
        poll::answer(&mut self.database.conn()?, user, reply, finish)
    }

    fn decline_poll(&self, user: i32, poll: i32) -> Result<(), StoreError> {
        poll::decline(&mut self.database.conn()?, user, poll)
    }

    fn set_poll(&self, room: i32, poll: i32) -> Result<(), StoreError> {
        poll::put_in(&mut self.database.conn()?, room, poll)
    }

    fn sounds(&self) -> Result<Vec<Sound>, StoreError> {
        soundboard::all(&mut self.database.conn()?)
    }

    fn put_sound(&self, staff: i32, draft: &PadDraft) -> Result<PadVerdict, StoreError> {
        soundboard::put(&mut self.database.conn()?, staff, draft)
    }

    fn order_sounds(&self, staff: i32, ids: &[i32]) -> Result<(), StoreError> {
        soundboard::order(&mut self.database.conn()?, staff, ids)
    }

    fn make_furniture(
        &self,
        user: i32,
        article: i32,
        amount: u8,
    ) -> Result<Vec<StoredItem>, StoreError> {
        furniture::make_several(&mut self.database.conn()?, user, article, amount)
    }

    fn donate(
        &self,
        user: i32,
        article: i32,
        state: &str,
        amount: u16,
    ) -> Result<Vec<StoredItem>, StoreError> {
        furniture::donate(&mut self.database.conn()?, user, article, state, amount)
    }

    fn take_furniture(
        &self,
        user: i32,
        items: &[ItemId],
    ) -> Result<Option<Vec<(i32, Emptied)>>, StoreError> {
        furniture::take_several(&mut self.database.conn()?, user, items)
    }

    fn open_soundboard(&self, room: i32, openness: Pressers) -> Result<(), StoreError> {
        soundboard::open(&mut self.database.conn()?, room, openness)
    }

    fn set_sound_volume(&self, user: i32, volume: i32) -> Result<(), StoreError> {
        soundboard::set_volume(&mut self.database.conn()?, user, volume)
    }

    fn make(&self, making: &Making) -> Result<Made, StoreError> {
        crafts::make(&mut self.database.conn()?, making)
    }

    fn give_effect(&self, gift: &EffectGift) -> Result<Given, StoreError> {
        effect::give(&mut self.database.conn()?, gift)
    }

    fn begin_effect(&self, user: i32, effect: i32, now: i64) -> Result<(), StoreError> {
        effect::begin(&mut self.database.conn()?, user, effect, now)
    }

    fn end_effect(&self, user: i32, effect: i32, since: i64) -> Result<(), StoreError> {
        effect::end(&mut self.database.conn()?, user, effect, since)
    }

    fn redeem_clothing(&self, user: i32, cloth: i32, item: i32) -> Result<bool, StoreError> {
        clothing::redeem(&mut self.database.conn()?, user, cloth, item)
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

    fn keep_up(&self, changes: Vec<Change>) -> Result<(), StoreError> {
        let mut outcome = Ok(());
        for some in changes.chunks(CHANGES_AT_ONCE) {
            // One at a time has the database write to its disk for each, which is what takes long.
            let are_whole = some.iter().all(Change::is_whole);
            if some.len() > 1 && are_whole && self.keep_together(some).is_ok() {
                continue;
            }
            // One that it does not take is no reason to lose the others.
            for change in some {
                outcome = outcome.and(match change {
                    Change::Furniture(room, record) => self.put(*room, record),
                    Change::Variable(room, entry) => self.note_variable(*room, entry.clone()),
                });
            }
        }
        outcome
    }

    fn change_colour(&self, room: i32, item: ItemId, article: i32) -> Result<(), StoreError> {
        Ok(self.database.conn()?.exec_drop(
            "UPDATE items SET item_id = ? WHERE id = ? AND room_id = ?",
            (article, item.get(), room),
        )?)
    }

    fn put_away(&self, item: &Item) -> Result<(), StoreError> {
        furniture::put_away(&mut self.database.conn()?, item)
    }

    fn put_all_away(&self, items: Vec<Item>) -> (Vec<Item>, Result<(), StoreError>) {
        let mut outcome = Ok(());
        let mut away = Vec::with_capacity(items.len());
        for some in items.chunks(CHANGES_AT_ONCE) {
            // One at a time has the database write to its disk for each, which is what takes long.
            if some.len() > 1 && self.put_together_away(some).is_ok() {
                away.extend_from_slice(some);
                continue;
            }
            for item in some {
                match self.put_away(item) {
                    Ok(()) => away.push(item.clone()),
                    Err(error) => outcome = outcome.and(Err(error)),
                }
            }
        }
        (away, outcome)
    }

    fn discard_run_out(
        &self,
        item: ItemId,
        now: i64,
    ) -> Result<Option<(i32, Emptied)>, StoreError> {
        furniture::discard_run_out(&mut self.database.conn()?, item.get(), now)
    }

    fn extend_rent(&self, extension: &Extension) -> Result<Option<Extended>, StoreError> {
        furniture::extend_rent(&mut self.database.conn()?, extension)
    }

    fn dress(&self, user: i32, figure: &str) -> Result<(), StoreError> {
        accounts::dress(&mut self.database.conn()?, user, figure)
    }

    fn discard(&self, item: ItemId) -> Result<(), StoreError> {
        furniture::discard(&mut self.database.conn()?, item.get())
    }

    fn wire(&self, item: ItemId, setup: &str) -> Result<(), StoreError> {
        furniture::wire(&mut self.database.conn()?, item, setup)
    }

    fn variables_in(&self, room: i32) -> Result<Vec<Remembered>, StoreError> {
        wired::in_room(&mut self.database.conn()?, room)
    }

    fn tables_in(
        &self,
        room: i32,
        variable: Option<ItemId>,
    ) -> Result<Vec<RememberedTable>, StoreError> {
        wired::tables(&mut self.database.conn()?, room, variable)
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

    fn answers(&self) -> Result<Vec<(String, String)>, StoreError> {
        bots::answers(&mut self.database.conn()?)
    }

    fn pets_in(&self, room: i32, fauna: &Fauna) -> Result<Vec<Lodging>, StoreError> {
        pets::in_room(&mut self.database.conn()?, room, fauna)
    }

    fn pets_of(&self, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError> {
        pets::of_user(&mut self.database.conn()?, user, fauna)
    }

    fn unpack(
        &self,
        unpacking: &Unpacking,
        fauna: &Fauna,
    ) -> Result<Option<(Pet, Option<StoredItem>)>, StoreError> {
        pets::unpack(&mut self.database.conn()?, unpacking, fauna)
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

    fn delete_furniture(&self, items: &[ItemId]) -> Result<(), StoreError> {
        let mut conn = self.database.conn()?;
        for some in items.chunks(CHANGES_AT_ONCE) {
            let mut work = conn.transaction(TxOpts::default())?;
            work.exec_batch(
                "DELETE FROM items WHERE id = ? AND room_id <= 0",
                some.iter().map(|item| (item.get(),)),
            )?;
            work.commit()?;
        }
        Ok(())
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

    fn leads_to(&self, item: ItemId) -> Result<Option<(i32, ItemId)>, StoreError> {
        let to = furniture::leads_to(&mut self.database.conn()?, item.get())?;
        Ok(to.map(|(room, item)| (room, ItemId::new(item))))
    }

    fn another_hopper(&self, item: ItemId, kind: i32) -> Result<Option<(i32, ItemId)>, StoreError> {
        let to = furniture::another_hopper(&mut self.database.conn()?, item.get(), kind)?;
        Ok(to.map(|(room, item)| (room, ItemId::new(item))))
    }

    fn relink(&self, one: ItemId, other: ItemId) -> Result<Vec<ItemId>, StoreError> {
        let left = furniture::relink(&mut self.database.conn()?, one.get(), other.get())?;
        Ok(left.into_iter().map(ItemId::new).collect())
    }

    fn lights(&self, room: i32) -> Result<Lights, StoreError> {
        furniture::lights(&mut self.database.conn()?, room)
    }

    fn light(&self, room: i32, lights: &Lights) -> Result<(), StoreError> {
        furniture::light(&mut self.database.conn()?, room, lights)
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

    fn askers(&self, user: i32) -> Result<Vec<Asker>, StoreError> {
        friends::askers(&mut self.database.conn()?, user)
    }

    fn prospect(&self, whom: &Whom, asker: i32) -> Result<Option<Prospect>, StoreError> {
        friends::prospect(&mut self.database.conn()?, whom, asker)
    }

    fn ask_for_friendship(&self, asker: i32, user: i32) -> Result<(), StoreError> {
        friends::ask(&mut self.database.conn()?, asker, user)
    }

    fn befriend(&self, asker: i32, acceptor: i32, now: i64) -> Result<bool, StoreError> {
        friends::befriend(&mut self.database.conn()?, asker, acceptor, now)
    }

    fn friend_in(&self, user: i32, other: i32) -> Result<Option<Friend>, StoreError> {
        friends::friend_in(&mut self.database.conn()?, user, other)
    }

    fn forget_requests(&self, one: i32, other: i32) -> Result<(), StoreError> {
        friends::forget_requests(&mut self.database.conn()?, one, other)
    }

    fn forget_all_requests(&self, user: i32) -> Result<(), StoreError> {
        friends::forget_all_requests(&mut self.database.conn()?, user)
    }

    fn unfriend(&self, one: i32, other: i32) -> Result<(), StoreError> {
        friends::unfriend(&mut self.database.conn()?, one, other)
    }

    fn set_relation(&self, user: i32, friend: i32, relation: i32) -> Result<(), StoreError> {
        friends::set_relation(&mut self.database.conn()?, user, friend, relation)
    }

    fn move_friend(&self, user: i32, friend: i32, heading: i32) -> Result<(), StoreError> {
        friends::move_friend(&mut self.database.conn()?, user, friend, heading)
    }

    fn add_heading(&self, user: i32, name: &str) -> Result<i32, StoreError> {
        friends::add_heading(&mut self.database.conn()?, user, name)
    }

    fn rename_heading(&self, user: i32, heading: i32, name: &str) -> Result<(), StoreError> {
        friends::rename_heading(&mut self.database.conn()?, user, heading, name)
    }

    fn drop_heading(&self, user: i32, heading: i32) -> Result<(), StoreError> {
        friends::drop_heading(&mut self.database.conn()?, user, heading)
    }

    fn people_called(&self, beginning: &str, most: u32) -> Result<Vec<Person>, StoreError> {
        friends::people_called(&mut self.database.conn()?, beginning, most)
    }

    fn bring_letters_along(&self, user: i32) -> Result<(), StoreError> {
        letters::bring_along(&mut self.database.conn()?, user)
    }

    fn conversations(&self, user: i32) -> Result<Vec<Conversation>, StoreError> {
        letters::conversations(&mut self.database.conn()?, user)
    }

    fn members(&self, conversation: i32) -> Result<Vec<i32>, StoreError> {
        letters::members(&mut self.database.conn()?, conversation)
    }

    fn letters(
        &self,
        conversation: i32,
        user: i32,
        before: i32,
        most: i32,
    ) -> Result<Vec<Letter>, StoreError> {
        letters::letters(&mut self.database.conn()?, conversation, user, before, most)
    }

    fn write_to(&self, user: i32, draft: &Draft, now: i64) -> Result<Letter, StoreError> {
        letters::write_to(&mut self.database.conn()?, user, draft, now)
    }

    fn write_in(&self, conversation: i32, draft: &Draft, now: i64) -> Result<Letter, StoreError> {
        letters::write_in(&mut self.database.conn()?, conversation, draft, now)
    }

    fn mark_read(&self, conversation: i32, user: i32, letter: i32) -> Result<bool, StoreError> {
        letters::mark_read(&mut self.database.conn()?, conversation, user, letter)
    }

    fn throw_away_old_letters(&self) -> Result<bool, StoreError> {
        letters::throw_away_old(&mut self.database.conn()?)
    }

    fn log_letter(&self, from: i32, to: i32, text: &str, now: i64) -> Result<(), StoreError> {
        letters::log(&mut self.database.conn()?, from, to, text, now)
    }

    fn keep_letter(&self, user: i32, from: i32, text: &str, now: i64) -> Result<(), StoreError> {
        letters::keep_for(&mut self.database.conn()?, user, from, text, now)
    }

    fn hand_over(&self, user: i32) -> Result<Vec<Waiting>, StoreError> {
        letters::hand_over(&mut self.database.conn()?, user)
    }

    fn ranks(&self) -> Result<Ranks, StoreError> {
        accounts::ranks(&mut self.database.conn()?)
    }

    fn log_command(&self, entry: &command::Entry) -> Result<(), StoreError> {
        commands::log(&mut self.database.conn()?, entry)
    }

    fn keep_tags(&self, user: i32, tags: &[String]) -> Result<(), StoreError> {
        accounts::keep_tags(&mut self.database.conn()?, user, tags)
    }

    fn block_alerts(&self, user: i32, are_blocked: bool) -> Result<(), StoreError> {
        accounts::block_alerts(&mut self.database.conn()?, user, are_blocked)
    }

    fn keep_menu(&self, user: i32, menu: &str, are_whispers_off: bool) -> Result<(), StoreError> {
        accounts::keep_menu(&mut self.database.conn()?, user, menu, are_whispers_off)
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
    fn hide_wired(&self, room: i32, are_hidden: bool) -> Result<(), StoreError> {
        rooms::hide_wired(&mut self.database.conn()?, room, are_hidden)
    }

    fn set_roller_speed(&self, room: i32, speed: i32) -> Result<(), StoreError> {
        rooms::set_roller_speed(&mut self.database.conn()?, room, speed)
    }

    fn put_paper(
        &self,
        room: i32,
        paper: (Surface, &str),
        spent: Option<(i32, i32)>,
    ) -> Result<bool, StoreError> {
        rooms::put_paper(&mut self.database.conn()?, room, paper, spent)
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

    fn set_wired_rules(&self, room: i32, masks: Masks, timezone: &str) -> Result<(), StoreError> {
        wired::set_rules(&mut self.database.conn()?, room, masks, timezone)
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

    fn give_first_searches(&self, user: i32) -> Result<Vec<Saved>, StoreError> {
        navigator::give_first_searches(&mut self.database.conn()?, user)
    }

    fn forget_search(&self, user: i32, search: i32) -> Result<(), StoreError> {
        navigator::forget_search(&mut self.database.conn()?, user, search)
    }
}

impl MySqlStore {
    /// Lets this user in, unless they are banned.
    pub(crate) fn admit(&self, user: i32, caller: &Caller, now: i64) -> Result<Login, StoreError> {
        let mut conn = self.database.conn()?;
        if let Some(ban) = accounts::ban(&mut conn, user, caller, now)? {
            return Ok(Login::Banned(ban));
        }
        let mut account = accounts::find(&mut conn, user, now)?;
        if account.is_none() {
            tracing::error!(
                user,
                "has a rank that is not in permission_ranks, so they are not let in"
            );
        }
        if let Some(account) = &mut account {
            // It is no reason to keep somebody out.
            account.icons = habbicons::album(&mut conn, user)
                .inspect_err(|error| tracing::error!(user, %error, "habbicons cannot be read"))
                .ok()
                .map(Box::new);
        }
        Ok(account.map_or(Login::UnknownTicket, |account| {
            Login::Known(Box::new(account))
        }))
    }
}
