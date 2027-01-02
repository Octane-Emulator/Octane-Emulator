//! A database that is not one.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use octane_game::furniture::highscore::{Mark, Marking};
use octane_game::furniture::wired::{BoxKind, Extra, Rows, Setup, SharedId, StoredRows, WebKeys};
use octane_game::furniture::{Crest, Gift, Lights, Nature, Record, Spot};
use octane_game::room::bot::{Lodger, Serve};
use octane_game::room::pet::{Lodging, Species};
use octane_game::room::profile::Gender;
use octane_game::{
    Bot, BotId, Direction, Face, Held, Item, ItemId, Keeper, Lease, Pet, PetId, Plant, Position,
    Results, TableEntry, VariableEntry,
};
use octane_persistence::PoolUse;
use octane_server::House;
use octane_server::account::{Account, Ban, Ranks};
use octane_server::achievement::{Achievement, Advance, Due, Step};
use octane_server::bot::Visitor;
use octane_server::bundle::{ForSale, Sale, Sold};
use octane_server::camera::{Exposure, Purchase};
use octane_server::chat::{Bubble, Entry, Word};
use octane_server::chest::records::ChestRecords as _;
use octane_server::chest::{Emptied, Emptying, Part as ChestPart, Payment as ChestPayment};
use octane_server::clothing::Cloth;
use octane_server::club::payday::{Payday, Payment};
use octane_server::club::{Choice, Club, Joined, Joining, Limits, Membership};
use octane_server::collectible::{
    Collector, Gains, Handover, Outfit, Product, Relic, StampOffer, Way, WornOutfit,
};
use octane_server::command;
use octane_server::commons::{NeighbourRoom, SharedValue};
use octane_server::craft::{Made, Making, Recipes};
use octane_server::effect::{Gift as EffectGift, Given};
use octane_server::friend::letter::{Conversation, Draft, Letter, Waiting};
use octane_server::friend::{Asker, Friend, Person, Prospect, Whom};
use octane_server::furniture::letting::{Hindrance, Let, Tenancy};
use octane_server::furniture::rental::{Extended, Extension, SLACK};
use octane_server::furniture::{Article, Haul, Remains, StoredItem};
use octane_server::guild::badge::Part;
use octane_server::guild::forum::{Post, Thread};
use octane_server::guild::invitation::{Invitation, Openness};
use octane_server::guild::{Guild, Tie};
use octane_server::handout::Claim;
use octane_server::housekeeping::records::Permission;
use octane_server::link::{Endpoint, Network, Networks};
use octane_server::market::{
    CollectibleErrand, CollectibleUpshot, Errand, Lot, MarketCare, Offer, Posting, PrivateOffer,
    Recall, Search, Stats, Upshot,
};
use octane_server::moderation::records::Sanction;
use octane_server::moderation::{Line, Manual, Ticket as CallForHelp};
use octane_server::music::{Pause, Song};
use octane_server::navigator::{
    Directory, Event, ListedGroup, Listing, Saved, Seeker, Shelf, Shown, Window,
};
use octane_server::pet::{Breed, Fauna, Unpacking, Whereabouts};
use octane_server::poll::{Earned, Finish, Poll, Polls, Reply, StoredQuestion};
use octane_server::prize::Present;
use octane_server::promise::{Kept, Look, Seen};
use octane_server::purse::{Booked, Booking, Currency, Verdict};
use octane_server::quest::{self, Completion, Pursuit, Quest};
use octane_server::recycler::{Exchange, Exchanged, Opened, Prize};
use octane_server::room::estate::NewRoom;
use octane_server::room::regime::Named;
use octane_server::room::{Access, RoomRecord, Standing, Surface};
use octane_server::sample;
use octane_server::shop::{
    Addressee, Assortment, Bargain, Dealings, ForumWay, Good, NewBadge, Order, Outcome, Parcel,
    Receipt, Refusal, StoredOffer, StoredPage, Struck, Unwrapped,
};
use octane_server::soundboard::{PadDraft, PadRefusal, PadVerdict, Pressers, Sound};
use octane_server::store::{Caller, Login, Store, StoreError};
use octane_server::talent::{Climb, Rewards, StoredLevel};
use octane_server::task::{Effort, OnDay, Task};
use octane_server::track::edit::Edit;
use octane_server::track::{Paid, Times, Track};
use octane_server::trade::Deal;
use octane_server::voucher::{Redeemed, Redemption, Validity, Voucher};
use octane_server::wheel::{Balance as Turns, Gift as Won, Slice, Spin, Wheel, Winner};
use octane_server::wired::{Masks, Remembered, RememberedTable};
use octane_session::Ticket;

use crate::achievement_memory::Achieved;
use crate::cabinet::Cabinet;
use crate::market_memory::Market;
use crate::promise_memory::Promises;
use crate::quest_memory::Kept as KeptQuests;
use crate::task_memory::Kept as KeptTasks;
use crate::track_memory::Kept as KeptTracks;

/// What is in it. A test says what it needs, and may change it while the hotel runs.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    pub(crate) tables: Mutex<Tables>,
}

#[derive(Debug, Default)]
pub(crate) struct Tables {
    /// The settings, once they are read again.
    pub(crate) rules: House,
    /// What there is to achieve, and who has.
    pub(crate) promises: Promises,
    pub(crate) quests: KeptQuests,
    pub(crate) tasks: KeptTasks,
    pub(crate) tracks: KeptTracks,
    /// The photos everybody can see, and those in the competition.
    pub(crate) published: Vec<Exposure>,
    pub(crate) entered: Vec<Exposure>,
    pub(crate) market: Market,
    pub(crate) achieved: Achieved,
    /// What web pages ask about.
    pub(crate) reception: crate::reception_memory::Desk,
    /// How many of what is in a room that is sold.
    pub(crate) inside: HashMap<i32, Vec<(i32, i64)>>,
    /// Rooms that somebody wanted to buy.
    pub(crate) sales: Vec<Sale>,
    /// What comes of the next. Nothing is sold without it.
    pub(crate) sold: Option<Sold>,
    /// The events that somebody has bought or been given, and the rooms whose event is noted to be over.
    pub(crate) hosted: Vec<octane_server::event::Hosting>,
    pub(crate) events_over: Vec<i32>,
    /// When everybody last had their day's worth of respects again. `None` leaves it as it is.
    pub(crate) refilled: Option<i64>,
    /// Whose tickets there are.
    pub(crate) tickets: HashMap<String, Account>,
    /// How long it takes from when a ticket is used up until it is said whose it was.
    pub(crate) slow_to_let_in: Duration,
    /// How long it takes to say that nobody has a ticket.
    pub(crate) slow_to_refuse: Duration,
    pub(crate) bans: HashMap<i32, Ban>,
    pub(crate) banned_machines: HashSet<String>,
    pub(crate) rooms: HashMap<i32, RoomRecord>,
    /// What users are to rooms, by room and user. The rest are strangers.
    pub(crate) standings: HashMap<(i32, i32), Standing>,
    /// Rooms that take this long to find.
    pub(crate) slow: HashMap<i32, Duration>,
    /// What furniture there is.
    pub(crate) catalogue: Vec<Article>,
    /// Everybody's copies, by their numbers.
    pub(crate) furniture: BTreeMap<i32, StoredItem>,
    /// Rooms whose furniture takes this long to find.
    pub(crate) slow_to_furnish: HashMap<i32, Duration>,
    /// How long it takes to find what the rooms of somebody offer one another.
    pub(crate) slow_to_look_around: Duration,
    /// How long it takes to find the forums in which most is written.
    pub(crate) slow_to_count_posts: Duration,
    /// Everybody's networks of Links, and how those are set, by whose they are.
    pub(crate) networks: HashMap<i32, Networks>,
    /// The number of the last network anybody founded.
    pub(crate) last_network: i32,
    /// Everybody's bots, by their numbers, and the room each is in, or 0.
    pub(crate) bots: BTreeMap<BotId, (i32, Lodger)>,
    /// Everybody's pets, by their numbers, and the room each is in, or 0.
    pub(crate) pets: BTreeMap<PetId, (i32, Lodging)>,
    /// The animals there are.
    pub(crate) species: Vec<Species>,
    /// What barkeepers have.
    pub(crate) serves: Vec<Serve>,
    pub(crate) answers: Vec<(String, String)>,
    /// Who has been where.
    pub(crate) visits: Vec<Visit>,
    /// What the hotel says.
    pub(crate) texts: HashMap<String, String>,
    /// The words it does not want to read.
    pub(crate) words: Vec<Word>,
    /// The bubbles it has listed.
    pub(crate) bubbles: Vec<Bubble>,
    /// How rooms are lit.
    pub(crate) lights: HashMap<i32, Lights>,
    /// The words rooms do not allow.
    pub(crate) banned_words: HashMap<i32, Vec<String>>,
    /// The variables that are for good, by room, what has them and the box that makes them.
    pub(crate) variables: BTreeMap<(i32, Keeper, ItemId), Held>,
    /// The same of those that are tables.
    pub(crate) rows: BTreeMap<(i32, Keeper, ItemId), StoredRows>,
    /// The ranks there are.
    pub(crate) ranks: Ranks,
    /// What was typed.
    pub(crate) commands: Vec<command::Entry>,
    /// What was said.
    pub(crate) chatlog: Vec<Entry>,
    /// Whether it cannot say what people have.
    pub(crate) refuses_inventories: bool,
    /// How long it takes to make furniture that a box wants.
    pub(crate) makes_for: Duration,
    /// Whether nothing can be taken from anybody.
    pub(crate) takes_nothing: bool,
    /// How the hotel sorts its rooms.
    pub(crate) directory: Directory,
    /// What is on in rooms.
    pub(crate) events: HashMap<i32, Event>,
    /// Which rooms users like best.
    pub(crate) favourites: Vec<(i32, i32)>,
    /// Who has which effect.
    pub(crate) effects: Vec<(i32, i32)>,
    /// Whose effects have begun to run out, and whose are over.
    pub(crate) effects_begun: Vec<(i32, i32)>,
    pub(crate) effects_over: Vec<(i32, i32)>,
    /// What may be in the boxes that two people open: the colour, what the shop sells, and how likely it is.
    pub(crate) mysteries: Vec<(String, i32, i32)>,
    /// The sessions of guides that are over.
    pub(crate) guided: Vec<octane_server::guide::Past>,
    /// The songs there are.
    pub(crate) songs: Vec<Song>,
    /// The competition between rooms.
    pub(crate) contest: crate::contest_memory::Contests,
    /// Whose the songs are that people have made.
    pub(crate) own_songs: Vec<(i32, i32)>,
    /// How far each plant is.
    pub(crate) plants: HashMap<ItemId, Plant>,
    /// The playlists for screens.
    pub(crate) playlists: Vec<(i32, String)>,
    /// What people have scored in games, by room.
    pub(crate) scores: Vec<(i32, Results)>,
    /// The jukebox of each room.
    pub(crate) music: HashMap<i32, Pause>,
    /// Which discs are in which jukebox.
    pub(crate) discs: Vec<(ItemId, ItemId)>,
    /// The clothing that is sold as furniture.
    pub(crate) clothing: Vec<Cloth>,
    /// The pads of the soundboard.
    pub(crate) sounds: Vec<Sound>,
    /// What was done to pads, by whom.
    pub(crate) sound_log: Vec<(i32, String)>,
    /// How loud people want to hear them.
    pub(crate) sound_volumes: HashMap<i32, i32>,
    /// The wheel of fortune, and for whom it was which day last, with how often they can spin for nothing and otherwise.
    pub(crate) wheel: Wheel,
    pub(crate) spins: HashMap<i32, (i32, i32, i32)>,
    /// The polls there are, what they ask, and what users have said to which question of which.
    pub(crate) polls: Vec<Poll>,
    pub(crate) poll_questions: Vec<StoredQuestion>,
    pub(crate) poll_answers: BTreeMap<(i32, i32, i32), String>,
    /// What can be made out of furniture.
    pub(crate) recipes: Recipes,
    /// What there is to win from the recycler, and what is in which box of it.
    pub(crate) prizes: Vec<(i32, Prize)>,
    pub(crate) boxed: HashMap<i32, i32>,
    /// Who has come to the hotel, by name, and their rank.
    pub(crate) come: HashMap<String, (i32, i32)>,
    /// Everything about collectibles.
    pub(crate) cabinet: Cabinet,
    /// Which recipes people have found out, each with whom.
    pub(crate) found: Vec<(i32, i32)>,
    /// Who has had which of it put in their wardrobe.
    pub(crate) redeemed: Vec<(i32, i32)>,
    /// Who are friends.
    pub(crate) friends: Vec<(i32, i32)>,
    /// Who has asked whom to be friends, whoever was asked first of the two.
    pub(crate) requests: Vec<(i32, i32)>,
    /// What users are like who may be asked. The rest are like everybody else.
    pub(crate) prospects: HashMap<i32, Prospect>,
    /// What was written down about friends, but for who they are.
    pub(crate) friend_book: Vec<String>,
    /// Who is in which conversation.
    pub(crate) conversations: BTreeMap<i32, Vec<i32>>,
    /// Everything that was written in them.
    pub(crate) letters: Vec<Letter>,
    /// What was put in the log of what friends write, how far somebody has read, and the like.
    pub(crate) letter_book: Vec<String>,
    /// What waits for whom.
    pub(crate) waiting: Vec<(i32, Waiting)>,
    /// Until when who is banned from which room, by room and user.
    pub(crate) room_bans: BTreeMap<(i32, i32), i64>,
    /// The ranks of users who are not in the hotel.
    pub(crate) ranks_of: HashMap<i32, i32>,
    /// Who is in the hotel.
    pub(crate) online: HashSet<i32>,
    /// Which rooms users have liked.
    pub(crate) likes: Vec<(i32, i32)>,
    /// What users call home, once they have said so.
    pub(crate) homes: BTreeMap<i32, i32>,
    /// How many people it was last told are in each room.
    pub(crate) people: BTreeMap<i32, i32>,
    /// What users have who do not have what their account says, by user and currency.
    pub(crate) money: BTreeMap<(i32, i32), i32>,
    /// What is in the shop.
    pub(crate) assortment: Assortment,
    /// The breeds of animals the shop has.
    pub(crate) breeds: Vec<Breed>,
    /// What users have done with which deals.
    pub(crate) dealings: BTreeMap<(i32, i32), Dealings>,
    /// Who has blocked whom.
    pub(crate) blocked: Vec<(i32, i32)>,
    /// The badges users have.
    pub(crate) badges: Vec<(i32, String)>,
    /// What people have come to look like, at 0, and the looks they keep, by who and where.
    pub(crate) looks: BTreeMap<(i32, i32), octane_server::looks::Look>,
    /// Where they wear those, by the numbers they have.
    pub(crate) pinned: HashMap<i32, i32>,
    /// What people have for beside their names.
    pub(crate) finery: HashMap<i32, octane_server::finery::Finery>,
    /// What there is of that.
    pub(crate) finery_offers: octane_server::finery::Offers,
    /// What there is of people who are new.
    pub(crate) newcomers: crate::newcomer_memory::Newcomers,
    /// Who has been named, by whom.
    pub(crate) mentions: Vec<(i32, octane_server::mention::Mention)>,
    pub(crate) lobby: crate::front_memory::Lobby,
    pub(crate) calendars: crate::calendar_memory::Calendars,
    /// The rooms the livecam shows.
    pub(crate) filmed: Vec<i32>,
    pub(crate) earnings: crate::earnings_memory::Earnings,
    pub(crate) sundry: crate::sundry_memory::Sundry,
    pub(crate) wall: crate::likeness_memory::Wall,
    pub(crate) returning: crate::returning_memory::Returning,
    pub(crate) treasure: crate::treasure_memory::Chest,
    /// The badges people have drawn.
    pub(crate) emblems: Vec<octane_server::emblem::Emblem>,
    /// Where those go and what they cost.
    pub(crate) emblem_terms: Option<octane_server::emblem::Terms>,
    /// What the owner has set for the hotel's website.
    pub(crate) website: HashMap<String, String>,
    pub(crate) loans: crate::lending_memory::Loans,
    /// What was done with the files that clients fetch.
    pub(crate) refits: Vec<octane_server::refit::Note>,
    pub(crate) studio: crate::studio_memory::Catalogue,
    pub(crate) raids: crate::raid_memory::Raids,
    /// People who are not in the hotel, to be named.
    pub(crate) absent: Vec<(i32, String)>,
    /// The habbicons there are, and who has which.
    pub(crate) habbicons: crate::habbicon_memory::Habbicons,
    /// What people are called.
    pub(crate) called: Vec<(i32, String)>,
    /// When they last took another name.
    pub(crate) namings: HashMap<i32, i64>,
    /// The names they had before that are kept for them, and for whom.
    pub(crate) kept_names: Vec<(i32, octane_server::naming::KeptName)>,
    /// What is said of people.
    pub(crate) portraits: Vec<octane_server::profile::Portrait>,
    /// Whether they hide it, and whom they have a feeling for.
    pub(crate) bonds: HashMap<i32, (bool, Vec<octane_server::profile::Bond>)>,
    /// What there is to pick for behind them.
    pub(crate) gallery: octane_server::profile::Gallery,
    /// What they have picked.
    pub(crate) settings: HashMap<i32, octane_server::profile::Setting>,
    /// How they have come to like their client.
    pub(crate) tastes: HashMap<i32, octane_server::account::Preferences>,
    /// Who has won what out of boxes: the box, who, which prize, and when.
    pub(crate) won: Vec<(i32, i32, Claim)>,
    /// What became of chests.
    pub(crate) chests: crate::chest_memory::Chests,
    /// The respect and the points for what they have achieved that users got.
    pub(crate) praise: Vec<(i32, i32, i32)>,
    /// How many points for the best people of the hotel somebody was given.
    pub(crate) fame: BTreeMap<i32, i32>,
    /// Everything that was sold.
    pub(crate) orders: Vec<Order>,
    pub(crate) memberships: HashMap<i32, Membership>,
    /// Who was written down as out of the club, and what they may have since.
    pub(crate) left_the_club: Vec<(i32, Limits)>,
    /// What users have spent since the last payday of the club.
    pub(crate) spent: HashMap<i32, i32>,
    /// What users are still owed of the paydays there have been, and in what.
    pub(crate) owed: Vec<(i32, i32, String)>,
    /// When the next payday is, as it was last written down.
    pub(crate) next_payday: String,
    /// The gifts of the club that users have chosen.
    pub(crate) club_gifts: Vec<Choice>,
    pub(crate) vouchers: Vec<Voucher>,
    /// Which voucher was handed in, and by whom.
    pub(crate) handed_in: Vec<(i32, i32)>,
    /// What users have bought, the latest first.
    pub(crate) bought: BTreeMap<i32, Vec<i32>>,
    /// The newest offer users have seen.
    pub(crate) newest_seen: BTreeMap<i32, i32>,
    /// Everything that was to change hands, whether it did or not.
    pub(crate) deals: Vec<Deal>,
    /// Who was let trade, or not any more.
    pub(crate) traders: BTreeMap<i32, bool>,
    /// Every booking there was.
    pub(crate) bookings: Vec<Booking>,
    /// The groups there are.
    pub(crate) guilds: BTreeMap<i32, Guild>,
    /// What users are to them, by group and user, and since when.
    pub(crate) ties: BTreeMap<(i32, i32), (Tie, i64)>,
    /// The users of whom nobody can say what they are to any.
    pub(crate) out_of_reach: BTreeSet<i32>,
    /// What there is in their forums.
    pub(crate) threads: BTreeMap<i32, Thread>,
    /// What is written there, by thread and number.
    pub(crate) posts: BTreeMap<(i32, i32), Post>,
    /// How much users have written there.
    pub(crate) written: BTreeMap<i32, i32>,
    /// Until when users have read them, by user and group.
    pub(crate) forums_seen: BTreeMap<(i32, i32), i64>,
    /// What waits for somebody, with how many times it was tried.
    pub(crate) unpaid: Vec<(i32, octane_server::prize::owed::Owed, i32)>,
    pub(crate) forums_visited: BTreeMap<(i32, i32), i64>,
    /// Who was asked to join which.
    pub(crate) invitations: Vec<Invitation>,
    /// Who may ask whom, for those who have said so.
    pub(crate) may_be_invited: BTreeMap<i32, Openness>,
    /// What badges can be made of.
    pub(crate) guild_parts: Vec<Part>,
    /// What users have come to show, by user.
    pub(crate) worn: BTreeMap<i32, i32>,
    /// What those who look after the hotel go by.
    pub(crate) manual: Manual,
    /// Every call for help there was.
    pub(crate) calls: Vec<CallForHelp>,
    /// What was done to whom.
    pub(crate) sanctions: Vec<(i32, Sanction)>,
    /// What was said wherever moderators look.
    pub(crate) said: Vec<Line>,
    /// The permissions there are, as housekeeping reads them.
    pub(crate) permissions: Vec<Permission>,
    /// What people may do whatever their rank says.
    pub(crate) own_permissions: Vec<(i32, octane_server::permission::Own)>,
    /// What was done to that, the oldest first.
    pub(crate) permission_deeds: Vec<octane_server::permission::Deed>,
    /// Who has a rank for a while, until when, and which they have after that.
    pub(crate) temporary_ranks: BTreeMap<i32, (i64, i32)>,
    /// What else moderators had written down.
    pub(crate) watch_book: Vec<String>,
    /// Whether it answers at all.
    pub(crate) is_down: bool,
    /// Whoever came in and went out, in order.
    pub(crate) book: Vec<String>,
}

/// Somebody's visit to a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Visit {
    pub(crate) room: i32,
    pub(crate) user: i32,
    pub(crate) came_at: i64,
    /// When they left, or 0 while they are there.
    pub(crate) left_at: i64,
}

impl Tables {
    /// A Link is on no network any more.
    fn forget_link(&mut self, link: ItemId) {
        for networks in self.networks.values_mut() {
            networks.links.retain(|own| own.link != link);
        }
    }

    fn validity(&self, voucher: &Voucher, user: i32) -> Validity {
        let times = self.handed_in.iter().filter(|(id, _)| *id == voucher.id);
        let by_them = times.clone().filter(|(_, by)| *by == user).count();
        voucher.validity(
            times.count().try_into().unwrap(),
            by_them.try_into().unwrap(),
        )
    }

    /// Puts a bot on a square of a room, or, with 0, in none.
    pub(crate) fn lodge(&mut self, bot: Bot, room: i32, x: u16, y: u16) {
        let lodger = Lodger {
            bot,
            position: Position::new(x, y),
            height: 0.0,
            facing: Direction::South,
        };
        self.bots.insert(lodger.bot.id, (room, lodger));
    }

    /// Puts a pet on a square of a room, or, with 0, in none.
    pub(crate) fn shelter(&mut self, pet: Pet, room: i32, x: u16, y: u16) {
        let lodging = Lodging {
            pet,
            position: Position::new(x, y),
            height: 0.0,
            facing: Direction::South,
        };
        self.pets.insert(lodging.pet.id, (room, lodging));
    }
}

impl Tables {
    /// What somebody has of a currency.
    pub(crate) fn has(&self, user: i32, currency: i32) -> i32 {
        let account = || {
            let mut accounts = self.tickets.values();
            let account = accounts.find(|account| account.id == user);
            account.map(|account| account.purse.amount(Currency::new(currency)))
        };
        let money = self.money.get(&(user, currency)).copied();
        money.or_else(account).unwrap_or(0)
    }

    pub(crate) fn hand_over(&mut self, order: &Order, good: &Good, receipt: &mut Receipt) {
        match good {
            Good::Furniture {
                article,
                state,
                is_pair,
                guild,
                ..
            } => {
                for _ in 0..if *is_pair { 2 } else { 1 } {
                    let id = self.furniture.keys().last().map_or(1, |last| last + 1);
                    let item = StoredItem {
                        article: *article,
                        state: state.clone(),
                        limited: order.edition,
                        rented_until: order.rented_until,
                        crest: guild.map(|mark| {
                            let look = None;
                            Arc::new(Crest {
                                guild: mark.guild,
                                look,
                            })
                        }),
                        ..sample::stored(id, order.user)
                    };
                    self.furniture.insert(id, item.clone());
                    receipt.furniture.push(item);
                }
                // Whose the group is and whether it has one already is for the tests of the database.
                let mark = guild.filter(|mark| mark.forum != ForumWay::None);
                if let Some(mark) = mark {
                    receipt
                        .forums
                        .push((mark.guild, format!("group {}", mark.guild)));
                }
            }
            Good::Badge(code) => {
                let badge = self.badge(order.user, code);
                receipt.badges.push(badge);
            }
            Good::Habbicon { id, is_sold } => {
                let change = self.give_habbicon(order.user, *id, *is_sold);
                receipt.icons = change.ok().map(Box::new);
            }
            Good::Effect(effect) => receipt.effects.push(*effect),
            Good::Bot { name, .. } => {
                let bot = Bot {
                    name: name.clone(),
                    ..sample::bot(self.bots.len().try_into().unwrap(), order.user)
                };
                self.lodge(bot.clone(), 0, 0, 0);
                receipt.bots.push(bot);
            }
            Good::Pet { name, breed, .. } => {
                let pet = Pet {
                    name: name.clone(),
                    breed: *breed,
                    ..sample::pet(self.pets.len().try_into().unwrap(), order.user)
                };
                self.shelter(pet.clone(), 0, 0, 0);
                receipt.pets.push(pet);
            }
        }
    }

    /// Somebody has one more badge.
    pub(crate) fn badge(&mut self, user: i32, code: &str) -> NewBadge {
        self.badges.push((user, code.to_owned()));
        NewBadge {
            id: self.badges.len().try_into().unwrap(),
            code: code.to_owned(),
            owners: 1,
        }
    }

    pub(crate) fn turns(&mut self, user: i32, day: i32, free: i32) -> Turns {
        let kept = self.spins.entry(user).or_insert((day, free, 0));
        if kept.0 != day {
            (kept.0, kept.1) = (day, free);
        }
        Turns {
            free: kept.1,
            extra: kept.2,
        }
    }

    pub(crate) fn book_money(&mut self, bookings: &[Booking]) -> Verdict {
        let mut lines = Vec::new();
        let before = self.money.clone();
        for (index, booking) in bookings.iter().enumerate() {
            let currency = booking.currency.get();
            let Some(after) = booking.applied_to(self.has(booking.user, currency)) else {
                self.money = before;
                return Verdict::Refused(index);
            };
            self.money.insert((booking.user, currency), after);
            let line = self.bookings.len() + index + 1;
            lines.push(Booked {
                after,
                line: line.try_into().unwrap(),
            });
        }
        self.bookings.extend_from_slice(bookings);
        Verdict::Done(lines)
    }
}

/// Users with their names, in the order of those.
fn named(users: impl Iterator<Item = i32>) -> Vec<Named> {
    let mut named: Vec<Named> = users.map(|user| (user, format!("user-{user}"))).collect();
    named.sort_by(|a, b| a.1.cmp(&b.1));
    named
}

impl Tables {
    /// What a user is to a room, to change something about it.
    pub(crate) fn standing(&mut self, room: i32, user: i32) -> &mut Standing {
        let owner = self.rooms.get(&room).map(|room| room.owner_id);
        self.standings.entry((room, user)).or_insert(Standing {
            is_owner: owner == Some(user),
            ..Standing::default()
        })
    }

    fn has_rights(&self, room: &RoomRecord, seeker: &Seeker) -> bool {
        let standing = self.standings.get(&(room.id, seeker.user));
        seeker.owns_any
            || seeker.at_home_in == Some(room.id)
            || room.owner_id == seeker.user
            || standing.is_some_and(|standing| standing.has_rights)
    }

    fn is_on(&self, room: &RoomRecord, which: &Shelf, seeker: &Seeker) -> bool {
        let is_crowded = seeker.crowds.contains_key(&room.id);
        let is_promoted = self.events.contains_key(&room.id);
        let user = seeker.user;
        match which {
            Shelf::AtHand => {
                room.is_public || is_crowded || is_promoted || self.online.contains(&room.owner_id)
            }
            Shelf::Crowded => is_crowded,
            Shelf::Public => room.is_public,
            Shelf::WithEvents => is_promoted,
            Shelf::Own => room.owner_id == user,
            Shelf::Favourites => {
                let is_shown = room.access != Access::Invisible || self.has_rights(room, seeker);
                self.favourites.contains(&(user, room.id)) && is_shown
            }
            Shelf::Visited(_) => {
                let mut visits = self.visits.iter();
                room.owner_id != user && visits.any(|v| (v.room, v.user) == (room.id, user))
            }
            Shelf::OfGroups => self
                .standings
                .get(&(room.id, user))
                .is_some_and(|standing| standing.group.is_some()),
            Shelf::WithRights => self
                .standings
                .get(&(room.id, user))
                .is_some_and(|standing| standing.has_rights),
            Shelf::WithFriends => {
                let is_there = |friend| seeker.whereabouts.get(&friend) == Some(&room.id);
                let mut friends = self.friends.iter();
                friends.any(|&(one, other)| {
                    (one == user && is_there(other)) || (other == user && is_there(one))
                }) && self.has_rights(room, seeker)
            }
            Shelf::BestLiked { with_hidden } => *with_hidden || room.access != Access::Invisible,
            Shelf::These(rooms) => rooms.contains(&room.id),
            Shelf::OfPeople(people) => people.contains(&room.owner_id),
            Shelf::NewestOf(owner) => room.owner_name == *owner,
            Shelf::Newest { text, of_groups } => {
                !of_groups && room.name.to_lowercase().contains(&text.to_lowercase())
            }
            Shelf::Called(name) => {
                room.access != Access::Invisible && room.name.eq_ignore_ascii_case(name)
            }
            Shelf::Found {
                search,
                with_hidden,
                category,
                ..
            } => {
                search.finds(&self.listing(room, seeker))
                    && (*with_hidden || room.access != Access::Invisible)
                    && category.is_none_or(|category| category == room.category)
            }
        }
    }

    fn listing(&self, room: &RoomRecord, seeker: &Seeker) -> Listing {
        Listing {
            id: room.id,
            name: room.name.clone(),
            description: room.description.clone(),
            owner_id: room.owner_id,
            owner_name: room.owner_name.clone(),
            access: room.access,
            people: seeker.crowds.get(&room.id).copied().unwrap_or(0),
            max_users: room.max_users,
            score: room.score,
            category: room.category,
            tags: room.tags.clone(),
            is_public: room.is_public,
            group: room.group.as_ref().map(|group| ListedGroup {
                id: group.id,
                name: group.name.clone(),
                badge: group.badge.clone(),
            }),
            event: self.events.get(&room.id).cloned(),
        }
    }
}

impl Memory {
    pub(crate) fn tables(&self) -> Result<std::sync::MutexGuard<'_, Tables>, StoreError> {
        let tables = self.tables.lock().unwrap();
        if tables.is_down {
            return Err(StoreError::Column {
                column: "any",
                problem: "the database is down".to_owned(),
            });
        }
        Ok(tables)
    }

    fn items(&self, which: impl Fn(&StoredItem) -> bool) -> Result<Vec<StoredItem>, StoreError> {
        let tables = self.tables()?;
        let items = tables.furniture.values().filter(|item| which(item));
        Ok(items.cloned().collect())
    }
}

impl Store for Memory {
    fn connections(&self) -> PoolUse {
        PoolUse {
            active: 1,
            open: 10,
            waiting: 0,
            maximum: 50,
        }
    }

    fn rules(&self) -> Result<Box<House>, StoreError> {
        Ok(Box::new(self.tables()?.rules.clone()))
    }

    fn redeem(&self, ticket: &Ticket, caller: &Caller, _now: i64) -> Result<Login, StoreError> {
        assert_ne!(ticket.as_str(), "trips-up-the-clerk");
        let mut tables = self.tables()?;
        let Some(mut account) = tables.tickets.remove(ticket.as_str()) else {
            let slow = tables.slow_to_refuse;
            drop(tables);
            std::thread::sleep(slow);
            return Ok(Login::UnknownTicket);
        };
        let slow = tables.slow_to_let_in;
        tables.returning.spent.insert(account.id, account.clone());
        account.badges = crate::handout_memory::badges(&tables, account.id);
        account.icons = Some(Box::new(tables.album_of(account.id)));
        tables.achieved.look_up(account.id, &mut account.progress);
        drop(tables);
        std::thread::sleep(slow);
        Ok(match self.ban(account.id, caller, 0)? {
            Some(ban) => Login::Banned(ban),
            None => Login::Known(Box::new(account)),
        })
    }

    fn ban(&self, user: i32, caller: &Caller, _now: i64) -> Result<Option<Ban>, StoreError> {
        let tables = self.tables()?;
        let on_machine = tables
            .banned_machines
            .contains(&caller.machine)
            .then(|| Ban {
                user: None,
                reason: String::new(),
                until: i64::MAX,
            });
        Ok(tables.bans.get(&user).cloned().or(on_machine))
    }

    fn achievements(&self) -> Result<Vec<Achievement>, StoreError> {
        Ok(self.tables()?.achieved.achievements.clone())
    }

    fn achieve(
        &self,
        user: i32,
        achievement: &Achievement,
        due: Due,
    ) -> Result<Option<Advance>, StoreError> {
        let mut tables = self.tables()?;
        let Some((progress, levels)) = tables.achieved.advance(user, achievement, due) else {
            return Ok(None);
        };
        let mut paid = Vec::new();
        for level in levels.iter().filter(|level| level.reward > 0) {
            let (currency, reward) = (level.currency, level.reward);
            let name = format!("{user}:{}:{}", achievement.name, level.level);
            let booking = Booking::for_level(user, name, (currency, reward), &achievement.name);
            let line = tables.book_money(&[booking]).first().unwrap();
            paid.push((currency, reward, line));
        }
        let honours = tables.achieved.honour(user, achievement, &levels);
        Ok(Some(Advance {
            progress,
            levels,
            paid,
            honours,
        }))
    }

    fn talents(&self) -> Result<Vec<StoredLevel>, StoreError> {
        Ok(self.tables()?.achieved.talents.clone())
    }

    fn quests(&self) -> Result<Vec<Quest>, StoreError> {
        Ok(self.tables()?.quests.all.clone())
    }

    fn keep_quest(&self, user: i32, which: (i32, bool), how: Pursuit) -> Result<(), StoreError> {
        self.tables()?.keep_quest(user, which, how);
        Ok(())
    }

    fn tasks(&self) -> Result<Vec<Task>, StoreError> {
        Ok(self.tables()?.tasks.all.clone())
    }

    fn keep_task(&self, user: i32, at: OnDay, how: Effort, _now: i64) -> Result<(), StoreError> {
        self.tables()?.tasks.efforts.insert((user, at.1), how);
        Ok(())
    }

    fn claim_task(
        &self,
        present: &Present,
        (at, effort): (OnDay, Effort),
        _fauna: &Fauna,
        _now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut tables = self.tables()?;
        let receipt = tables.hand_out(present);
        if receipt.is_some() {
            tables.tasks.efforts.insert((present.user, at.1), effort);
        }
        Ok(receipt)
    }

    fn tracks(&self) -> Result<Vec<Track>, StoreError> {
        Ok(self.tables()?.tracks.all.clone())
    }

    fn prizes_taken(&self) -> Result<BTreeMap<(String, String), i32>, StoreError> {
        Ok(self.tables()?.tracks.count_taken())
    }

    fn keep_points(
        &self,
        user: i32,
        track: &str,
        points: i32,
        has_paid: bool,
    ) -> Result<(), StoreError> {
        let kept = (points, has_paid);
        let mut tables = self.tables()?;
        tables.tracks.points.insert((user, track.to_owned()), kept);
        Ok(())
    }

    fn keep_times(
        &self,
        user: i32,
        (_, task): (&str, &str),
        times: Times,
    ) -> Result<(), StoreError> {
        self.tables()?
            .tracks
            .times
            .insert((user, task.to_owned()), times);
        Ok(())
    }

    fn claim_prize(
        &self,
        present: &Present,
        prize: (&str, &str),
        _fauna: &Fauna,
        _now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        Ok(self.tables()?.claim_prize(present, prize))
    }

    fn upgrade_track(
        &self,
        user: i32,
        track: &str,
        price: &[Booking],
        _points: i32,
    ) -> Result<Paid, StoreError> {
        Ok(self.tables()?.upgrade_track(user, track, price))
    }

    fn offers_of(&self, user: i32) -> Result<Vec<Offer>, StoreError> {
        Ok(self.tables()?.offers_of(user))
    }

    fn search_market(
        &self,
        search: &Search,
        _care: &MarketCare,
        _now: i64,
    ) -> Result<Vec<Lot>, StoreError> {
        Ok(self.tables()?.search_market(search))
    }

    fn market_stats(&self, sprite: i32, _poster: &str, _now: i64) -> Result<Stats, StoreError> {
        Ok(self.tables()?.market_stats(|ware| ware.sprite == sprite))
    }

    fn collectible_stats(&self, name: &str, _window: i64, _now: i64) -> Result<Stats, StoreError> {
        Ok(self.tables()?.market_stats(|ware| ware.name == name))
    }

    fn buy_offer(&self, errand: &Errand) -> Result<Upshot, StoreError> {
        Ok(self.tables()?.buy_offer(errand))
    }

    fn buy_collectible(&self, errand: &CollectibleErrand) -> Result<CollectibleUpshot, StoreError> {
        Ok(self.tables()?.buy_collectible(errand))
    }

    fn post_offers(&self, posting: &Posting) -> Result<Vec<(i32, i32)>, StoreError> {
        Ok(self.tables()?.post_offers(posting))
    }

    fn take_back(&self, user: i32, offers: &[i32]) -> Result<Vec<(i32, Recall)>, StoreError> {
        Ok(self.tables()?.take_back(user, offers))
    }

    fn collect_sales(
        &self,
        user: i32,
        offers: &[i32],
        earned: (Currency, i32),
    ) -> Result<Option<Booked>, StoreError> {
        Ok(self.tables()?.collect_sales(user, offers, earned))
    }

    fn market_tokens(&self, user: i32) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        Ok(tables.market.tokens.get(&user).copied().unwrap_or(0))
    }

    fn buy_market_tokens(
        &self,
        user: i32,
        price: i32,
        batch: i32,
    ) -> Result<Option<(i32, Option<Booked>)>, StoreError> {
        Ok(self.tables()?.buy_market_tokens(user, price, batch))
    }

    fn private_offers(&self, user: i32, _now: i64) -> Result<Vec<PrivateOffer>, StoreError> {
        Ok(self.tables()?.private_offers(user))
    }

    fn buy_photo(&self, purchase: &Purchase) -> Result<Option<Receipt>, StoreError> {
        Ok(self.tables()?.buy_photo(purchase))
    }

    fn publish_photo(
        &self,
        photo: &Exposure,
        price: &[Booking],
    ) -> Result<Option<Vec<Booked>>, StoreError> {
        Ok(self.tables()?.publish_photo(photo, price))
    }

    fn enter_photo(&self, photo: &Exposure, most: i32) -> Result<bool, StoreError> {
        Ok(self.tables()?.enter_photo(photo, most))
    }

    fn copy(&self, item: i32) -> Result<Option<StoredItem>, StoreError> {
        Ok(self.tables()?.furniture.get(&item).cloned())
    }

    fn edit_track(&self, edit: &Edit, _now: i64) -> Result<bool, StoreError> {
        Ok(self.tables()?.tracks.edit(edit))
    }

    fn complete_quest(&self, done: &Completion) -> Result<Option<quest::Rewards>, StoreError> {
        Ok(self.tables()?.complete_quest(done))
    }

    fn see_promise(&self, look: &Look) -> Result<Seen, StoreError> {
        Ok(self.tables()?.promises.see(look))
    }

    fn take_back_promise(&self, item: i32) -> Result<bool, StoreError> {
        Ok(self.tables()?.promises.take_back(item))
    }

    fn keep_promises(&self, reached: (i32, i32, i32), now: i64) -> Result<Vec<Kept>, StoreError> {
        let mut tables = self.tables()?;
        let promises = tables.promises.keep(reached, now).into_iter();
        let kept = promises.map(|promise| {
            let statue = &tables.furniture[&promise.item];
            Kept {
                article: statue.article,
                room: statue.place.room,
                promise,
            }
        });
        Ok(kept.collect())
    }

    fn engrave(&self, item: i32, state: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        state.clone_into(&mut tables.furniture.get_mut(&item).unwrap().state);
        Ok(())
    }

    fn hand_on_promise(&self, item: i32, state: Option<&str>) -> Result<(), StoreError> {
        self.tables()?.promises.0.remove(&item);
        state.map_or(Ok(()), |state| self.engrave(item, state))
    }

    fn climb(&self, climb: &Climb) -> Result<Option<Rewards>, StoreError> {
        let mut rewards = Rewards::default();
        {
            let mut tables = self.tables()?;
            let at = (climb.user, climb.track.name());
            let at = tables.achieved.standing.entry(at).or_insert(-1);
            if *at != climb.from {
                return Ok(None);
            }
            *at = climb.to;
            for &article in &climb.furniture {
                let id = tables.furniture.keys().last().map_or(1, |last| last + 1);
                let item = StoredItem {
                    article,
                    ..sample::stored(id, climb.user)
                };
                tables.furniture.insert(id, item.clone());
                rewards.furniture.push(item);
            }
            for code in &climb.badges {
                let badge = (climb.user, code.clone());
                if !tables.badges.contains(&badge) {
                    tables.badges.push(badge);
                    rewards.badges.push(NewBadge {
                        id: 70,
                        code: code.clone(),
                        owners: 1,
                    });
                }
            }
        }
        if let Some(joining) = &climb.joining
            && let Joined::Done {
                membership, is_new, ..
            } = self.join_club(joining)?
        {
            rewards.club = Some((membership, is_new));
        }
        Ok(Some(rewards))
    }

    fn put_by(&self, user: i32, achievement: &Achievement, step: Step) -> Result<(), StoreError> {
        self.tables()?.achieved.put_by(user, achievement, step);
        Ok(())
    }

    fn keep_days(&self, user: i32, days: i32) -> Result<(), StoreError> {
        self.tables()?.achieved.days.insert(user, days);
        Ok(())
    }

    fn came_in(&self, user: i32, _caller: &Caller, _now: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.online.insert(user);
        tables.book.push(format!("{user} in"));
        Ok(())
    }

    fn is_on_machine(&self, user: i32, machine: &str) -> Result<(), StoreError> {
        self.tables()?.book.push(format!("{user} on {machine}"));
        Ok(())
    }

    fn went_out(&self, user: i32, _seconds: i64, _now: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.online.remove(&user);
        tables.book.push(format!("{user} out"));
        Ok(())
    }

    fn room(
        &self,
        room: i32,
        user: i32,
        _now: i64,
    ) -> Result<Option<(RoomRecord, Standing)>, StoreError> {
        let (found, slow) = {
            let tables = self.tables()?;
            let found = tables.rooms.get(&room).map(|record| {
                let standing = tables.standings.get(&(room, user)).copied();
                let stranger = Standing {
                    is_owner: record.owner_id == user,
                    ..Standing::default()
                };
                let mut standing = standing.unwrap_or(stranger);
                let mut answers = tables.poll_answers.keys();
                standing.has_answered =
                    answers.any(|&(poll, by, _)| (poll, by) == (record.poll, user));
                (record.clone(), standing)
            });
            (found, tables.slow.get(&room).copied())
        };
        if let Some(slow) = slow {
            std::thread::sleep(slow);
        }
        Ok(found)
    }

    fn book(&self, bookings: &[Booking]) -> Result<Verdict, StoreError> {
        Ok(self.tables()?.book_money(bookings))
    }

    fn exchange(&self, item: i32, booking: &Booking) -> Result<Verdict, StoreError> {
        let mut tables = self.tables.lock().unwrap();
        let stored = tables.furniture.get(&item);
        if stored.is_none_or(|stored| stored.owner != booking.user) {
            return Ok(Verdict::Refused(0));
        }
        let verdict = tables.book_money(std::slice::from_ref(booking));
        if verdict.first().is_some() {
            tables.furniture.remove(&item);
        }
        Ok(verdict)
    }

    fn assortment(&self) -> Result<Assortment, StoreError> {
        Ok(self.tables()?.assortment.clone())
    }

    fn buy(&self, order: &Order, _: &Fauna) -> Result<Outcome, StoreError> {
        let mut tables = self.tables()?;
        let mut receipt = Receipt::default();
        for good in &order.goods {
            if let Good::Badge(code) = good
                && tables.badges.contains(&(order.user, code.clone()))
            {
                return Ok(Outcome::Refused(Refusal::HasBadge));
            }
            if let Good::Habbicon { id, is_sold } = good
                && let Err(why) = tables.album_of(order.user).gift(*id, *is_sold)
            {
                return Ok(Outcome::Refused(match why {
                    octane_server::habbicon::Refusal::Already => Refusal::HasHabbicon,
                    _ => Refusal::Impossible,
                }));
            }
        }
        if let Some(copy) = order.edition
            && tables.orders.iter().any(|sold| {
                sold.offer == order.offer
                    && sold.edition.is_some_and(|sold| sold.number == copy.number)
            })
        {
            return Ok(Outcome::Refused(Refusal::Taken));
        }
        let (credits, points) = order.charge();
        let part = |currency, amount| {
            Booking::purchase(order.user, currency, amount, ("a purchase", "part"), false)
        };
        let bookings: Vec<Booking> = [
            part(Currency::CREDITS, credits),
            part(order.currency, points),
        ]
        .into_iter()
        .filter(|booking| booking.amount != 0)
        .collect();
        let Verdict::Done(lines) = tables.book_money(&bookings) else {
            return Ok(Outcome::Refused(Refusal::TooPoor));
        };
        let paid = bookings.iter().zip(lines);
        receipt.paid = paid
            .map(|(booking, line)| (booking.currency, booking.amount, line))
            .collect();
        for good in &order.goods {
            tables.hand_over(order, good, &mut receipt);
        }
        for &(article, cloth) in &order.unlocks {
            let mut bought = receipt.furniture.iter();
            let place = bought.position(|item| item.article == article).unwrap();
            let item = receipt.furniture.remove(place);
            tables.furniture.remove(&item.id);
            tables.redeemed.push((order.user, cloth));
            receipt.unlocked.push(cloth);
        }
        tables.orders.push(order.clone());
        let bought = tables.bought.entry(order.user).or_default();
        bought.insert(0, order.offer);
        Ok(Outcome::Done(Box::new(receipt)))
    }

    fn join_club(&self, joining: &Joining) -> Result<Joined, StoreError> {
        let mut tables = self.tables()?;
        let bill = joining.bill;
        let bookings: Vec<Booking> = [
            (Currency::CREDITS, bill.credits),
            (bill.currency, bill.points),
        ]
        .into_iter()
        .filter(|(_, price)| *price > 0)
        .map(|(currency, price)| {
            Booking::purchase(joining.payer, currency, price, ("the club", "part"), true)
        })
        .collect();
        let Verdict::Done(lines) = tables.book_money(&bookings) else {
            return Ok(Joined::TooPoor);
        };
        let membership = if joining.club == Club::Builders {
            let (membership, allotment) = tables.loans.builders.entry(joining.user).or_default();
            *allotment = allotment.and(joining.allotment);
            membership
        } else {
            tables.memberships.entry(joining.user).or_default()
        };
        let is_new = !membership.runs(joining.now);
        if is_new && bill.seconds > 0 {
            (membership.since, membership.until) = (joining.now, joining.now);
            membership.is_open = true;
        }
        membership.until += i64::from(bill.seconds);
        Ok(Joined::Done {
            membership: *membership,
            is_new,
            paid: bookings
                .iter()
                .zip(lines)
                .map(|(booking, line)| (booking.currency, booking.amount, line))
                .collect(),
        })
    }

    fn give(&self, order: &Order, parcel: &Parcel, fauna: &Fauna) -> Result<Outcome, StoreError> {
        let outcome = self.buy(order, fauna)?;
        let Outcome::Done(mut receipt) = outcome else {
            return Ok(outcome);
        };
        let mut tables = self.tables()?;
        let contents: Vec<i32> = receipt.furniture.iter().map(|item| item.id).collect();
        for item in &contents {
            tables.furniture.get_mut(item).unwrap().owner = 0;
        }
        let id = tables.furniture.keys().last().map_or(1, |last| last + 1);
        let card = Gift {
            contents: Some(contents),
            ..parcel.card.clone()
        };
        let gift = StoredItem {
            article: parcel.wrapping,
            state: card.write(),
            ..sample::stored(id, parcel.to)
        };
        tables.furniture.insert(id, gift.clone());
        receipt.furniture = vec![gift];
        Ok(Outcome::Done(receipt))
    }

    fn dealings(&self, user: i32, deal: i32) -> Result<Dealings, StoreError> {
        Ok(*self.tables()?.dealings.entry((user, deal)).or_default())
    }

    fn leave_deal(&self, user: i32, deal: i32, state: i32) -> Result<(), StoreError> {
        if let Some(dealings) = self.tables()?.dealings.get_mut(&(user, deal)) {
            dealings.state = state;
        }
        Ok(())
    }

    fn strike(
        &self,
        order: &Order,
        bargain: &Bargain,
        fauna: &Fauna,
    ) -> Result<Struck, StoreError> {
        let mut struck = Struck::default();
        for _ in 0..bargain.times {
            match self.buy(order, fauna)? {
                Outcome::Done(receipt) => struck.receipts.push(*receipt),
                Outcome::Refused(refusal) => {
                    struck.refusal = Some(refusal);
                    break;
                }
            }
        }
        let times = i32::try_from(struck.receipts.len()).unwrap();
        let price = [
            (Currency::CREDITS, bargain.credits * times),
            (bargain.currency, bargain.points * times),
        ];
        let mut tables = self.tables()?;
        for (currency, amount) in price.into_iter().filter(|(_, amount)| *amount > 0) {
            let booking = Booking::purchase(order.user, currency, amount, ("deal", "price"), false);
            let Verdict::Done(lines) = tables.book_money(&[booking]) else {
                panic!("they have the money");
            };
            struck.paid.push((currency, amount, lines[0]));
        }
        tables
            .dealings
            .entry((order.user, bargain.deal))
            .or_default()
            .had += times;
        Ok(struck)
    }

    fn addressee(
        &self,
        name: &str,
        sender: i32,
        badges: &[String],
    ) -> Result<Option<Addressee>, StoreError> {
        let tables = self.tables()?;
        // As it is spelled, which is how the older structure compares.
        let id = name.strip_prefix("user-").and_then(|id| id.parse().ok());
        Ok(id.map(|id| Addressee {
            id,
            blocks_sender: tables.blocked.contains(&(id, sender)),
            has_badge: badges
                .iter()
                .any(|badge| tables.badges.contains(&(id, badge.clone()))),
        }))
    }

    fn empty_broken(&self, remains: &Remains) -> Result<Option<Vec<StoredItem>>, StoreError> {
        let mut tables = self.tables()?;
        let was = tables.furniture.get(&remains.item).cloned();
        if remains.is_gone && tables.furniture.remove(&remains.item).is_none() {
            return Ok(None);
        }
        let was = was.unwrap_or_else(|| sample::stored(0, remains.finder));
        let Some(article) = remains.prize else {
            return Ok(Some(Vec::new()));
        };
        let prize = StoredItem {
            id: tables
                .furniture
                .keys()
                .max()
                .map_or(1, |last| last + 1)
                .max(was.id + 1),
            article,
            owner: remains.finder,
            state: remains.state.clone(),
            limited: None,
            place: octane_server::furniture::Place {
                room: 0,
                ..was.place.clone()
            },
            ..was
        };
        tables.furniture.insert(prize.id, prize.clone());
        Ok(Some(vec![prize]))
    }

    fn let_space(&self, tenancy: &Tenancy) -> Result<Let, StoreError> {
        let mut tables = self.tables()?;
        let is_free = tables
            .furniture
            .get(&tenancy.item)
            .is_some_and(|item| !Lease::read(&item.state).holds(tenancy.now));
        if !is_free {
            return Ok(Err(Hindrance::Taken));
        }
        let bookings: Vec<_> = tenancy.booking.iter().cloned().collect();
        let Verdict::Done(lines) = tables.book_money(&bookings) else {
            return Ok(Err(Hindrance::TooDear));
        };
        let item = tables.furniture.get_mut(&tenancy.item).unwrap();
        item.state = tenancy.lease.state();
        Ok(Ok(lines.first().copied()))
    }

    fn vacate(&self, item: i32, tenant: i32) -> Result<(), StoreError> {
        let entry = format!("{tenant} left {item}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn plants_in(&self, room: i32) -> Result<HashMap<ItemId, Plant>, StoreError> {
        let tables = self.tables()?;
        let is_there = |id: &ItemId| tables.furniture[&id.get()].place.room == room;
        let plants = tables.plants.iter().filter(|(id, _)| is_there(id));
        Ok(plants.map(|(&id, &plant)| (id, plant)).collect())
    }

    fn keep_plant(&self, plant: ItemId, is: Option<Plant>) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        match is {
            Some(is) => tables.plants.insert(plant, is),
            None => tables.plants.remove(&plant),
        };
        Ok(())
    }

    fn keep_scores(&self, room: i32, results: &Results) -> Result<(), StoreError> {
        self.tables()?.scores.push((room, results.clone()));
        Ok(())
    }

    fn mark_scores(&self, board: ItemId, marking: &Marking) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let Some(board) = tables.furniture.get_mut(&board.get()) else {
            return Ok(());
        };
        let marks = &mut board.scores.get_or_insert_default().all;
        match marking {
            Marking::Added(mark) => marks.push(mark.clone()),
            Marking::Raised { users, from, to } => {
                let is_it = |mark: &&mut Mark| mark.users == *users && mark.score == *from;
                match marks.iter_mut().find(is_it) {
                    Some(mark) => *mark = to.clone(),
                    None => marks.push(to.clone()),
                }
            }
            Marking::Dropped(gone) => {
                for gone in gone {
                    let place = marks.iter().position(|mark| mark == gone);
                    place.map(|place| marks.remove(place));
                }
            }
            Marking::Wiped => marks.clear(),
        }
        Ok(())
    }

    fn clear_lost_scores(&self) -> Result<(), StoreError> {
        Ok(())
    }

    fn playlists(&self) -> Result<Vec<(i32, String)>, StoreError> {
        Ok(self.tables()?.playlists.clone())
    }

    fn add_playlist(&self, number: i32, playlist: &str) -> Result<(), StoreError> {
        let listed = (number, playlist.to_owned());
        self.tables()?.playlists.push(listed);
        Ok(())
    }

    fn songs(&self) -> Result<Vec<Song>, StoreError> {
        Ok(self.tables()?.songs.clone())
    }

    fn music_in(&self, room: i32) -> Result<Option<Pause>, StoreError> {
        Ok(self.tables()?.music.get(&room).copied())
    }

    fn set_jukebox(&self, room: i32, jukebox: Option<ItemId>) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.music.remove(&room);
        if let Some(jukebox) = jukebox {
            let pause = Pause {
                jukebox,
                played: None,
            };
            tables.music.insert(room, pause);
        }
        Ok(())
    }

    fn keep_song(&self, room: i32, playing: Option<(ItemId, u32)>) -> Result<(), StoreError> {
        if let Some(pause) = self.tables()?.music.get_mut(&room) {
            pause.played = playing;
        }
        Ok(())
    }

    fn discs_in(&self, jukebox: ItemId) -> Result<Vec<StoredItem>, StoreError> {
        let tables = self.tables()?;
        let discs = tables.discs.iter().filter(|(of, _)| *of == jukebox);
        Ok(discs
            .filter_map(|(_, disc)| tables.furniture.get(&disc.get()).cloned())
            .collect())
    }

    fn put_disc(&self, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.discs.push((jukebox, disc));
        tables.furniture.get_mut(&disc.get()).unwrap().place.room = -1;
        Ok(())
    }

    fn take_disc(&self, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.discs.retain(|listed| *listed != (jukebox, disc));
        tables.furniture.get_mut(&disc.get()).unwrap().place.room = 0;
        Ok(())
    }

    fn name_of(&self, user: i32) -> Result<Option<String>, StoreError> {
        Ok((user == 7).then(|| "seven".to_owned()))
    }

    fn web_keys(&self, room: i32) -> Result<Vec<WebKeys>, StoreError> {
        let boxes = self.items(|item| item.place.room == room && !item.setup.is_empty())?;
        let kind = BoxKind::named("wf_xtra_var_web_api").unwrap();
        let keys = boxes.iter().filter_map(|stored| {
            let nothing = octane_game::Arrangement::new(Vec::new(), [], false);
            let Some(Setup::Extra(Extra::WebApi(keys))) =
                octane_server::wired::stored::read(kind, &stored.setup, &nothing)
            else {
                return None;
            };
            let keys = keys.bound_to(ItemId::new(stored.id), stored.owner);
            keys.read.is_some().then_some(keys)
        });
        Ok(keys.collect())
    }

    fn faces(&self, users: &[i32]) -> Result<Vec<Face>, StoreError> {
        let tables = self.tables()?;
        let accounts = tables.tickets.values();
        let sought = accounts.filter(|account| users.contains(&account.id));
        let faces = sought.map(|account| Face {
            user: account.id,
            name: account.name.clone(),
            figure: account.figure.clone(),
        });
        Ok(faces.collect())
    }

    fn mysteries(&self, colour: Option<&str>) -> Result<Vec<(i32, i32)>, StoreError> {
        let tables = self.tables()?;
        let mysteries = tables.mysteries.iter();
        let fitting = mysteries.filter(|(of, ..)| of.is_empty() || Some(of.as_str()) == colour);
        Ok(fitting.map(|&(_, offer, weight)| (offer, weight)).collect())
    }

    fn share_out(&self, haul: &Haul) -> Result<Option<[Vec<StoredItem>; 2]>, StoreError> {
        let mut tables = self.tables()?;
        let spent = haul
            .spent
            .map(|(item, _)| tables.furniture.get(&item).cloned());
        let [Some(casket), Some(key)] = spent else {
            return Ok(None);
        };
        let mut id = casket.id.max(key.id);
        let mut shares = [Vec::new(), Vec::new()];
        for (was, (prizes, share)) in [casket, key]
            .into_iter()
            .zip(haul.prizes.iter().zip(&mut shares))
        {
            tables.furniture.remove(&was.id);
            for &article in prizes {
                id += 1;
                let mut prize = was.clone();
                (prize.id, prize.article, prize.place.room) = (id, article, 0);
                prize.state = String::new();
                tables.furniture.insert(id, prize.clone());
                share.push(prize);
            }
        }
        Ok(Some(shares))
    }

    fn unwrap_gift(
        &self,
        gift: i32,
        owner: i32,
        contents: &[i32],
        money: Option<&Booking>,
    ) -> Result<Option<Unwrapped>, StoreError> {
        let mut tables = self.tables()?;
        if tables.furniture.remove(&gift).is_none() {
            return Ok(None);
        }
        let mut unwrapped = Unwrapped::default();
        for item in contents {
            if let Some(item) = tables.furniture.get_mut(item) {
                item.owner = owner;
                unwrapped.furniture.push(item.clone());
            }
        }
        if let Some(booking) = money
            && let Verdict::Done(lines) = tables.book_money(std::slice::from_ref(booking))
        {
            unwrapped.money = lines.into_iter().next();
        }
        Ok(Some(unwrapped))
    }

    fn leave_club(&self, user: i32, limits: Limits, _: i64) -> Result<(), StoreError> {
        self.tables()?.left_the_club.push((user, limits));
        Ok(())
    }

    fn spent_since_payday(&self, user: i32, _: &Payday) -> Result<i32, StoreError> {
        Ok(self.tables()?.spent.get(&user).copied().unwrap_or(0))
    }

    fn hold_payday(&self, payday: &Payday, next: &str, now: i64) -> Result<Vec<i32>, StoreError> {
        let mut tables = self.tables()?;
        next.clone_into(&mut tables.next_payday);
        let members = tables.memberships.iter();
        let owed: Vec<(i32, i32, String)> = members
            .filter(|(_, club)| club.runs(now))
            .map(|(user, club)| {
                let spent = tables.spent.get(user).copied().unwrap_or(0);
                let due = payday.due(club.since, spent, now);
                (*user, due.total(), payday.currency.clone())
            })
            .filter(|(_, due, _)| *due > 0)
            .collect();
        tables.owed.extend(owed.iter().cloned());
        Ok(owed.into_iter().map(|(user, ..)| user).collect())
    }

    fn fetch_paydays(&self, user: i32) -> Result<Vec<Payment>, StoreError> {
        let mut tables = self.tables()?;
        let (theirs, others): (Vec<_>, Vec<_>) = std::mem::take(&mut tables.owed)
            .into_iter()
            .partition(|(whose, ..)| *whose == user);
        tables.owed = others;
        Ok(theirs
            .into_iter()
            .map(|(_, amount, currency)| Payment {
                amount,
                booked: Payday::paid_in(&currency).and_then(|currency| {
                    let booking = Booking::grant(user, currency, amount, "payday");
                    match tables.book_money(&[booking]) {
                        Verdict::Done(lines) => Some((currency, lines.into_iter().next()?)),
                        Verdict::Refused(_) => None,
                    }
                }),
            })
            .collect())
    }

    fn give_club_gift(&self, choice: &Choice) -> Result<Option<Vec<StoredItem>>, StoreError> {
        let mut tables = self.tables()?;
        let taken = tables.club_gifts.iter();
        let taken = taken.filter(|other| other.user == choice.user).count();
        if i64::try_from(taken).unwrap() >= choice.gifts {
            return Ok(None);
        }
        let mut given = Vec::new();
        for &article in &choice.articles {
            let id = tables.furniture.keys().last().map_or(1, |last| last + 1);
            let item = StoredItem {
                article,
                ..sample::stored(id, choice.user)
            };
            tables.furniture.insert(id, item.clone());
            given.push(item);
        }
        tables.club_gifts.push(choice.clone());
        Ok(Some(given))
    }

    fn voucher(&self, code: &str, user: i32) -> Result<Option<(Voucher, Validity)>, StoreError> {
        let tables = self.tables()?;
        let voucher = tables.vouchers.iter().find(|voucher| voucher.code == code);
        Ok(voucher.map(|voucher| (voucher.clone(), tables.validity(voucher, user))))
    }

    fn take_voucher(&self, redemption: &Redemption, fauna: &Fauna) -> Result<Redeemed, StoreError> {
        let (voucher, user) = (&redemption.voucher, redemption.user);
        let validity = self.tables()?.validity(voucher, user);
        if validity != Validity::Good {
            if validity == Validity::UsedUp {
                let mut tables = self.tables()?;
                tables.vouchers.retain(|other| other.id != voucher.id);
            }
            return Ok(Redeemed::Not(validity));
        }
        let receipt = match &redemption.order {
            None => Box::default(),
            Some(order) => match self.buy(order, fauna)? {
                Outcome::Done(receipt) => receipt,
                Outcome::Refused(refusal) => return Ok(Redeemed::Refused(refusal)),
            },
        };
        let mut tables = self.tables()?;
        let bookings = voucher.bookings(user);
        let Verdict::Done(lines) = tables.book_money(&bookings) else {
            return Ok(Redeemed::TooMuch);
        };
        tables.handed_in.push((voucher.id, user));
        let given = bookings.iter().zip(lines);
        Ok(Redeemed::Done {
            receipt,
            given: given
                .map(|(booking, line)| (booking.currency, booking.amount, line))
                .collect(),
        })
    }

    fn inside(&self, room: i32) -> Result<Option<Vec<(i32, i64)>>, StoreError> {
        Ok(self.tables()?.inside.get(&room).cloned())
    }

    fn buy_room(&self, sale: &Sale) -> Result<Sold, StoreError> {
        let mut tables = self.tables()?;
        let sold = tables.sold.clone();
        tables.sales.push(sale.clone());
        Ok(sold.unwrap_or(Sold::NoRoom))
    }

    fn list_room(&self, listing: &ForSale) -> Result<Option<i32>, StoreError> {
        let mut tables = self.tables()?;
        let page = 70;
        tables.assortment.pages.push(StoredPage {
            id: page,
            parent: listing.parent,
            name: format!("room_bundle_{}", listing.room),
            layout: "room_bundle".to_owned(),
            room: listing.room,
            min_rank: listing.min_rank,
            is_visible: true,
            is_enabled: true,
            ..StoredPage::default()
        });
        tables.assortment.offers.push(StoredOffer {
            id: page,
            page,
            name: "room_bundle".to_owned(),
            credits: listing.credits,
            points: listing.points,
            currency: listing.currency,
            amount: 1,
            ..StoredOffer::default()
        });
        Ok(Some(page))
    }

    fn bought_by(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        Ok(self
            .tables()?
            .bought
            .get(&user)
            .cloned()
            .unwrap_or_default())
    }

    fn newest_seen(&self, user: i32) -> Result<i32, StoreError> {
        Ok(self.tables()?.newest_seen.get(&user).copied().unwrap_or(0))
    }

    fn see_newest(&self, user: i32, offer: i32) -> Result<(), StoreError> {
        self.tables()?.newest_seen.insert(user, offer);
        Ok(())
    }

    fn trade(&self, deal: &Deal) -> Result<Verdict, StoreError> {
        let mut tables = self.tables.lock().unwrap();
        let [one, two] = &deal.parties;
        for (from, to) in [(one, two), (two, one)] {
            for (item, _) in &from.gives {
                let stored = tables.furniture.get(item);
                if to.user == from.user || stored.is_none_or(|stored| stored.owner != from.user) {
                    return Ok(Verdict::Refused(0));
                }
            }
        }
        let verdict = tables.book_money(&deal.bookings(1));
        if matches!(verdict, Verdict::Done(_)) {
            for (from, to) in [(one, two), (two, one)] {
                for (item, credits) in &from.gives {
                    if *credits > 0 {
                        tables.furniture.remove(item);
                    } else {
                        tables.furniture.get_mut(item).unwrap().owner = to.user;
                    }
                }
            }
        }
        tables.deals.push(deal.clone());
        Ok(verdict)
    }

    fn allow_trading(&self, user: i32, is_allowed: bool) -> Result<(), StoreError> {
        let mut tables = self.tables.lock().unwrap();
        tables.traders.insert(user, is_allowed);
        Ok(())
    }

    fn user_called(&self, name: &str) -> Result<Option<(i32, i32)>, StoreError> {
        let tables = self.tables.lock().unwrap();
        let mut accounts = tables.tickets.values();
        let found = accounts.find(|account| account.name == name);
        let found = found.map(|account| (account.id, account.rank.id));
        Ok(found.or_else(|| tables.come.get(name).copied()))
    }

    fn clothing(&self) -> Result<Vec<Cloth>, StoreError> {
        Ok(self.tables()?.clothing.clone())
    }

    fn give_effect(&self, gift: &EffectGift) -> Result<Given, StoreError> {
        let mut tables = self.tables()?;
        if tables.effects.contains(&(gift.user, gift.effect)) {
            return Ok(Given::Known { lasts: 0, left: 0 });
        }
        tables.effects.push((gift.user, gift.effect));
        Ok(Given::New)
    }

    fn begin_effect(&self, user: i32, effect: i32, _: i64) -> Result<(), StoreError> {
        self.tables()?.effects_begun.push((user, effect));
        Ok(())
    }

    fn end_effect(&self, user: i32, effect: i32, _: i64) -> Result<(), StoreError> {
        self.tables()?.effects_over.push((user, effect));
        Ok(())
    }

    fn redeem_clothing(&self, user: i32, cloth: i32, item: i32) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let is_theirs = tables.furniture.get(&item).is_some_and(|i| i.owner == user);
        if is_theirs {
            tables.furniture.remove(&item);
            tables.redeemed.push((user, cloth));
        }
        Ok(is_theirs)
    }

    fn recipes(&self) -> Result<Recipes, StoreError> {
        Ok(self.tables()?.recipes.clone())
    }

    fn wheel(&self) -> Result<Wheel, StoreError> {
        Ok(self.tables()?.wheel.clone())
    }

    fn wheel_balance(&self, user: i32, day: i32, free: i32) -> Result<Turns, StoreError> {
        Ok(self.tables()?.turns(user, day, free))
    }

    fn spin_wheel(&self, spin: &Spin) -> Result<(Turns, Option<Receipt>), StoreError> {
        let mut tables = self.tables()?;
        let mut turns = tables.turns(spin.user, spin.day, spin.free);
        if turns.free > 0 {
            turns.free -= 1;
        } else if turns.extra > 0 {
            turns.extra -= 1;
        } else {
            return Ok((turns, None));
        }
        let mut receipt = Receipt::default();
        match &spin.gift {
            Won::Spins(more) => turns.extra += more,
            Won::Present(present) => receipt = tables.give(present).unwrap(),
        }
        let kept = (spin.day, turns.free, turns.extra);
        tables.spins.insert(spin.user, kept);
        Ok((turns, Some(receipt)))
    }

    fn note_winner(&self, _: i32, winner: &Winner, _: i64) -> Result<(), StoreError> {
        self.tables()?.wheel.won(winner.clone());
        Ok(())
    }

    fn buy_spin(
        &self,
        booking: &Booking,
        day: i32,
        free: i32,
    ) -> Result<(Turns, Option<Booked>), StoreError> {
        let mut tables = self.tables()?;
        let mut turns = tables.turns(booking.user, day, free);
        let Verdict::Done(lines) = tables.book_money(std::slice::from_ref(booking)) else {
            return Ok((turns, None));
        };
        turns.extra += 1;
        let kept = (day, turns.free, turns.extra);
        tables.spins.insert(booking.user, kept);
        Ok((turns, lines.first().copied()))
    }

    fn put_slices(&self, slices: &[Slice]) -> Result<Vec<Slice>, StoreError> {
        let mut tables = self.tables()?;
        let slices: Vec<Slice> = (100..)
            .zip(slices)
            .map(|(new, slice)| Slice {
                id: if slice.id > 0 { slice.id } else { new },
                ..slice.clone()
            })
            .collect();
        tables.wheel.slices.clone_from(&slices);
        Ok(slices)
    }

    fn polls(&self) -> Result<Polls, StoreError> {
        let tables = self.tables()?;
        Ok(Polls::new(
            tables.polls.clone(),
            tables.poll_questions.clone(),
        ))
    }

    fn answer_poll(
        &self,
        user: i32,
        reply: &Reply,
        finish: Option<&Finish>,
    ) -> Result<Option<Earned>, StoreError> {
        let mut tables = self.tables()?;
        let answers = &mut tables.poll_answers;
        answers.insert((reply.poll, user, reply.question), reply.text());
        let is_done = |one: &i32| answers.contains_key(&(reply.poll, user, *one));
        let Some(finish) = finish.filter(|finish| finish.questions.iter().all(is_done)) else {
            return Ok(None);
        };
        let badge = (user, finish.badge.clone());
        if tables.badges.contains(&badge) {
            return Ok(Some(Earned::Before));
        }
        tables.badges.push(badge);
        Ok(Some(Earned::Badge(NewBadge {
            id: tables.badges.len().try_into().unwrap(),
            code: finish.badge.clone(),
            owners: 1,
        })))
    }

    fn decline_poll(&self, user: i32, poll: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.poll_answers.insert((poll, user, 0), String::new());
        Ok(())
    }

    fn set_poll(&self, room: i32, poll: i32) -> Result<(), StoreError> {
        self.tables()?.rooms.get_mut(&room).unwrap().poll = poll;
        Ok(())
    }

    fn sounds(&self) -> Result<Vec<Sound>, StoreError> {
        let mut sounds = self.tables()?.sounds.clone();
        sounds.sort_by_key(|sound| (sound.place, sound.id));
        Ok(sounds)
    }

    fn put_sound(&self, staff: i32, draft: &PadDraft) -> Result<PadVerdict, StoreError> {
        let mut tables = self.tables()?;
        let last = tables.sounds.iter().map(|sound| sound.place).max();
        let id = if draft.id == 0 {
            let id = i32::try_from(tables.sounds.len()).unwrap() + 1;
            tables.sounds.push(Sound {
                id,
                place: last.unwrap_or(0) + 10,
                ..Sound::default()
            });
            id
        } else {
            draft.id
        };
        let Some(sound) = tables.sounds.iter_mut().find(|sound| sound.id == id) else {
            return Ok(Err(PadRefusal::Unknown));
        };
        *sound = Sound {
            id,
            name: draft.name.clone(),
            classname: draft.classname.clone(),
            url: draft.url.clone(),
            is_on: draft.is_on,
            place: sound.place,
            rank: draft.rank,
            pause: if draft.pause < 0 {
                sound.pause
            } else {
                draft.pause
            },
        };
        tables.sound_log.push((staff, draft.name.clone()));
        Ok(Ok(id))
    }

    fn order_sounds(&self, staff: i32, ids: &[i32]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        for (at, id) in (1..).zip(ids) {
            let sound = tables.sounds.iter_mut().find(|sound| sound.id == *id);
            sound.unwrap().place = at * 10;
        }
        tables.sound_log.push((staff, format!("{ids:?}")));
        Ok(())
    }

    fn make_furniture(
        &self,
        user: i32,
        article: i32,
        amount: u8,
    ) -> Result<Vec<StoredItem>, StoreError> {
        let makes_for = self.tables()?.makes_for;
        std::thread::sleep(makes_for);
        let mut tables = self.tables()?;
        let made = (0..amount).map(|_| {
            let id = tables.furniture.keys().last().map_or(1, |last| last + 1);
            let item = StoredItem {
                article,
                ..sample::stored(id, user)
            };
            tables.furniture.insert(id, item.clone());
            item
        });
        let made: Vec<StoredItem> = made.collect();
        tables.book.push(format!("{amount} made for {user}"));
        Ok(made)
    }

    fn donate(
        &self,
        user: i32,
        article: i32,
        state: &str,
        amount: u16,
    ) -> Result<Vec<StoredItem>, StoreError> {
        let mut tables = self.tables()?;
        let is_limited = |item: &StoredItem| item.article == article && item.limited.is_some();
        if tables.furniture.values().any(is_limited) {
            return Ok(Vec::new());
        }
        let made = (0..amount).map(|_| {
            let id = tables.furniture.keys().last().map_or(1, |last| last + 1);
            let item = StoredItem {
                article,
                state: state.to_owned(),
                ..sample::stored(id, user)
            };
            tables.furniture.insert(id, item.clone());
            item
        });
        Ok(made.collect())
    }

    fn take_furniture(
        &self,
        user: i32,
        items: &[ItemId],
    ) -> Result<Option<Vec<(i32, Emptied)>>, StoreError> {
        if self.tables()?.takes_nothing {
            return Ok(None);
        }
        let mut released = Vec::new();
        for &item in items {
            let held = self.tables()?.furniture.get(&item.get()).cloned();
            let Some(chest) = held.and_then(|held| held.chest) else {
                continue;
            };
            let payment = (chest.coins > 0).then(|| {
                let booking = Booking::grant(user, Currency::CREDITS, chest.coins, "a.chest");
                ChestPayment::AtOnce(booking)
            });
            let emptied = self.empty_chests(&Emptying {
                user,
                parts: vec![ChestPart {
                    chest: item,
                    items: chest.furniture.iter().map(|piece| piece.id).collect(),
                    coins: chest.coins,
                }],
                payment,
            })?;
            released.extend(emptied.map(|emptied| (user, emptied)));
        }
        let mut tables = self.tables()?;
        for item in items {
            let held = tables.furniture.get(&item.get());
            if held.is_some_and(|held| held.owner == user && held.place.room == 0) {
                tables.furniture.remove(&item.get());
                tables.forget_link(*item);
            }
        }
        Ok(Some(released))
    }

    fn open_soundboard(&self, room: i32, openness: Pressers) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.get_mut(&room).unwrap().soundboard = openness;
        Ok(())
    }

    fn set_sound_volume(&self, user: i32, volume: i32) -> Result<(), StoreError> {
        self.tables()?.sound_volumes.insert(user, volume);
        Ok(())
    }

    fn recycler_prizes(&self) -> Result<Vec<(i32, Prize)>, StoreError> {
        Ok(self.tables()?.prizes.clone())
    }

    fn recycle(&self, exchange: &Exchange) -> Result<Option<Exchanged>, StoreError> {
        let mut tables = self.tables()?;
        let user = exchange.user;
        let is_theirs = |id| tables.furniture.get(id).is_some_and(|i| i.owner == user);
        if !exchange.spent.iter().all(is_theirs) {
            return Ok(None);
        }
        let mut paid = None;
        if let Some(booking) = &exchange.booking {
            let Verdict::Done(lines) = tables.book_money(std::slice::from_ref(booking)) else {
                return Ok(None);
            };
            paid = lines.into_iter().next();
        }
        for item in &exchange.spent {
            tables.furniture.remove(item);
        }
        let mut item = sample::stored(5000, user);
        item.article = exchange.gives;
        item.state.clone_from(&exchange.day);
        tables.boxed.insert(5000, exchange.prize.number());
        tables.furniture.insert(5000, item.clone());
        let gives = vec![item];
        Ok(Some(Exchanged { gives, paid }))
    }

    fn open_box(&self, gift: i32, user: i32, _: i64) -> Result<Opened, StoreError> {
        let mut tables = self.tables()?;
        let prize = tables.boxed.remove(&gift).and_then(Prize::in_box);
        if tables.furniture.remove(&gift).is_none() {
            return Ok(Opened::Shut);
        }
        Ok(match prize {
            None => Opened::Empty,
            Some(Prize::Bubble(bubble)) => Opened::Bubble(bubble, true),
            Some(Prize::Furniture(article)) => {
                let mut item = sample::stored(6000, user);
                item.article = article;
                tables.furniture.insert(6000, item.clone());
                Opened::Furniture(vec![item])
            }
        })
    }

    fn collectible_products(&self) -> Result<Vec<Product>, StoreError> {
        Ok(self.tables()?.cabinet.products.clone())
    }

    fn collector(&self, user: i32) -> Result<Collector, StoreError> {
        Ok(self.tables()?.cabinet.collector(user))
    }

    fn raise_score(&self, user: i32, score: i32) -> Result<i32, StoreError> {
        Ok(self.tables()?.cabinet.raise(user, score))
    }

    fn collect(
        &self,
        user: i32,
        way: &Way,
        delivers: bool,
        now: i64,
    ) -> Result<Option<Gains>, StoreError> {
        Ok(self.tables()?.collect(user, way, delivers, now))
    }

    fn relics(&self) -> Result<Vec<Relic>, StoreError> {
        Ok(self.tables()?.cabinet.relics.clone())
    }

    fn stamp_offers(&self) -> Result<Vec<StampOffer>, StoreError> {
        Ok(self.tables()?.cabinet.offers.clone())
    }

    fn buy_stamps(
        &self,
        user: i32,
        amount: i32,
        booking: Option<&Booking>,
    ) -> Result<Option<(Option<Booked>, i32)>, StoreError> {
        Ok(self.tables()?.sell_stamps(user, amount, booking))
    }

    fn pass_collectibles_on(
        &self,
        users: (i32, i32),
        booking: Option<&Booking>,
    ) -> Result<Option<Handover>, StoreError> {
        Ok(self.tables()?.hand_on(users, booking))
    }

    fn outfits(&self, user: i32) -> Result<Vec<Outfit>, StoreError> {
        Ok(self.tables()?.cabinet.outfits(user))
    }

    fn outfit(&self, user: i32) -> Result<Option<WornOutfit>, StoreError> {
        Ok(self.tables()?.cabinet.worn.get(&user).cloned())
    }

    fn put_on(
        &self,
        user: i32,
        token: i64,
        look: (&str, Gender),
        _now: i64,
    ) -> Result<Option<Outfit>, StoreError> {
        Ok(self.tables()?.dress_up(user, token, look))
    }

    fn make(&self, making: &Making) -> Result<Made, StoreError> {
        let mut tables = self.tables()?;
        let mut left = tables.recipes.recipes.iter_mut();
        let left = left.find(|recipe| recipe.id == making.recipe).unwrap();
        if let Some(left) = &mut left.left {
            if *left <= 0 {
                return Ok(Made::SoldOut);
            }
            *left -= 1;
        }
        let user = making.user;
        for item in &making.spent {
            if tables
                .furniture
                .remove(item)
                .is_none_or(|item| item.owner != user)
            {
                return Err(StoreError::Panicked);
            }
        }
        let id = tables
            .furniture
            .keys()
            .max()
            .map_or(1000, |last| last + 1000);
        let mut item = sample::stored(id, user);
        item.article = making.reward;
        tables.furniture.insert(id, item.clone());
        let known = (user, making.recipe);
        let is_new = making.is_found && !tables.found.contains(&known);
        if is_new {
            tables.found.push(known);
        }
        Ok(Made::Item(vec![item], is_new))
    }

    fn catalogue(&self) -> Result<Vec<Article>, StoreError> {
        Ok(self.tables()?.catalogue.clone())
    }

    fn furniture_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError> {
        let slow = self.tables()?.slow_to_furnish.get(&room).copied();
        if let Some(slow) = slow {
            std::thread::sleep(slow);
        }
        self.items(|item| item.place.room == room)
    }

    fn boxes_in(&self, room: i32) -> Result<Vec<StoredItem>, StoreError> {
        self.items(|item| item.place.room == room && !item.setup.is_empty())
    }

    fn neighbour_rooms(&self, owner: i32, but: i32) -> Result<Vec<NeighbourRoom>, StoreError> {
        let slow = self.tables()?.slow_to_look_around;
        std::thread::sleep(slow);
        let rooms: BTreeMap<(String, i32), i32> = {
            let tables = self.tables()?;
            let rooms = tables.rooms.values();
            let theirs = rooms.filter(|room| room.owner_id == owner && room.id != but);
            theirs
                .map(|room| ((room.name.clone(), room.id), room.id))
                .collect()
        };
        let rooms = rooms.into_iter().map(|((title, _), room)| {
            let items = self.boxes_in(room)?;
            Ok(NeighbourRoom { room, title, items })
        });
        let rooms: Vec<NeighbourRoom> = rooms.collect::<Result<_, StoreError>>()?;
        let has_any = |room: &NeighbourRoom| !room.items.is_empty();
        Ok(rooms.into_iter().filter(has_any).collect())
    }

    fn owner_of(&self, room: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.tables()?.rooms.get(&room).map(|room| room.owner_id))
    }

    fn shared(&self, of: SharedId) -> Result<Vec<SharedValue>, StoreError> {
        let tables = self.tables()?;
        let all = tables.variables.iter();
        let is_of = |&(&(room, keeper, item), _): &(&(i32, Keeper, ItemId), &Held)| {
            (room, item) == (of.room, of.item) && !matches!(keeper, Keeper::Somebody(..=0))
        };
        let all = all.filter(is_of);
        Ok(all.map(|(&(_, keeper, _), &held)| (keeper, held)).collect())
    }

    fn furniture_of(&self, user: i32) -> Result<Vec<StoredItem>, StoreError> {
        if self.tables()?.refuses_inventories {
            return Err(StoreError::Panicked);
        }
        self.items(|item| item.owner == user && item.place.room == 0)
    }

    fn change_colour(&self, room: i32, item: ItemId, article: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let item = tables.furniture.get_mut(&item.get());
        if let Some(item) = item.filter(|item| item.place.room == room) {
            item.article = article;
        }
        Ok(())
    }

    fn put(&self, room: i32, record: &Record) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let item = tables.furniture.get_mut(&record.id.get()).unwrap();
        item.state.clone_from(&record.state);
        item.owner = record.owner;
        item.place.room = room;
        match &record.spot {
            Spot::Floor {
                position,
                rotation,
                z,
            } => {
                item.place.x = position.x.into();
                item.place.y = position.y.into();
                item.place.z = *z;
                item.place.rotation = rotation.rotation().into();
            }
            Spot::Wall(place) => place.as_str().clone_into(&mut item.place.wall),
        }
        Ok(())
    }

    fn put_away(&self, item: &Item) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let stored = tables.furniture.get_mut(&item.id.get()).unwrap();
        stored.place.room = 0;
        stored.state.clone_from(&item.state);
        // What is in a window goes along with it.
        if !matches!(item.definition.kind.nature, Nature::Window(_)) {
            stored.setup.clear();
        }
        tables.forget_link(item.id);
        Ok(())
    }

    fn discard_run_out(
        &self,
        item: ItemId,
        now: i64,
    ) -> Result<Option<(i32, Emptied)>, StoreError> {
        let mut tables = self.tables()?;
        let until = tables
            .furniture
            .get(&item.get())
            .and_then(|item| item.rented_until);
        if until.is_some_and(|until| until <= now + SLACK) {
            tables.furniture.remove(&item.get());
            tables.forget_link(item);
        }
        Ok(None)
    }

    fn extend_rent(&self, extension: &Extension) -> Result<Option<Extended>, StoreError> {
        let mut tables = self.tables()?;
        let item = extension.item.get();
        let Some(before) = tables
            .furniture
            .get(&item)
            .and_then(|item| item.rented_until)
        else {
            return Ok(None);
        };
        if before <= extension.now {
            return Ok(None);
        }
        let Verdict::Done(lines) = tables.book_money(&extension.bookings) else {
            return Ok(None);
        };
        let until = extension.until(before);
        tables.furniture.get_mut(&item).unwrap().rented_until = until;
        Ok(Some(Extended { until, lines }))
    }

    fn dress(&self, user: i32, figure: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let entry = format!("{user} wears {figure}");
        tables.book.push(entry);
        Ok(())
    }

    fn discard(&self, item: ItemId) -> Result<(), StoreError> {
        self.tables()?.furniture.remove(&item.get());
        Ok(())
    }

    fn wire(&self, item: ItemId, setup: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let stored = tables.furniture.get_mut(&item.get()).unwrap();
        setup.clone_into(&mut stored.setup);
        Ok(())
    }

    fn variables_in(&self, room: i32) -> Result<Vec<Remembered>, StoreError> {
        let tables = self.tables()?;
        let all = tables.variables.iter().filter(|((at, ..), _)| *at == room);
        Ok(all
            .map(|(&(_, keeper, id), &held)| (keeper, id, held))
            .collect())
    }

    fn tables_in(
        &self,
        room: i32,
        variable: Option<ItemId>,
    ) -> Result<Vec<RememberedTable>, StoreError> {
        let tables = self.tables()?;
        let all = tables.rows.iter();
        let all = all.filter(|((at, _, id), _)| *at == room && variable.is_none_or(|of| of == *id));
        Ok(all
            .map(|(&(_, keeper, id), rows)| (keeper, id, rows.clone()))
            .collect())
    }

    fn note_variable(&self, room: i32, entry: VariableEntry) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let tables = &mut *tables;
        let variables = &mut tables.variables;
        match entry {
            VariableEntry::Kept(keeper, id, held) => {
                variables.insert((room, keeper, id), held);
            }
            VariableEntry::Lost(keeper, id) => {
                variables.remove(&(room, keeper, id));
            }
            VariableEntry::Tabled(keeper, id, entry) => {
                let rows = tables.rows.entry((room, keeper, id)).or_default();
                note_table(rows, &entry);
            }
            VariableEntry::Untabled(keeper, id) => {
                tables.rows.remove(&(room, keeper, id));
            }
            VariableEntry::Gone(id, holder) => {
                let is_another = |(at, keeper, other): &(i32, Keeper, ItemId)| {
                    *at != room || *other != id || keeper.holder() != holder
                };
                variables.retain(|key, _| is_another(key));
                tables.rows.retain(|key, _| is_another(key));
            }
        }
        Ok(())
    }

    fn networks_of(&self, user: i32) -> Result<Networks, StoreError> {
        let tables = self.tables()?;
        let mut networks = tables.networks.get(&user).cloned().unwrap_or_default();
        for own in &mut networks.links {
            let is_owner = tables
                .rooms
                .get(&own.room)
                .is_some_and(|room| room.owner_id == user);
            let standing = tables.standings.get(&(own.room, user));
            own.is_trusted = is_owner || standing.is_some_and(|standing| standing.has_rights);
        }
        Ok(networks)
    }

    fn found_network(&self, user: i32, name: &str) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        tables.last_network += 1;
        let id = tables.last_network;
        let own = tables.networks.entry(user).or_default();
        own.all.push(Network {
            id,
            name: name.to_owned(),
        });
        Ok(id)
    }

    fn rename_network(&self, network: i32, name: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let mut all = tables.networks.values_mut().flat_map(|own| &mut own.all);
        if let Some(own) = all.find(|own| own.id == network) {
            name.clone_into(&mut own.name);
        }
        Ok(())
    }

    fn dissolve_network(&self, network: i32) -> Result<(), StoreError> {
        for own in self.tables()?.networks.values_mut() {
            own.all.retain(|other| other.id != network);
            for link in &mut own.links {
                link.network = link.network.filter(|&id| id != network);
            }
        }
        Ok(())
    }

    fn connect_link(&self, user: i32, set: &Endpoint) -> Result<Networks, StoreError> {
        let mut tables = self.tables()?;
        let links = &mut tables.networks.entry(user).or_default().links;
        links.retain(|own| own.link != set.link);
        links.push(*set);
        links.sort_by_key(|own| own.link);
        drop(tables);
        self.networks_of(user)
    }

    fn room_name(&self, room: i32) -> Result<Option<String>, StoreError> {
        Ok(self
            .tables()?
            .rooms
            .get(&room)
            .map(|room| room.name.clone()))
    }

    fn bots_in(&self, room: i32) -> Result<Vec<Lodger>, StoreError> {
        let tables = self.tables()?;
        let bots = tables.bots.values().filter(|(at, _)| *at == room);
        Ok(bots.map(|(_, lodger)| lodger.clone()).collect())
    }

    fn bots_of(&self, user: i32) -> Result<Vec<Bot>, StoreError> {
        if self.tables()?.refuses_inventories {
            return Err(StoreError::Panicked);
        }
        let mut bots: Vec<Bot> = self.bots_in(0)?.into_iter().map(|l| l.bot).collect();
        bots.retain(|bot| bot.owner.id == user);
        Ok(bots)
    }

    fn put_bot(&self, room: i32, lodger: &Lodger) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        *tables.bots.get_mut(&lodger.bot.id).unwrap() = (room, lodger.clone());
        Ok(())
    }

    fn put_bot_away(&self, bot: &Bot) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        assert!(tables.bots.contains_key(&bot.id));
        tables.lodge(bot.clone(), 0, 0, 0);
        Ok(())
    }

    fn delete_bots(&self, bots: &[BotId]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.bots.retain(|id, _| !bots.contains(id));
        Ok(())
    }

    fn pets_in(&self, room: i32, fauna: &Fauna) -> Result<Vec<Lodging>, StoreError> {
        let tables = self.tables()?;
        let pets = tables.pets.values().filter(|(at, _)| *at == room);
        let mut pets: Vec<Lodging> = pets.map(|(_, lodging)| lodging.clone()).collect();
        for Lodging { pet, .. } in &mut pets {
            pet.species = fauna.species(pet.species.number);
        }
        Ok(pets)
    }

    fn pets_of(&self, user: i32, fauna: &Fauna) -> Result<Vec<Pet>, StoreError> {
        let pets = self.pets_in(0, fauna)?.into_iter().map(|l| l.pet);
        Ok(pets.filter(|pet| pet.owner.id == user).collect())
    }

    fn unpack(
        &self,
        unpacking: &Unpacking,
        fauna: &Fauna,
    ) -> Result<Option<(Pet, Option<StoredItem>)>, StoreError> {
        let mut tables = self.tables()?;
        let last = tables.furniture.keys().max().copied().unwrap_or(0);
        if tables.furniture.remove(&unpacking.item).is_none() {
            return Ok(None);
        }
        let pet = Pet {
            name: unpacking.name.clone(),
            species: fauna.species(unpacking.pet.species),
            breed: unpacking.pet.breed,
            ..sample::pet(tables.pets.len().try_into().unwrap(), unpacking.owner)
        };
        tables.shelter(pet.clone(), 0, 0, 0);
        let nest = unpacking.nest.map(|article| StoredItem {
            article,
            ..sample::stored(last + 1, unpacking.owner)
        });
        if let Some(nest) = &nest {
            tables.furniture.insert(nest.id, nest.clone());
        }
        Ok(Some((pet, nest)))
    }

    fn pets_out(&self, user: i32) -> Result<Vec<Whereabouts>, StoreError> {
        let tables = self.tables()?;
        let pets = tables.pets.values();
        let out = pets.filter(|(room, lodging)| *room != 0 && lodging.pet.owner.id == user);
        Ok(out
            .map(|(room, Lodging { pet, .. })| Whereabouts {
                pet: pet.id,
                name: pet.name.clone(),
                species: pet.species.number,
                breed: pet.breed,
                colour: pet.colour.clone(),
                room: *room,
                room_name: format!("room-{room}"),
            })
            .collect())
    }

    fn put_pet(&self, room: i32, lodging: &Lodging) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        *tables.pets.get_mut(&lodging.pet.id).unwrap() = (room, lodging.clone());
        Ok(())
    }

    fn put_pet_away(&self, pet: &Pet) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        assert!(tables.pets.contains_key(&pet.id));
        tables.shelter(pet.clone(), 0, 0, 0);
        Ok(())
    }

    fn delete_pets(&self, pets: &[PetId]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.pets.retain(|id, _| !pets.contains(id));
        Ok(())
    }

    fn delete_furniture(&self, items: &[ItemId]) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables
            .furniture
            .retain(|id, item| item.place.room > 0 || !items.contains(&ItemId::new(*id)));
        Ok(())
    }

    fn fauna(&self) -> Result<Fauna, StoreError> {
        let tables = self.tables()?;
        let fauna: Fauna = tables.species.iter().cloned().collect();
        Ok(fauna.with_breeds(tables.breeds.clone()))
    }

    fn serves(&self) -> Result<Vec<Serve>, StoreError> {
        Ok(self.tables()?.serves.clone())
    }

    fn answers(&self) -> Result<Vec<(String, String)>, StoreError> {
        Ok(self.tables()?.answers.clone())
    }

    fn texts(&self) -> Result<HashMap<String, String>, StoreError> {
        Ok(self.tables()?.texts.clone())
    }

    fn words(&self) -> Result<Vec<Word>, StoreError> {
        Ok(self.tables()?.words.clone())
    }

    fn bubbles(&self) -> Result<Vec<Bubble>, StoreError> {
        Ok(self.tables()?.bubbles.clone())
    }

    fn leads_to(&self, item: ItemId) -> Result<Option<(i32, ItemId)>, StoreError> {
        let furniture = &self.tables()?.furniture;
        let to = furniture.get(&item.get()).and_then(|item| item.leads_to);
        let to = to.and_then(|to| furniture.get(&to));
        let to = to.filter(|to| to.place.room > 0);
        Ok(to.map(|to| (to.place.room, ItemId::new(to.id))))
    }

    fn another_hopper(&self, item: ItemId, kind: i32) -> Result<Option<(i32, ItemId)>, StoreError> {
        let tables = self.tables()?;
        let mut others = tables.furniture.values().filter(|other| {
            let room = tables.rooms.get(&other.place.room);
            other.id != item.get()
                && other.article == kind
                && room.is_some_and(|room| room.access == Access::Open)
        });
        Ok(others
            .next()
            .map(|other| (other.place.room, ItemId::new(other.id))))
    }

    fn relink(&self, one: ItemId, other: ItemId) -> Result<Vec<ItemId>, StoreError> {
        let mut tables = self.tables()?;
        let pair = [one.get(), other.get()];
        let mut left = Vec::new();
        for item in tables.furniture.values_mut() {
            if !pair.contains(&item.id) && item.leads_to.is_some_and(|to| pair.contains(&to)) {
                item.leads_to = None;
                left.push(ItemId::new(item.id));
            }
        }
        for (from, to) in [(pair[0], pair[1]), (pair[1], pair[0])] {
            if let Some(item) = tables.furniture.get_mut(&from) {
                item.leads_to = Some(to);
            }
        }
        Ok(left)
    }

    fn lights(&self, room: i32) -> Result<Lights, StoreError> {
        let tables = self.tables()?;
        Ok(tables.lights.get(&room).cloned().unwrap_or_default())
    }

    fn light(&self, room: i32, lights: &Lights) -> Result<(), StoreError> {
        self.tables()?.lights.insert(room, lights.clone());
        Ok(())
    }

    fn banned_words(&self, room: i32) -> Result<Vec<String>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.banned_words.get(&room).cloned().unwrap_or_default())
    }

    fn log(&self, entry: &Entry) -> Result<(), StoreError> {
        self.tables()?.chatlog.push(entry.clone());
        Ok(())
    }

    fn mute(&self, user: i32, until: i64) -> Result<(), StoreError> {
        let entry = format!("{user} muted until {until}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ignore(&self, user: i32, other: i32, no_longer: Option<i32>) -> Result<(), StoreError> {
        let entry = format!("{user} ignores {other} for {no_longer:?}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn stop_ignoring(&self, user: i32, other: i32) -> Result<(), StoreError> {
        let entry = format!("{user} hears {other}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn choose_bubble(
        &self,
        user: i32,
        bubble: i32,
        text_size: Option<i32>,
    ) -> Result<(), StoreError> {
        let entry = format!("{user} talks in {bubble} at {text_size:?}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn askers(&self, user: i32) -> Result<Vec<Asker>, StoreError> {
        let tables = self.tables()?;
        let requests = tables.requests.iter().filter(|(to, _)| *to == user);
        let asker = |&(_, from): &(i32, i32)| Asker {
            id: from,
            name: format!("user-{from}"),
            figure: "hd-180-1".to_owned(),
        };
        Ok(requests.map(asker).collect())
    }

    fn prospect(&self, whom: &Whom, asker: i32) -> Result<Option<Prospect>, StoreError> {
        let tables = self.tables()?;
        let id = match whom {
            Whom::User(id) => Some(*id),
            Whom::Called(name) => name
                .to_lowercase()
                .strip_prefix("user-")
                .and_then(|n| n.parse().ok()),
        };
        // Nobody else lives here.
        let Some(id) = id.filter(|id| (1..100).contains(id)) else {
            return Ok(None);
        };
        let them = tables.prospects.get(&id).copied().unwrap_or(Prospect {
            rank: 1,
            most: 300,
            ..Prospect::default()
        });
        Ok(Some(Prospect {
            id,
            is_asked: tables.requests.contains(&(id, asker)),
            has_asked: tables.requests.contains(&(asker, id)),
            ..them
        }))
    }

    fn ask_for_friendship(&self, asker: i32, user: i32) -> Result<(), StoreError> {
        self.tables()?.requests.push((user, asker));
        Ok(())
    }

    fn befriend(&self, asker: i32, acceptor: i32, _now: i64) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        if !tables.requests.contains(&(acceptor, asker)) {
            return Ok(false);
        }
        let two = [(acceptor, asker), (asker, acceptor)];
        tables.requests.retain(|request| !two.contains(request));
        tables.friends.push((asker, acceptor));
        Ok(true)
    }

    fn friend_in(&self, user: i32, other: i32) -> Result<Option<Friend>, StoreError> {
        let tables = self.tables()?;
        let are =
            tables.friends.contains(&(user, other)) || tables.friends.contains(&(other, user));
        Ok(are.then(|| Friend::new(&sample::account(other))))
    }

    fn forget_requests(&self, one: i32, other: i32) -> Result<(), StoreError> {
        let two = [(one, other), (other, one)];
        self.tables()?
            .requests
            .retain(|request| !two.contains(request));
        Ok(())
    }

    fn forget_all_requests(&self, user: i32) -> Result<(), StoreError> {
        self.tables()?.requests.retain(|&(to, _)| to != user);
        Ok(())
    }

    fn unfriend(&self, one: i32, other: i32) -> Result<(), StoreError> {
        let two = [(one, other), (other, one)];
        self.tables()?
            .friends
            .retain(|friends| !two.contains(friends));
        Ok(())
    }

    fn set_relation(&self, user: i32, friend: i32, relation: i32) -> Result<(), StoreError> {
        let line = format!("{user}: {friend} is {relation}");
        self.tables()?.friend_book.push(line);
        Ok(())
    }

    fn move_friend(&self, user: i32, friend: i32, heading: i32) -> Result<(), StoreError> {
        let line = format!("{user}: {friend} under {heading}");
        self.tables()?.friend_book.push(line);
        Ok(())
    }

    fn add_heading(&self, user: i32, name: &str) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        tables.friend_book.push(format!("{user}: new {name}"));
        Ok(i32::try_from(tables.friend_book.len()).unwrap() + 40)
    }

    fn rename_heading(&self, user: i32, heading: i32, name: &str) -> Result<(), StoreError> {
        let line = format!("{user}: {heading} says {name}");
        self.tables()?.friend_book.push(line);
        Ok(())
    }

    fn drop_heading(&self, user: i32, heading: i32) -> Result<(), StoreError> {
        let line = format!("{user}: no {heading}");
        self.tables()?.friend_book.push(line);
        Ok(())
    }

    fn people_called(&self, beginning: &str, most: u32) -> Result<Vec<Person>, StoreError> {
        self.tables()?
            .friend_book
            .push(format!("looked for {beginning}"));
        let person = |id: i32| Person {
            id,
            name: format!("user-{id}"),
            figure: "hd-180-1".to_owned(),
        };
        let people = (1..100)
            .map(person)
            .filter(|p| p.name.starts_with(beginning));
        Ok(people.take(usize::try_from(most).unwrap()).collect())
    }

    fn bring_letters_along(&self, user: i32) -> Result<(), StoreError> {
        let line = format!("the log of {user}");
        self.tables()?.letter_book.push(line);
        Ok(())
    }

    fn conversations(&self, user: i32) -> Result<Vec<Conversation>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.conversations.iter();
        let theirs = theirs.filter(|(_, members)| members.contains(&user));
        let conversation = |(&id, members): (&i32, &Vec<i32>)| {
            let with = members.iter().copied().find(|&member| member != user);
            let written: Vec<&Letter> = tables
                .letters
                .iter()
                .filter(|l| l.conversation == id)
                .collect();
            Conversation {
                id,
                is_group: members.len() > 2,
                with: with.filter(|_| members.len() == 2).unwrap_or(0),
                name: format!("user-{}", with.unwrap_or(0)),
                last: written.last().map_or(0, |letter| letter.id),
                unread: i32::try_from(written.iter().filter(|l| l.from != user).count()).unwrap(),
                at: 5,
            }
        };
        Ok(theirs.map(conversation).collect())
    }

    fn members(&self, conversation: i32) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        Ok(tables
            .conversations
            .get(&conversation)
            .cloned()
            .unwrap_or_default())
    }

    fn letters(
        &self,
        conversation: i32,
        _user: i32,
        before: i32,
        most: i32,
    ) -> Result<Vec<Letter>, StoreError> {
        let tables = self.tables()?;
        let letters = tables.letters.iter().rev();
        let letters = letters
            .filter(|l| l.conversation == conversation && (before == 0 || l.id < before))
            .cloned();
        Ok(letters.take(usize::try_from(most).unwrap()).collect())
    }

    fn write_to(&self, user: i32, draft: &Draft, now: i64) -> Result<Letter, StoreError> {
        let conversation = {
            let mut tables = self.tables()?;
            let two = vec![draft.from.min(user), draft.from.max(user)];
            let known = tables
                .conversations
                .iter()
                .find(|(_, members)| **members == two);
            let known = known.map(|(&id, _)| id);
            let id = known.unwrap_or(i32::try_from(tables.conversations.len()).unwrap() + 1);
            tables.conversations.insert(id, two);
            id
        };
        self.write_in(conversation, draft, now)
    }

    fn write_in(&self, conversation: i32, draft: &Draft, now: i64) -> Result<Letter, StoreError> {
        let mut tables = self.tables()?;
        let letter = Letter {
            id: i32::try_from(tables.letters.len()).unwrap() + 1,
            conversation,
            from: draft.from,
            kind: draft.kind,
            text: draft.text.clone(),
            extra: draft.extra.clone().unwrap_or_default(),
            at: now,
        };
        tables.letters.push(letter.clone());
        Ok(letter)
    }

    fn mark_read(&self, conversation: i32, user: i32, letter: i32) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let there_is = tables
            .letters
            .iter()
            .any(|l| l.id == letter && l.conversation == conversation);
        if there_is {
            let line = format!("{user} has read {letter}");
            tables.letter_book.push(line);
        }
        Ok(there_is)
    }

    fn throw_away_old_letters(&self) -> Result<bool, StoreError> {
        Ok(false)
    }

    fn log_letter(&self, from: i32, to: i32, text: &str, _now: i64) -> Result<(), StoreError> {
        let line = format!("{from} to {to}: {text}");
        self.tables()?.letter_book.push(line);
        Ok(())
    }

    fn keep_letter(&self, user: i32, from: i32, text: &str, now: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let letter = Waiting {
            id: i32::try_from(tables.waiting.len()).unwrap(),
            from,
            text: text.to_owned(),
            at: now,
        };
        tables.waiting.push((user, letter));
        Ok(())
    }

    fn hand_over(&self, user: i32) -> Result<Vec<Waiting>, StoreError> {
        let mut tables = self.tables()?;
        let (theirs, others) = std::mem::take(&mut tables.waiting)
            .into_iter()
            .partition(|(to, _)| *to == user);
        tables.waiting = others;
        let theirs: Vec<(i32, Waiting)> = theirs;
        Ok(theirs.into_iter().map(|(_, letter)| letter).collect())
    }

    fn ranks(&self) -> Result<Ranks, StoreError> {
        Ok(self.tables()?.ranks.clone())
    }

    fn log_command(&self, entry: &command::Entry) -> Result<(), StoreError> {
        self.tables()?.commands.push(entry.clone());
        Ok(())
    }

    fn keep_tags(&self, user: i32, tags: &[String]) -> Result<(), StoreError> {
        let entry = format!("{user} has the tags {}", tags.join(";"));
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn block_alerts(&self, user: i32, are_blocked: bool) -> Result<(), StoreError> {
        let entry = format!("{user} blocks alerts: {are_blocked}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_menu(&self, user: i32, menu: &str, are_whispers_off: bool) -> Result<(), StoreError> {
        let entry = format!("{user} likes the menu {menu}, without whispers: {are_whispers_off}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ignore_bots(&self, user: i32, are_ignored: bool) -> Result<(), StoreError> {
        let entry = format!("{user} ignores bots: {are_ignored}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn ignore_pets(&self, user: i32, are_ignored: bool) -> Result<(), StoreError> {
        let entry = format!("{user} ignores pets: {are_ignored}");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_pet_respects(&self, user: i32, left: i32) -> Result<(), StoreError> {
        let entry = format!("{user} has {left} respects for pets");
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn entered(&self, room: i32, user: i32, at: i64) -> Result<(), StoreError> {
        self.tables()?.visits.push(Visit {
            room,
            user,
            came_at: at,
            left_at: 0,
        });
        Ok(())
    }

    fn left(&self, room: i32, user: i32, came_at: i64, now: i64) -> Result<(), StoreError> {
        let visit = Visit {
            room,
            user,
            came_at,
            left_at: 0,
        };
        let mut tables = self.tables()?;
        let visit = tables.visits.iter_mut().find(|v| **v == visit);
        visit.unwrap().left_at = now;
        Ok(())
    }

    fn visitors(&self, room: i32, except: i32, since: i64) -> Result<Vec<Visitor>, StoreError> {
        let tables = self.tables()?;
        let visits = tables.visits.iter().rev();
        let visits = visits.filter(|v| v.room == room && v.user != except && v.came_at >= since);
        Ok(visits
            .map(|visit| Visitor {
                name: format!("user-{}", visit.user),
                at: visit.came_at,
            })
            .collect())
    }

    fn set_max_users(&self, room: i32, max_users: i32) -> Result<(), StoreError> {
        self.tables()?.rooms.get_mut(&room).unwrap().max_users = max_users;
        Ok(())
    }

    fn hide_wired(&self, room: i32, are_hidden: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.get_mut(&room).unwrap().hides_wired = are_hidden;
        Ok(())
    }

    fn allow_diagonals(&self, room: i32, are_allowed: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.get_mut(&room).unwrap().allows_diagonals = are_allowed;
        Ok(())
    }
    fn put_paper(
        &self,
        room: i32,
        (surface, paper): (Surface, &str),
        spent: Option<(i32, i32)>,
    ) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        if paper == "refused" {
            return Err(StoreError::Panicked);
        }
        if let Some((item, owner)) = spent {
            let is_theirs = |item: &StoredItem| item.owner == owner;
            if !tables.furniture.get(&item).is_some_and(is_theirs) {
                return Ok(false);
            }
            tables.furniture.remove(&item);
        }
        let room = tables.rooms.get_mut(&room).unwrap();
        room.papers.put(surface, paper.to_owned());
        Ok(true)
    }

    fn set_roller_speed(&self, room: i32, speed: i32) -> Result<(), StoreError> {
        self.tables()?.rooms.get_mut(&room).unwrap().roller_speed = speed;
        Ok(())
    }

    fn count_people(&self, room: i32, people: i32) -> Result<(), StoreError> {
        self.tables()?.people.insert(room, people);
        Ok(())
    }

    fn count_rooms(&self, owner: i32) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        let rooms = tables.rooms.values();
        let count = rooms.filter(|room| room.owner_id == owner).count();
        Ok(i32::try_from(count).unwrap())
    }

    fn create_room(&self, room: &NewRoom, _now: i64) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        let id = tables.rooms.keys().max().map_or(1, |last| last + 1);
        let made = RoomRecord {
            name: room.wish.name.clone(),
            description: room.wish.description.clone(),
            owner_id: room.owner,
            owner_name: room.owner_name.clone(),
            max_users: room.wish.max_users,
            category: room.wish.category,
            trade_mode: room.wish.trade_mode,
            ..sample::room(id)
        };
        tables.rooms.insert(id, made);
        Ok(id)
    }

    fn end_loans(&self, _room: i32) -> Result<(), StoreError> {
        self.tables().map(drop)
    }

    fn delete_room(&self, room: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.rooms.remove(&room);
        tables.favourites.retain(|&(_, other)| other != room);
        tables.variables.retain(|&(other, ..), _| other != room);
        tables.rows.retain(|&(other, ..), _| other != room);
        tables.book.push(format!("room {room} is gone"));
        Ok(())
    }

    fn classify_room(&self, room: i32, category: i32, trade_mode: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let room = tables.rooms.get_mut(&room).unwrap();
        (room.category, room.trade_mode) = (category, trade_mode);
        Ok(())
    }

    fn set_room(&self, room: &RoomRecord) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let mut room = room.clone();
        // What holds for its boxes is written down somewhere else.
        if let Some(before) = tables.rooms.get(&room.id) {
            (room.wired, room.timezone) = (before.wired, before.timezone.clone());
        }
        tables.rooms.insert(room.id, room);
        Ok(())
    }

    fn set_wired_rules(&self, room: i32, masks: Masks, timezone: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let record = tables.rooms.get_mut(&room).unwrap();
        (record.wired, record.timezone) = (Some(masks), timezone.to_owned());
        Ok(())
    }

    fn like_room(&self, room: i32, user: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let record = tables.rooms.get_mut(&room).unwrap();
        record.score += 1;
        let is_owner = record.owner_id == user;
        let standing = tables.standings.entry((room, user)).or_default();
        (standing.has_voted, standing.is_owner) = (true, is_owner);
        tables.likes.push((user, room));
        Ok(())
    }

    fn right_holders(&self, room: i32) -> Result<Vec<Named>, StoreError> {
        let tables = self.tables()?;
        let held = tables.standings.iter();
        let held = held.filter(|&(&(at, _), standing)| at == room && standing.has_rights);
        Ok(named(held.map(|(&(_, user), _)| user)))
    }

    fn give_rights(&self, room: i32, user: i32) -> Result<(), StoreError> {
        self.tables()?.standing(room, user).has_rights = true;
        Ok(())
    }

    fn take_rights(&self, room: i32, user: i32) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        Ok(std::mem::take(&mut tables.standing(room, user).has_rights))
    }

    fn take_all_rights(&self, room: i32) -> Result<Vec<i32>, StoreError> {
        let holders = self.right_holders(room)?;
        for &(user, _) in &holders {
            self.take_rights(room, user)?;
        }
        Ok(holders.into_iter().map(|(user, _)| user).collect())
    }

    fn banned_from(&self, room: i32, now: i64) -> Result<Vec<Named>, StoreError> {
        let tables = self.tables()?;
        let bans = tables.room_bans.iter();
        let bans = bans.filter(|&(&(at, _), &until)| at == room && until > now);
        Ok(named(bans.map(|(&(_, user), _)| user)))
    }

    fn ban_from(&self, room: i32, user: i32, until: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let ends = tables.room_bans.entry((room, user)).or_default();
        *ends = until.max(*ends);
        tables.standing(room, user).is_banned = true;
        Ok(())
    }

    fn pardon(&self, room: i32, user: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.room_bans.remove(&(room, user));
        tables.standing(room, user).is_banned = false;
        Ok(())
    }

    fn rank_of(&self, user: i32) -> Result<Option<i32>, StoreError> {
        Ok(self.tables()?.ranks_of.get(&user).copied())
    }

    fn friend(&self, user: i32, friend: i32) -> Result<Option<String>, StoreError> {
        let tables = self.tables()?;
        let mut pairs = tables.friends.iter();
        let are_friends = pairs.any(|&pair| pair == (user, friend) || pair == (friend, user));
        Ok(are_friends.then(|| format!("user-{friend}")))
    }

    fn set_home(&self, user: i32, room: i32) -> Result<(), StoreError> {
        self.tables()?.homes.insert(user, room);
        Ok(())
    }

    fn set_favourite(&self, user: i32, room: i32, is_one: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.favourites.retain(|&other| other != (user, room));
        if is_one {
            tables.favourites.push((user, room));
        }
        Ok(())
    }

    fn directory(&self) -> Result<Directory, StoreError> {
        Ok(self.tables()?.directory.clone())
    }

    fn shelf(&self, which: &Shelf, seeker: &Seeker) -> Result<Vec<Listing>, StoreError> {
        let tables = self.tables()?;
        let rooms = tables.rooms.values();
        let mut rooms: Vec<Listing> = rooms
            .filter(|room| tables.is_on(room, which, seeker))
            .map(|room| tables.listing(room, seeker))
            .collect();
        if let Shelf::Found { search, limit, .. } = which {
            rooms.sort_by_key(|room| (!search.names_owner(room), -room.people, room.id));
            rooms.truncate(*limit);
        }
        Ok(rooms)
    }

    fn welcoming(
        &self,
        rooms: &[i32],
        categories: &[i32],
        user: i32,
        _now: i64,
    ) -> Result<Option<i32>, StoreError> {
        let tables = self.tables()?;
        let is_welcoming = |room: &RoomRecord| {
            let standing = tables.standings.get(&(room.id, user));
            room.access == Access::Open
                && (room.is_public || categories.contains(&room.category))
                && !standing.is_some_and(|standing| standing.is_banned)
        };
        Ok(rooms
            .iter()
            .copied()
            .find(|id| tables.rooms.get(id).is_some_and(is_welcoming)))
    }

    fn keep_window(&self, user: i32, window: &Window) -> Result<(), StoreError> {
        let entry = format!("{user} has the navigator at {},{}", window.x, window.y);
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_block(&self, user: i32, block: &str, shown: Shown) -> Result<(), StoreError> {
        let entry = format!(
            "{user} has {block} as {:?}, closed: {}",
            shown.mode, shown.is_closed
        );
        self.tables()?.book.push(entry);
        Ok(())
    }

    fn keep_search(&self, user: i32, view: &str, text: &str) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        tables.book.push(format!("{user} keeps {view} {text}"));
        Ok(i32::try_from(tables.book.len()).unwrap())
    }

    fn give_first_searches(&self, user: i32) -> Result<Vec<Saved>, StoreError> {
        let views = ["official-root", "my", "favorites"];
        let given = views.iter().zip(1..).map(|(view, at)| Saved {
            id: user * 100 + at,
            view: (*view).to_owned(),
            text: String::new(),
        });
        Ok(given.collect())
    }

    fn forget_search(&self, user: i32, search: i32) -> Result<(), StoreError> {
        let entry = format!("{user} forgets {search}");
        self.tables()?.book.push(entry);
        Ok(())
    }
}

/// Writes down what may have changed of a table, as the database does.
fn note_table(stored: &mut StoredRows, entry: &TableEntry) {
    let table = &entry.table;
    let is_listed = table.layout().rows == Rows::Listed;
    stored.length = if is_listed {
        i32::try_from(table.len()).unwrap()
    } else {
        0
    };
    let touched = entry.touched.clone().unwrap_or_else(|| {
        stored.rows.clear();
        table.rows().map(|(place, _)| place).collect()
    });
    for place in touched {
        stored.rows.retain(|(other, _)| *other != i32::from(place));
        if let Some(row) = table.row(place) {
            let numbers = table.numbers(row).collect();
            stored.rows.push((place.into(), numbers));
        }
    }
    stored.rows.sort();
}
