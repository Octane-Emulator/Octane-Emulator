//! What the hotel asks of its database.
//!
//! [`Store`] is every question there is. [`MySqlStore`] answers them from the database the Java
//! emulator uses, unchanged; the tests answer them from memory.
//!
//! An answer takes as long as the database does, so nothing that a client or a room is waiting for
//! may ask: [`Desk`] does, on threads of its own. The questions
//! themselves are kept with what they are about, in the `table` module of each.

mod change;
mod columns;
mod desk;
mod mysql;

use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;

use octane_game::furniture::highscore::Marking;
use octane_game::furniture::wired::{SharedId, WebKeys};
use octane_game::furniture::{Lights, Record};
use octane_game::room::bot::{Bot, BotId, Lodger, Serve};
use octane_game::room::pet::{Lodging, Pet, PetId};
use octane_game::room::profile::Gender;
use octane_game::{Face, Item, ItemId, Plant, Results, VariableEntry};
use octane_session::Ticket;

pub use self::change::Change;
pub(crate) use self::columns::{Columns, escaped};
pub use self::desk::{ALONE, Desk, Errands, Failure};
pub use self::mysql::MySqlStore;
use crate::account::{Account, Ban, Ranks};
use crate::achievement::{Achievement, Advance, Due, Step};
use crate::badge::records::BadgeRecords;
use crate::bot::Visitor;
use crate::bundle::{ForSale, Sale, Sold};
use crate::calendar::records::CalendarRecords;
use crate::camera::{Exposure, Purchase};
use crate::chat::records::WordRecords;
use crate::chat::{Bubble, Entry, Word};
use crate::chest::Emptied;
use crate::chest::records::ChestRecords;
use crate::cinema::records::CinemaRecords;
use crate::clothing::Cloth;
use crate::club::payday::{Payday, Payment};
use crate::club::{Choice, Joined, Joining, Limits};
use crate::collectible::{
    Collector, Gains, Handover, Outfit, Product, Relic, StampOffer, Way, WornOutfit,
};
use crate::command;
use crate::commons::{NeighbourRoom, SharedValue};
use crate::composer::records::ComposerRecords;
use crate::contest::records::ContestRecords;
use crate::craft::{Made, Making, Recipes};
use crate::earnings::records::EarningsRecords;
use crate::effect::{Gift as EffectGift, Given};
use crate::emblem::records::EmblemRecords;
use crate::event::records::EventRecords;
use crate::finery::records::FineryRecords;
use crate::friend::letter::{Conversation, Draft, Letter, Waiting};
use crate::friend::{Asker, Friend, Person, Prospect, Whom};
use crate::front::records::FrontRecords;
use crate::furniture::letting::{Let, Tenancy};
use crate::furniture::rental::{Extended, Extension};
use crate::furniture::{Article, Haul, Remains, StoredItem};
use crate::livecam::records::LivecamRecords;
use octane_persistence::PoolUse;

use crate::goal::records::GoalRecords;
use crate::guide::records::GuideRecords;
use crate::guild::forum::records::ForumRecords;
use crate::guild::invitation::records::InvitationRecords;
use crate::guild::records::GuildRecords;
use crate::habbicon::records::HabbiconRecords;
use crate::handout::records::PrizeRecords;
use crate::house::House;
use crate::housekeeping::records::HousekeepingRecords;
use crate::insignia::records::InsigniaRecords;
use crate::lending::records::LoanRecords;
use crate::likeness::records::LikenessRecords;
use crate::link::{Endpoint, Networks};
use crate::looks::records::LooksRecords;
use crate::market::{
    CollectibleErrand, CollectibleUpshot, Errand, Lot, MarketCare, Offer, Posting, PrivateOffer,
    Recall, Search, Stats, Upshot,
};
use crate::mention::records::MentionRecords;
use crate::moderation::records::ModerationRecords;
use crate::music::{Pause, Song};
use crate::naming::records::NamingRecords;
use crate::navigator::{Directory, Listing, Saved, Seeker, Shelf, Shown, Window};
use crate::newcomer::records::NewcomerRecords;
use crate::permission::records::PermissionRecords;
use crate::pet::records::NurseryRecords;
use crate::pet::{Fauna, Unpacking, Whereabouts};
use crate::poll::{Earned, Finish, Polls, Reply};
use crate::prize::Present;
use crate::prize::owed::OwedRecords;
use crate::profile::records::ProfileRecords;
use crate::promise::{Kept, Look, Seen};
use crate::purse::{Booked, Booking, Currency, Verdict};
use crate::quest::{self, Completion, Pursuit, Quest};
use crate::raid::records::RaidRecords;
use crate::rcon::bounty::BountyRecords;
use crate::rcon::records::RconRecords;
use crate::reception::records::ReceptionRecords;
use crate::recycler::{Exchange, Exchanged, Opened, Prize};
use crate::refit::records::RefitRecords;
use crate::respect::records::RespectRecords;
use crate::returning::records::ReturnRecords;
use crate::room::estate::NewRoom;
use crate::room::redrawing::PlanRecords;
use crate::room::regime::Named;
use crate::room::{RoomRecord, Standing, Surface};
use crate::shop::{
    Addressee, Assortment, Bargain, Dealings, Order, Outcome, Parcel, Receipt, Struck, Unwrapped,
};
use crate::soundboard::{PadDraft, PadVerdict, Pressers, Sound};
use crate::standing::records::StandingRecords;
use crate::studio::records::StudioRecords;
use crate::sundry::records::SundryRecords;
use crate::talent::{Climb, Rewards, StoredLevel};
use crate::task::{Effort, OnDay, Task};
use crate::track::edit::Edit;
use crate::track::{Paid, Times, Track};
use crate::trade::Deal;
use crate::treasure::records::TreasureRecords;
use crate::voucher::{Redeemed, Redemption, Validity, Voucher};
use crate::website::records::WebsiteRecords;
use crate::wheel::{Balance, Slice, Spin, Wheel, Winner};
use crate::wired::{Masks, Remembered, RememberedTable};

/// Where somebody is calling from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// Their address.
    pub address: IpAddr,
    /// What the client says its machine is, or nothing if it has not yet.
    pub machine: String,
}

/// How a login went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// The ticket is nobody's.
    UnknownTicket,
    /// It is somebody's who is not let in.
    Banned(Ban),
    /// Here they are.
    Known(Box<Account>),
}

/// Why the database could not answer.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// It could not be reached, or refused the question.
    #[error("the database did not answer: {0}")]
    Database(#[from] octane_persistence::DatabaseError),
    /// A column is missing or holds something other than it should.
    #[error("the column `{column}` cannot be used: {problem}")]
    Column {
        /// Which column.
        column: &'static str,
        /// What is wrong with it.
        problem: String,
    },
    /// Whoever was looking it up gave up, which is a fault of ours.
    #[error("the lookup panicked")]
    Panicked,
}

/// The code of the error that there is no such table.
const NO_SUCH_TABLE: u16 = 1146;

/// What a table says, or `None` when there is no such table, as in hotels whose database is older than it.
pub(crate) fn if_there<T>(said: Result<T, ::mysql::Error>) -> Result<Option<T>, StoreError> {
    match said {
        Err(::mysql::Error::MySqlError(error)) if error.code == NO_SUCH_TABLE => Ok(None),
        said => Ok(Some(said?)),
    }
}

/// The code of the error that a table has no such column.
const NO_SUCH_COLUMN: u16 = 1054;

/// What came of a question about a column, or `None` when there is no such column, as in hotels whose database is older
/// than it.
pub(crate) fn if_known<T>(said: Result<T, ::mysql::Error>) -> Result<Option<T>, StoreError> {
    match said {
        Err(::mysql::Error::MySqlError(error)) if error.code == NO_SUCH_COLUMN => Ok(None),
        said => Ok(Some(said?)),
    }
}

impl From<::mysql::Error> for StoreError {
    fn from(error: ::mysql::Error) -> Self {
        Self::Database(error.into())
    }
}

/// The questions. Each waits for the database. `now` is seconds since 1970.
pub trait Store:
    GuildRecords
    + InvitationRecords
    + ForumRecords
    + ModerationRecords
    + HousekeepingRecords
    + ReceptionRecords
    + BadgeRecords
    + PrizeRecords
    + OwedRecords
    + ChestRecords
    + RconRecords
    + BountyRecords
    + EventRecords
    + WordRecords
    + MentionRecords
    + FrontRecords
    + CalendarRecords
    + LivecamRecords
    + SundryRecords
    + WebsiteRecords
    + EmblemRecords
    + StandingRecords
    + LoanRecords
    + ComposerRecords
    + RefitRecords
    + StudioRecords
    + ContestRecords
    + GuideRecords
    + RaidRecords
    + CinemaRecords
    + EarningsRecords
    + GoalRecords
    + RespectRecords
    + InsigniaRecords
    + FineryRecords
    + NamingRecords
    + NewcomerRecords
    + HabbiconRecords
    + LikenessRecords
    + ReturnRecords
    + TreasureRecords
    + ProfileRecords
    + LooksRecords
    + PlanRecords
    + NurseryRecords
    + PermissionRecords
    + Send
    + Sync
    + 'static
{
    /// The hotel's settings, as they are now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn rules(&self) -> Result<Box<House>, StoreError>;

    /// How busy the connections to the database are. This does not wait for it.
    fn connections(&self) -> PoolUse;

    /// Finds whose ticket this is and lets nobody use it again.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn redeem(&self, ticket: &Ticket, caller: &Caller, now: i64) -> Result<Login, StoreError>;

    /// The ban on a user, address or machine, if there is one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn ban(&self, user: i32, caller: &Caller, now: i64) -> Result<Option<Ban>, StoreError>;

    /// Everything there is to achieve.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn achievements(&self) -> Result<Vec<Achievement>, StoreError>;

    /// Gets somebody further with an achievement, and gives them all that comes of it, or does nothing. `None` when
    /// it comes to nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn achieve(
        &self,
        user: i32,
        achievement: &Achievement,
        due: Due,
    ) -> Result<Option<Advance>, StoreError>;

    /// What people can become by what they achieve, lowest level first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn talents(&self) -> Result<Vec<StoredLevel>, StoreError>;

    /// Rewards somebody for the levels they have got to, or does nothing. `None` when they are not at the level that was
    /// thought.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn climb(&self, climb: &Climb) -> Result<Option<Rewards>, StoreError>;

    /// What is on a statue that somebody looks at, once it is written down what they promise on it or have kept.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn see_promise(&self, look: &Look) -> Result<Seen, StoreError>;

    /// Forgets the promise on a statue that is still to be kept, and says whether there was one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_back_promise(&self, item: i32) -> Result<bool, StoreError>;

    /// A user has got to a level of an achievement: which promises they have kept by that at this time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_promises(&self, reached: (i32, i32, i32), now: i64) -> Result<Vec<Kept>, StoreError>;

    /// Writes down what is on a statue that is in no open room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn engrave(&self, item: i32, state: &str) -> Result<(), StoreError>;

    /// Somebody else has a statue from now on, and nothing is promised on it any more. It has this on it, if that is
    /// something else.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn hand_on_promise(&self, item: i32, state: Option<&str>) -> Result<(), StoreError>;

    /// The quests there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn quests(&self) -> Result<Vec<Quest>, StoreError>;

    /// Writes down how far a user is with a quest, which is one of the day or not. One they have completed stays so.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_quest(&self, user: i32, which: (i32, bool), how: Pursuit) -> Result<(), StoreError>;

    /// Writes down that somebody has completed a quest, and gives them what there is for it, unless they had before. `None` when
    /// they cannot be paid. Nothing is changed then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then either.
    fn complete_quest(&self, done: &Completion) -> Result<Option<quest::Rewards>, StoreError>;

    /// The tasks of the day there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn tasks(&self) -> Result<Vec<Task>, StoreError>;

    /// Writes down how far a user is with a task of some day.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_task(&self, user: i32, at: OnDay, how: Effort, now: i64) -> Result<(), StoreError>;

    /// Writes down that somebody has taken the reward for a task, and gives it to them. `None` when they cannot have it.
    /// Nothing is changed then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then either.
    fn claim_task(
        &self,
        present: &Present,
        effort: (OnDay, Effort),
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError>;

    /// The reward tracks there are, those that are not on as well.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn tracks(&self) -> Result<Vec<Track>, StoreError>;

    /// How many people have taken each prize, by its track and what it goes by there.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn prizes_taken(&self) -> Result<BTreeMap<(String, String), i32>, StoreError>;

    /// Writes down how many points a user has on a track, and whether they have paid for more of it. Nobody loses that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_points(
        &self,
        user: i32,
        track: &str,
        points: i32,
        has_paid: bool,
    ) -> Result<(), StoreError>;

    /// Writes down how often a user has done a task of a track.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_times(&self, user: i32, task: (&str, &str), times: Times) -> Result<(), StoreError>;

    /// Gives somebody a prize of a track. `None` when they have had it, or cannot have it. Nothing is changed then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then either.
    fn claim_prize(
        &self,
        present: &Present,
        prize: (&str, &str),
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError>;

    /// Takes what more of a track costs from somebody and lets them have it, with these points for it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn upgrade_track(
        &self,
        user: i32,
        track: &str,
        price: &[Booking],
        points: i32,
    ) -> Result<Paid, StoreError>;

    /// Gives somebody the photo they have taken and takes what it costs. `None` when they cannot pay for it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn buy_photo(&self, purchase: &Purchase) -> Result<Option<Receipt>, StoreError>;

    /// Shows a photo to everybody and takes what that costs. `None` when whoever took it cannot pay for it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn publish_photo(
        &self,
        photo: &Exposure,
        price: &[Booking],
    ) -> Result<Option<Vec<Booked>>, StoreError>;

    /// Enters a photo into the competition, unless as many of theirs as this have been since yesterday. Says whether it is
    /// in it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn enter_photo(&self, photo: &Exposure, most: i32) -> Result<bool, StoreError>;

    /// What somebody has put up for sale and has not been paid for.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn offers_of(&self, user: i32) -> Result<Vec<Offer>, StoreError>;

    /// Everything that is for sale and is looked for, by the cheapest of each sort.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn search_market(
        &self,
        search: &Search,
        care: &MarketCare,
        now: i64,
    ) -> Result<Vec<Lot>, StoreError>;

    /// How furniture that looks like this sells, and if it is a poster, how this one does.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn market_stats(&self, sprite: i32, poster: &str, now: i64) -> Result<Stats, StoreError>;

    /// How a collectible sells, which can be bought for so many seconds.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn collectible_stats(&self, name: &str, window: i64, now: i64) -> Result<Stats, StoreError>;

    /// Somebody buys something that is up for sale: it is theirs and they have paid, or neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn buy_offer(&self, errand: &Errand) -> Result<Upshot, StoreError>;

    /// Somebody buys the cheapest collectible of a sort, and its seller is paid, or nothing of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn buy_collectible(&self, errand: &CollectibleErrand) -> Result<CollectibleUpshot, StoreError>;

    /// Puts things up for sale, each on its own. Says which offer each of those is that are for sale now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database is not there. Nothing is for sale then.
    fn post_offers(&self, posting: &Posting) -> Result<Vec<(i32, i32)>, StoreError>;

    /// Gives somebody back what they had put up for sale, each on its own.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database is not there. Nothing is given back then.
    fn take_back(&self, user: i32, offers: &[i32]) -> Result<Vec<(i32, Recall)>, StoreError>;

    /// Pays somebody for what they have sold, all of it or nothing. `None` when that cannot be.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn collect_sales(
        &self,
        user: i32,
        offers: &[i32],
        earned: (Currency, i32),
    ) -> Result<Option<Booked>, StoreError>;

    /// How many things somebody may still put up for sale, where that costs tokens.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn market_tokens(&self, user: i32) -> Result<i32, StoreError>;

    /// Somebody buys this many tokens for so many credits. Says how many they have now, and what is left of their
    /// credits unless it cost nothing. `None` when they cannot pay for it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn buy_market_tokens(
        &self,
        user: i32,
        price: i32,
        batch: i32,
    ) -> Result<Option<(i32, Option<Booked>)>, StoreError>;

    /// What is offered to somebody alone, the latest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn private_offers(&self, user: i32, now: i64) -> Result<Vec<PrivateOffer>, StoreError>;

    /// A copy of a piece of furniture, if there is such a one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn copy(&self, item: i32) -> Result<Option<StoredItem>, StoreError>;

    /// Changes something about a track, at this time in thousandths of a second. Says whether a task is another one from now
    /// on. What people have done for the one before is forgotten then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn edit_track(&self, edit: &Edit, now: i64) -> Result<bool, StoreError>;

    /// Has what was done for somebody who is away wait for them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_by(&self, user: i32, achievement: &Achievement, step: Step) -> Result<(), StoreError>;

    /// Notes on how many days in a row somebody has come.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_days(&self, user: i32, days: i32) -> Result<(), StoreError>;

    /// Notes that somebody has come in, and from where.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn came_in(&self, user: i32, caller: &Caller, now: i64) -> Result<(), StoreError>;

    /// Notes which machine somebody who is in turned out to be on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn is_on_machine(&self, user: i32, machine: &str) -> Result<(), StoreError>;

    /// Notes that somebody has gone, who was here for this many seconds.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn went_out(&self, user: i32, seconds: i64, now: i64) -> Result<(), StoreError>;

    /// A room, and what this user is to it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn room(
        &self,
        room: i32,
        user: i32,
        now: i64,
    ) -> Result<Option<(RoomRecord, Standing)>, StoreError>;

    /// Does all of these to what people have, or none of them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn book(&self, bookings: &[Booking]) -> Result<Verdict, StoreError>;

    /// Takes a piece of furniture from somebody for good, and gives them this for it. It is refused
    /// when it is not theirs to give up.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn exchange(&self, item: i32, booking: &Booking) -> Result<Verdict, StoreError>;

    /// What is in the shop. The numbers of an edition that has none yet are written down.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn assortment(&self) -> Result<Assortment, StoreError>;

    /// Gives somebody everything they buy, and takes what it costs, or does neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn buy(&self, order: &Order, fauna: &Fauna) -> Result<Outcome, StoreError>;

    /// Has somebody pay for what somebody else gets in a box, or neither. The receipt is for the box.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give(&self, order: &Order, parcel: &Parcel, fauna: &Fauna) -> Result<Outcome, StoreError>;

    /// Who is called this, for somebody who wants to give them something, and whether they have one
    /// of these badges.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn addressee(
        &self,
        name: &str,
        sender: i32,
        badges: &[String],
    ) -> Result<Option<Addressee>, StoreError>;

    /// Gives somebody what is in a gift of theirs, and is rid of the box. `None` when they have no
    /// such box.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn unwrap_gift(
        &self,
        gift: i32,
        owner: i32,
        contents: &[i32],
        money: Option<&Booking>,
    ) -> Result<Option<Unwrapped>, StoreError>;

    /// Gives somebody what was in something that is broken, and is rid of it if it is gone. `None` when it was gone
    /// already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn empty_broken(&self, remains: &Remains) -> Result<Option<Vec<StoredItem>>, StoreError>;

    /// Has somebody rent a space in a room and pay for it, or neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn let_space(&self, tenancy: &Tenancy) -> Result<Let, StoreError>;

    /// Notes that somebody does not rent a space any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn vacate(&self, item: i32, tenant: i32) -> Result<(), StoreError>;

    /// How far the plants in a room are, as far as that is known.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn plants_in(&self, room: i32) -> Result<HashMap<ItemId, Plant>, StoreError>;

    /// Notes how far a plant is, or with `None`, that it is none in a room any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_plant(&self, plant: ItemId, is: Option<Plant>) -> Result<(), StoreError>;

    /// Writes down what everybody has scored in a round of a game.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_scores(&self, room: i32, results: &Results) -> Result<(), StoreError>;

    /// Writes down how what is on a board for the best scores has changed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mark_scores(&self, board: ItemId, marking: &Marking) -> Result<(), StoreError>;

    /// Drops what is written on boards that are gone.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn clear_lost_scores(&self) -> Result<(), StoreError>;

    /// Which playlists there are, each with the number of the sort of screen, or of the one screen, it is for.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn playlists(&self) -> Result<Vec<(i32, String)>, StoreError>;

    /// Lists one more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_playlist(&self, number: i32, playlist: &str) -> Result<(), StoreError>;

    /// The songs that may be on a disc.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn songs(&self) -> Result<Vec<Song>, StoreError>;

    /// What the jukebox of a room is, and what played when the room closed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn music_in(&self, room: i32) -> Result<Option<Pause>, StoreError>;

    /// Notes which jukebox is that of a room, if any is. None plays from then on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_jukebox(&self, room: i32, jukebox: Option<ItemId>) -> Result<(), StoreError>;

    /// Notes which disc plays in a room, and how many milliseconds along it is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_song(&self, room: i32, playing: Option<(ItemId, u32)>) -> Result<(), StoreError>;

    /// The discs in a jukebox. What is listed and somewhere else is not listed any more from then on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn discs_in(&self, jukebox: ItemId) -> Result<Vec<StoredItem>, StoreError>;

    /// Notes that a disc is in a jukebox, and nobody has it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_disc(&self, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError>;

    /// Notes that a disc is out of a jukebox, and back with its owner.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_disc(&self, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError>;

    /// What a user is called.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn name_of(&self, user: i32) -> Result<Option<String>, StoreError>;

    /// Who some users are: their names and how they look. Those there are not are left out.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn faces(&self, users: &[i32]) -> Result<Vec<Face>, StoreError>;

    /// The keys for programs in the boxes of a room, whether it is open or not.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn web_keys(&self, room: i32) -> Result<Vec<WebKeys>, StoreError>;

    /// What may be in a box of some colour, or of none, that two people open: what the shop sells, and how likely each
    /// is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot be read.
    fn mysteries(&self, colour: Option<&str>) -> Result<Vec<(i32, i32)>, StoreError>;

    /// Uses up a box and its key, and gives both people what they get, or does nothing of it. `None` when one was gone
    /// already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn share_out(&self, haul: &Haul) -> Result<Option<[Vec<StoredItem>; 2]>, StoreError>;

    /// Has somebody pay for a club and be in it, or neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn join_club(&self, joining: &Joining) -> Result<Joined, StoreError>;

    /// Writes down that somebody's time in the club is over, and how many friends and rooms they may
    /// have from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn leave_club(&self, user: i32, limits: Limits, now: i64) -> Result<(), StoreError>;

    /// What somebody has spent in the shop since the last payday of the club.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn spent_since_payday(&self, user: i32, payday: &Payday) -> Result<i32, StoreError>;

    /// Holds payday for everybody in the club, and says who has something coming. `next` is when it is
    /// again, as it is written down.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and nobody has anything coming then.
    fn hold_payday(&self, payday: &Payday, next: &str, now: i64) -> Result<Vec<i32>, StoreError>;

    /// Pays somebody what they are still owed of the paydays of the club.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn fetch_paydays(&self, user: i32) -> Result<Vec<Payment>, StoreError>;

    /// Gives somebody a gift of the club. `None` when they have had all they had coming.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_club_gift(&self, choice: &Choice) -> Result<Option<Vec<StoredItem>>, StoreError>;

    /// What a code stands for, if anything, and whether it is still good for somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn voucher(&self, code: &str, user: i32) -> Result<Option<(Voucher, Validity)>, StoreError>;

    /// Gives somebody all that a code is good for, or nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_voucher(&self, redemption: &Redemption, fauna: &Fauna) -> Result<Redeemed, StoreError>;

    /// What somebody has done with a deal. It is written down that they have seen it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn dealings(&self, user: i32, deal: i32) -> Result<Dealings, StoreError>;

    /// Writes down how somebody has left the window with a deal, if they have seen it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn leave_deal(&self, user: i32, deal: i32, state: i32) -> Result<(), StoreError>;

    /// Gives somebody a deal so many times and takes what it costs, or neither. The order is for one of
    /// them, and free.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn strike(&self, order: &Order, bargain: &Bargain, fauna: &Fauna)
    -> Result<Struck, StoreError>;

    /// How many there are of each kind of furniture in a room, or `None` when there is no such room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn inside(&self, room: i32) -> Result<Option<Vec<(i32, i64)>>, StoreError>;

    /// Gives somebody a room like another and takes what it costs, or neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn buy_room(&self, sale: &Sale) -> Result<Sold, StoreError>;

    /// Puts up a room for sale on a page of its own, and gives back the number of that. `None` when there
    /// is no such room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn list_room(&self, listing: &ForSale) -> Result<Option<i32>, StoreError>;

    /// The offers somebody has bought from last, the latest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn bought_by(&self, user: i32) -> Result<Vec<i32>, StoreError>;

    /// The newest offer in the shop that somebody has seen on the page for what is new, or 0.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn newest_seen(&self, user: i32) -> Result<i32, StoreError>;

    /// Writes down that somebody has seen that page, and which offer is the newest on it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn see_newest(&self, user: i32, offer: i32) -> Result<(), StoreError>;

    /// Has furniture change hands, all of it or nothing. It is refused when any of it is not whose it
    /// was, or somebody would have too much by it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn trade(&self, deal: &Deal) -> Result<Verdict, StoreError>;

    /// Notes whether somebody may trade.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn allow_trading(&self, user: i32, is_allowed: bool) -> Result<(), StoreError>;

    /// Which user is called this, and their rank.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn user_called(&self, name: &str) -> Result<Option<(i32, i32)>, StoreError>;

    /// What clothing is sold as furniture.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn clothing(&self) -> Result<Vec<Cloth>, StoreError>;

    /// Somebody has this clothing from now on, and the piece of furniture it was in is gone. Whether that was there, and
    /// theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn redeem_clothing(&self, user: i32, cloth: i32, item: i32) -> Result<bool, StoreError>;

    /// What can be made out of furniture, and on which table.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn recipes(&self) -> Result<Recipes, StoreError>;

    /// What there is to win from the recycler, each with its level.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn recycler_prizes(&self) -> Result<Vec<(i32, Prize)>, StoreError>;

    /// Takes what somebody gives the recycler and gives them a box for it, or nothing of it. `None` when they do not have it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn recycle(&self, exchange: &Exchange) -> Result<Option<Exchanged>, StoreError>;

    /// Opens a box of the recycler that is somebody's.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn open_box(&self, gift: i32, user: i32, now: i64) -> Result<Opened, StoreError>;

    /// Every collectible product there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn collectible_products(&self) -> Result<Vec<Product>, StoreError>;

    /// Everything there is to know to see what somebody has collected.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn collector(&self, user: i32) -> Result<Collector, StoreError>;

    /// Somebody has this score for their collectibles now. Says which is the highest they ever had.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn raise_score(&self, user: i32, score: i32) -> Result<i32, StoreError>;

    /// Somebody comes by collectibles, and, if this is so, by what they stand for as well, or by nothing of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn collect(
        &self,
        user: i32,
        way: &Way,
        delivers: bool,
        now: i64,
    ) -> Result<Option<Gains>, StoreError>;

    /// Which furniture can be made into collectibles.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn relics(&self) -> Result<Vec<Relic>, StoreError>;

    /// Which stamps can be bought.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn stamp_offers(&self) -> Result<Vec<StampOffer>, StoreError>;

    /// Somebody buys so many stamps. `None` when they do not have what those cost, and otherwise what the books say of that
    /// and how many stamps they have.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn buy_stamps(
        &self,
        user: i32,
        amount: i32,
        booking: Option<&Booking>,
    ) -> Result<Option<(Option<Booked>, i32)>, StoreError>;

    /// The first passes all their collectibles on to the second. `None` when they do not have what that costs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn pass_collectibles_on(
        &self,
        users: (i32, i32),
        booking: Option<&Booking>,
    ) -> Result<Option<Handover>, StoreError>;

    /// Which looks somebody has as collectibles.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn outfits(&self, user: i32) -> Result<Vec<Outfit>, StoreError>;

    /// The last of them that somebody has put on, though they may look like something else by now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn outfit(&self, user: i32) -> Result<Option<WornOutfit>, StoreError>;

    /// Somebody who looks like this puts one of them on. `None` when they do not have it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn put_on(
        &self,
        user: i32,
        token: i64,
        look: (&str, Gender),
        now: i64,
    ) -> Result<Option<Outfit>, StoreError>;

    /// The wheel of fortune.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn wheel(&self) -> Result<Wheel, StoreError>;

    /// How often somebody can spin the wheel on this day, where each day begins with `free` times for nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn wheel_balance(&self, user: i32, day: i32, free: i32) -> Result<Balance, StoreError>;

    /// Somebody spins the wheel and gets what is there for it. Nothing when they cannot. Beside it, how often they still can.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down. Then they have not spun.
    fn spin_wheel(&self, spin: &Spin) -> Result<(Balance, Option<Receipt>), StoreError>;

    /// Somebody has won something at the wheel.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down.
    fn note_winner(&self, user: i32, winner: &Winner, now: i64) -> Result<(), StoreError>;

    /// Somebody pays to spin the wheel once more. Nothing when they cannot. Beside it, how often they can.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down.
    fn buy_spin(
        &self,
        booking: &Booking,
        day: i32,
        free: i32,
    ) -> Result<(Balance, Option<Booked>), StoreError>;

    /// Has these on the wheel in this order and nothing else, and says how they are known from then on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down. Then the wheel is as it was.
    fn put_slices(&self, slices: &[Slice]) -> Result<Vec<Slice>, StoreError>;

    /// Every poll there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn polls(&self) -> Result<Polls, StoreError>;

    /// Somebody answers a question of a poll, and gets what there is for that once they have answered all of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down.
    fn answer_poll(
        &self,
        user: i32,
        reply: &Reply,
        finish: Option<&Finish>,
    ) -> Result<Option<Earned>, StoreError>;

    /// Somebody does not want to take part in a poll.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down.
    fn decline_poll(&self, user: i32, poll: i32) -> Result<(), StoreError>;

    /// Whoever comes into this room is asked this poll from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down.
    fn set_poll(&self, room: i32, poll: i32) -> Result<(), StoreError>;

    /// Every pad of the soundboard, in order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say, or there are more than there may be.
    fn sounds(&self) -> Result<Vec<Sound>, StoreError>;

    /// Somebody changes a pad or makes one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn put_sound(&self, staff: i32, draft: &PadDraft) -> Result<PadVerdict, StoreError>;

    /// Somebody wants the pads in this order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn order_sounds(&self, staff: i32, ids: &[i32]) -> Result<(), StoreError>;

    /// Makes copies of an article for somebody. There are none if there is no such article.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when none is made.
    fn make_furniture(
        &self,
        user: i32,
        article: i32,
        amount: u8,
    ) -> Result<Vec<StoredItem>, StoreError>;

    /// Makes copies of an article for somebody who gives them to themselves, in this state if it is any: all of them, or none
    /// if there is no such article, there is only so much of it, or they cannot have so many.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when none is made.
    fn donate(
        &self,
        user: i32,
        article: i32,
        state: &str,
        amount: u16,
    ) -> Result<Vec<StoredItem>, StoreError>;

    /// Takes copies from somebody for good, but for those that are not theirs any more or are in a room. If there was
    /// anything in them, somebody has that now: who, and what. `None` when that cannot be given to them, and then none
    /// is taken.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when none of them is taken.
    fn take_furniture(
        &self,
        user: i32,
        items: &[ItemId],
    ) -> Result<Option<Vec<(i32, Emptied)>>, StoreError>;

    /// These may press pads in a room from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn open_soundboard(&self, room: i32, openness: Pressers) -> Result<(), StoreError>;

    /// Somebody wants to hear pads this loud, in percent.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn set_sound_volume(&self, user: i32, volume: i32) -> Result<(), StoreError>;

    /// Uses up what something is made of and gives somebody what comes of it, or nothing of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn make(&self, making: &Making) -> Result<Made, StoreError>;

    /// Somebody has an effect from now on, unless they had it, and what it was in is gone.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot be asked. Nothing has changed then.
    fn give_effect(&self, gift: &EffectGift) -> Result<Given, StoreError>;

    /// One of an effect somebody has begins to run out now, unless one does already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot be asked.
    fn begin_effect(&self, user: i32, effect: i32, now: i64) -> Result<(), StoreError>;

    /// The one of an effect that has been going since then is over.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot be asked. Nothing has changed then.
    fn end_effect(&self, user: i32, effect: i32, since: i64) -> Result<(), StoreError>;

    /// Every piece of furniture there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn catalogue(&self) -> Result<Vec<Article>, StoreError>;

    /// The furniture in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn furniture_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError>;

    /// The wired boxes in a room that somebody has set.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn boxes_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError>;

    /// The rooms of a user that have something in them which others may go by, but for one, by what they are called.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn neighbour_rooms(&self, owner: i32, but: i32) -> Result<Vec<NeighbourRoom>, StoreError>;

    /// Whose a room is, if there is such a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn owner_of(&self, room: i32) -> Result<Option<i32>, StoreError>;

    /// What people have of a variable that other rooms go by, or the room itself.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn shared(&self, of: SharedId) -> Result<Vec<SharedValue>, StoreError>;

    /// The furniture a user has that is in no room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn furniture_of(&self, user: i32) -> Result<Vec<StoredItem>, StoreError>;

    /// Notes where in a room a copy is, and its state.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put(&self, room: i32, record: &Record) -> Result<(), StoreError>;

    /// Notes all of what has changed in rooms. What cannot be noted does not keep the rest from being.
    ///
    /// # Errors
    ///
    /// The first [`StoreError`] when the database does not take all of it.
    fn keep_up(&self, changes: Vec<Change>) -> Result<(), StoreError> {
        let mut outcome = Ok(());
        for change in changes {
            let noted = match change {
                Change::Furniture(room, record) => self.put(room, &record),
                Change::Variable(room, entry) => self.note_variable(room, entry),
            };
            outcome = outcome.and(noted);
        }
        outcome
    }

    /// Notes that what is in a room is a copy of another piece from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn change_colour(&self, room: i32, item: ItemId, article: i32) -> Result<(), StoreError>;

    /// Notes that a copy is in no room, and its state.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_away(&self, item: &Item) -> Result<(), StoreError>;

    /// Notes the same of a great many copies. Those that it is noted of are given back, with the first [`StoreError`] if the
    /// database does not take all of them. One that it does not take is no reason to lose the others.
    fn put_all_away(&self, items: Vec<Item>) -> (Vec<Item>, Result<(), StoreError>) {
        let mut outcome = Ok(());
        let mut away = items;
        away.retain(|item| {
            let noted = self.put_away(item);
            let is_noted = noted.is_ok();
            if outcome.is_ok() {
                outcome = noted;
            }
            is_noted
        });
        (away, outcome)
    }

    /// Notes what somebody looks like from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn dress(&self, user: i32, figure: &str) -> Result<(), StoreError>;

    /// Forgets a copy that is no more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn discard(&self, item: ItemId) -> Result<(), StoreError>;

    /// Forgets a copy whose rent has run out by now, in seconds since 1970, unless it has been rented for longer
    /// meanwhile.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn discard_run_out(&self, item: ItemId, now: i64)
    -> Result<Option<(i32, Emptied)>, StoreError>;

    /// Has somebody rent a copy of theirs for longer, or have it for good, and pay for it. `None` when it has run
    /// out already or they cannot pay.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn extend_rent(&self, extension: &Extension) -> Result<Option<Extended>, StoreError>;

    /// Notes what a wired box is set to.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn wire(&self, item: ItemId, setup: &str) -> Result<(), StoreError>;

    /// The variables that whoever and whatever is in a room has for good, and the room itself.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn variables_in(&self, room: i32) -> Result<Vec<Remembered>, StoreError>;

    /// The same of variables that are tables, and what is in those. If a box is named it is only those it makes, and else
    /// of all in the room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn tables_in(
        &self,
        room: i32,
        variable: Option<ItemId>,
    ) -> Result<Vec<RememberedTable>, StoreError>;

    /// Notes what has become of such a variable.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn note_variable(&self, room: i32, entry: VariableEntry) -> Result<(), StoreError>;

    /// All the networks and Links of somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn networks_of(&self, user: i32) -> Result<Networks, StoreError>;

    /// Writes down a new network of somebody, and gives back its number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn found_network(&self, user: i32, name: &str) -> Result<i32, StoreError>;

    /// Writes down what a network is called.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn rename_network(&self, network: i32, name: &str) -> Result<(), StoreError>;

    /// Is rid of a network. The Links on it are on none then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn dissolve_network(&self, network: i32) -> Result<(), StoreError>;

    /// Writes down how a Link of somebody is set, and says what they have then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn connect_link(&self, user: i32, set: &Endpoint) -> Result<Networks, StoreError>;

    /// What a room is called, if there is such a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn room_name(&self, room: i32) -> Result<Option<String>, StoreError>;

    /// The bots in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn bots_in(&self, room: i32) -> Result<Vec<Lodger>, StoreError>;

    /// The bots a user has that are in no room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn bots_of(&self, user: i32) -> Result<Vec<Bot>, StoreError>;

    /// Notes where in a room a bot is, and what has been made of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_bot(&self, room: i32, lodger: &Lodger) -> Result<(), StoreError>;

    /// Notes that a bot is in no room, and what has been made of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_bot_away(&self, bot: &Bot) -> Result<(), StoreError>;

    /// Does away with bots that are in no room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn delete_bots(&self, bots: &[BotId]) -> Result<(), StoreError>;

    /// What barkeepers have.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn serves(&self) -> Result<Vec<Serve>, StoreError>;

    /// What Frank says, as it is written down: words with a semicolon between them, and lines.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn answers(&self) -> Result<Vec<(String, String)>, StoreError>;

    /// The pets in a room. Of their kinds it is known what this says.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn pets_in(&self, room: i32, fauna: &Fauna) -> Result<Vec<Lodging>, StoreError>;

    /// The pets a user has that are in no room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn pets_of(&self, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError>;

    /// Has a pet come out of a box, which is gone then, and a piece it lies in. `None` when there is no such box of
    /// theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn unpack(
        &self,
        unpacking: &Unpacking,
        fauna: &Fauna,
    ) -> Result<Option<(Pet, Option<StoredItem>)>, StoreError>;

    /// The pets a user has that are in rooms, and in which.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn pets_out(&self, user: i32) -> Result<Vec<Whereabouts>, StoreError>;

    /// Notes where in a room a pet is, and how it is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_pet(&self, room: i32, lodging: &Lodging) -> Result<(), StoreError>;

    /// Notes that a pet is in no room, and how it is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_pet_away(&self, pet: &Pet) -> Result<(), StoreError>;

    /// Does away with pets that are in no room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn delete_pets(&self, pets: &[PetId]) -> Result<(), StoreError>;

    /// Does away with furniture, but for what is in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn delete_furniture(&self, items: &[ItemId]) -> Result<(), StoreError>;

    /// The animals there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn fauna(&self) -> Result<Fauna, StoreError>;

    /// What the hotel says, by the names of the texts.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn texts(&self) -> Result<HashMap<String, String>, StoreError>;

    /// The words the hotel does not want to read in chat.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn words(&self) -> Result<Vec<Word>, StoreError>;

    /// The speech bubbles the hotel has listed.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn bubbles(&self) -> Result<Vec<Bubble>, StoreError>;

    /// The room and the number of the teleporter another leads to, if that is in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn leads_to(&self, item: ItemId) -> Result<Option<(i32, ItemId)>, StoreError>;

    /// The room and the number of any hopper but this one that is of a kind of furniture and in a room open to
    /// everybody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn another_hopper(&self, item: ItemId, kind: i32) -> Result<Option<(i32, ItemId)>, StoreError>;

    /// Has two teleporters lead to each other, and says which ones led to either until now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing has changed then.
    fn relink(&self, one: ItemId, other: ItemId) -> Result<Vec<ItemId>, StoreError>;

    /// How a room is lit.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn lights(&self, room: i32) -> Result<Lights, StoreError>;

    /// Has a room be lit otherwise.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn light(&self, room: i32, lights: &Lights) -> Result<(), StoreError>;

    /// The words a room does not allow.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn banned_words(&self, room: i32) -> Result<Vec<String>, StoreError>;

    /// Notes what somebody has said.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn log(&self, entry: &Entry) -> Result<(), StoreError>;

    /// Notes until when somebody is muted.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mute(&self, user: i32, until: i64) -> Result<(), StoreError>;

    /// Notes that somebody ignores somebody else, and perhaps another no longer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ignore(&self, user: i32, other: i32, no_longer: Option<i32>) -> Result<(), StoreError>;

    /// Notes that somebody ignores somebody else no longer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn stop_ignoring(&self, user: i32, other: i32) -> Result<(), StoreError>;

    /// Notes which bubble somebody talks in, and how large they read if they have chosen that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn choose_bubble(
        &self,
        user: i32,
        bubble: i32,
        text_size: Option<i32>,
    ) -> Result<(), StoreError>;

    /// Who has been given rights in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn right_holders(&self, room: i32) -> Result<Vec<Named>, StoreError>;

    /// Notes that somebody has been given rights in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_rights(&self, room: i32, user: i32) -> Result<(), StoreError>;

    /// Notes that somebody has no rights in a room any more. Says whether they had any.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_rights(&self, room: i32, user: i32) -> Result<bool, StoreError>;

    /// Notes that nobody has rights in a room any more. Says who had any.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_all_rights(&self, room: i32) -> Result<Vec<i32>, StoreError>;

    /// Who is banned from a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn banned_from(&self, room: i32, now: i64) -> Result<Vec<Named>, StoreError>;

    /// Notes that somebody is banned from a room, unless they are for as long already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ban_from(&self, room: i32, user: i32, until: i64) -> Result<(), StoreError>;

    /// Notes that somebody is not banned from a room any more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn pardon(&self, room: i32, user: i32) -> Result<(), StoreError>;

    /// The rank of a user, who need not be in the hotel. `None` when there is no such user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn rank_of(&self, user: i32) -> Result<Option<i32>, StoreError>;

    /// What a friend of a user is called. `None` when they are not one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn friend(&self, user: i32, friend: i32) -> Result<Option<String>, StoreError>;

    /// Who would like to be a friend of a user's.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn askers(&self, user: i32) -> Result<Vec<Asker>, StoreError>;

    /// Somebody who may become a friend of `asker`. `None` when there is no such user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn prospect(&self, whom: &Whom, asker: i32) -> Result<Option<Prospect>, StoreError>;

    /// Notes that somebody would like to be a friend of a user's.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ask_for_friendship(&self, asker: i32, user: i32) -> Result<(), StoreError>;

    /// Makes two users friends, if the one has asked the other. Says whether they had.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn befriend(&self, asker: i32, acceptor: i32, now: i64) -> Result<bool, StoreError>;

    /// Somebody, as a user has them among their friends. `None` when they are not.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn friend_in(&self, user: i32, other: i32) -> Result<Option<Friend>, StoreError>;

    /// Forgets that either of two users has asked the other to be friends.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn forget_requests(&self, one: i32, other: i32) -> Result<(), StoreError>;

    /// Forgets everybody who would like to be a friend of a user's.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn forget_all_requests(&self, user: i32) -> Result<(), StoreError>;

    /// Notes that two users are friends no longer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn unfriend(&self, one: i32, other: i32) -> Result<(), StoreError>;

    /// Notes what a friend is to a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_relation(&self, user: i32, friend: i32, relation: i32) -> Result<(), StoreError>;

    /// Notes under which heading a user keeps a friend, or, with 0, that it is none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn move_friend(&self, user: i32, friend: i32, heading: i32) -> Result<(), StoreError>;

    /// Notes a new heading of a user's, and says its number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_heading(&self, user: i32, name: &str) -> Result<i32, StoreError>;

    /// Notes that a heading says something else.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn rename_heading(&self, user: i32, heading: i32, name: &str) -> Result<(), StoreError>;

    /// Does away with a heading. The friends under it are under none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_heading(&self, user: i32, heading: i32) -> Result<(), StoreError>;

    /// The first few users whose names begin like this.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn people_called(&self, beginning: &str, most: u32) -> Result<Vec<Person>, StoreError>;

    /// Makes conversations of what a user and others have written to each other in the log.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn bring_letters_along(&self, user: i32) -> Result<(), StoreError>;

    /// The conversations a user is in, the last one first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn conversations(&self, user: i32) -> Result<Vec<Conversation>, StoreError>;

    /// Who is in a conversation.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn members(&self, conversation: i32) -> Result<Vec<i32>, StoreError>;

    /// What a user can read of a conversation from before this, or the last of it when that is 0. The
    /// last comes first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn letters(
        &self,
        conversation: i32,
        user: i32,
        before: i32,
        most: i32,
    ) -> Result<Vec<Letter>, StoreError>;

    /// Puts something into the conversation of whoever writes it and this user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn write_to(&self, user: i32, draft: &Draft, now: i64) -> Result<Letter, StoreError>;

    /// Puts something into a conversation there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn write_in(&self, conversation: i32, draft: &Draft, now: i64) -> Result<Letter, StoreError>;

    /// Notes how far a user has read. Says whether that is something they can have read.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mark_read(&self, conversation: i32, user: i32, letter: i32) -> Result<bool, StoreError>;

    /// Throws away some of what is too old, and of what is too much in one conversation. Says whether there may be
    /// more of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn throw_away_old_letters(&self) -> Result<bool, StoreError>;

    /// Puts something that a user has written to another in the log.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn log_letter(&self, from: i32, to: i32, text: &str, now: i64) -> Result<(), StoreError>;

    /// Keeps something for a user who is away.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_letter(&self, user: i32, from: i32, text: &str, now: i64) -> Result<(), StoreError>;

    /// Hands over what was kept for a user, the oldest first. It is kept no longer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn hand_over(&self, user: i32) -> Result<Vec<Waiting>, StoreError>;

    /// Every rank there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn ranks(&self) -> Result<Ranks, StoreError>;

    /// Notes what somebody had the hotel do.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn log_command(&self, entry: &command::Entry) -> Result<(), StoreError>;

    /// Notes whether somebody wants to be told what the hotel tells everybody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn block_alerts(&self, user: i32, are_blocked: bool) -> Result<(), StoreError>;

    /// Notes the tags somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_tags(&self, user: i32, tags: &[String]) -> Result<(), StoreError>;

    /// Notes how somebody likes the creator tools, and whether whispers from wired furniture are off.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_menu(&self, user: i32, menu: &str, are_whispers_off: bool) -> Result<(), StoreError>;

    /// Notes whether somebody wants to hear nothing of what bots say.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ignore_bots(&self, user: i32, are_ignored: bool) -> Result<(), StoreError>;

    /// Notes whether somebody wants to hear nothing of what pets say.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ignore_pets(&self, user: i32, are_ignored: bool) -> Result<(), StoreError>;

    /// Notes how many respects somebody has left to give to pets today.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_pet_respects(&self, user: i32, left: i32) -> Result<(), StoreError>;

    /// Notes that somebody has come to a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn entered(&self, room: i32, user: i32, at: i64) -> Result<(), StoreError>;

    /// Notes that somebody is out of a room, who came to it at this time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn left(&self, room: i32, user: i32, came_at: i64, now: i64) -> Result<(), StoreError>;

    /// The last few who have come to a room since a time, but for one of them: the latest first, and
    /// each once.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn visitors(&self, room: i32, except: i32, since: i64) -> Result<Vec<Visitor>, StoreError>;

    /// Notes how many people fit in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_max_users(&self, room: i32, max_users: i32) -> Result<(), StoreError>;

    /// Notes whether people walk diagonally in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn allow_diagonals(&self, room: i32, are_allowed: bool) -> Result<(), StoreError>;

    /// Writes down whether nobody who comes in sees the wired of a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn hide_wired(&self, room: i32, are_hidden: bool) -> Result<(), StoreError>;

    /// Notes how fast rollers go in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_roller_speed(&self, room: i32, speed: i32) -> Result<(), StoreError>;

    /// Puts a paper on something in a room. If a piece of furniture is used up by that, it comes with whose it is, and
    /// nothing is done unless it is there and theirs. Says whether it is done.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn put_paper(
        &self,
        room: i32,
        paper: (Surface, &str),
        spent: Option<(i32, i32)>,
    ) -> Result<bool, StoreError>;

    /// Notes how many people there are in a room, which websites like to show.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn count_people(&self, room: i32, people: i32) -> Result<(), StoreError>;

    /// How many rooms somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn count_rooms(&self, owner: i32) -> Result<i32, StoreError>;

    /// Makes a room, and says which it is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn create_room(&self, room: &NewRoom, now: i64) -> Result<i32, StoreError>;

    /// Is rid of what is in a room on loan from a builders' club.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn end_loans(&self, room: i32) -> Result<(), StoreError>;

    /// Is rid of a room, of what is known about it, and of its being anybody's home or favourite. What
    /// is in it has to be out by then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn delete_room(&self, room: i32) -> Result<(), StoreError>;

    /// Notes what a room is listed under, and who may trade in it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn classify_room(&self, room: i32, category: i32, trade_mode: i32) -> Result<(), StoreError>;

    /// Notes how a room is set: all that its owner can set in its window, and nothing else of it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_room(&self, room: &RoomRecord) -> Result<(), StoreError>;

    /// Notes who may do what with the boxes in a room, and by which clocks they go.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_wired_rules(&self, room: i32, masks: Masks, timezone: &str) -> Result<(), StoreError>;

    /// Notes that somebody likes a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn like_room(&self, room: i32, user: i32) -> Result<(), StoreError>;

    /// Notes which room somebody calls home.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_home(&self, user: i32, room: i32) -> Result<(), StoreError>;

    /// Notes whether a room is one of somebody's favourites.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_favourite(&self, user: i32, room: i32, is_one: bool) -> Result<(), StoreError>;

    /// How the hotel sorts its rooms.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn directory(&self) -> Result<Directory, StoreError>;

    /// The rooms on a shelf of the navigator, for somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn shelf(&self, which: &Shelf, seeker: &Seeker) -> Result<Vec<Listing>, StoreError>;

    /// One of these rooms, by chance, that somebody may just walk into, and that is the hotel's own or
    /// in one of these categories.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn welcoming(
        &self,
        rooms: &[i32],
        categories: &[i32],
        user: i32,
        now: i64,
    ) -> Result<Option<i32>, StoreError>;

    /// Notes where somebody has the window of their navigator.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_window(&self, user: i32, window: &Window) -> Result<(), StoreError>;

    /// Notes how somebody has a block of their navigator.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_block(&self, user: i32, block: &str, shown: Shown) -> Result<(), StoreError>;

    /// Notes a search somebody keeps, and gives back its number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_search(&self, user: i32, view: &str, text: &str) -> Result<i32, StoreError>;

    /// Gives somebody the searches everybody has to begin with.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not answer.
    fn give_first_searches(&self, user: i32) -> Result<Vec<Saved>, StoreError>;

    /// Forgets a search of somebody's.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn forget_search(&self, user: i32, search: i32) -> Result<(), StoreError>;
}
