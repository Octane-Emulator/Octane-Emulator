//! One client and whoever is behind it: what it asks for, and where it has got to.

pub mod packet;

mod activity;
mod arcade;
mod calendar;
mod camera;
mod chest;
mod cinema;
mod club;
mod collectibles;
mod composer;
mod contest;
mod crafting;
mod door;
mod drawing;
mod earnings;
mod effects;
mod estate;
mod events;
mod finery;
mod forums;
mod friends;
mod front;
mod furniture;
mod gestures;
mod guide;
mod guilds;
mod habbicon;
mod horses;
mod housekeeping;
mod insignia;
mod invitations;
mod latency;
mod lending;
mod letters;
mod link;
mod looks;
mod market;
mod mention;
mod moderation;
mod money;
mod music;
mod naming;
mod navigator;
mod newcomer;
mod pets;
mod picnic;
mod polls;
mod profile;
mod promises;
mod quests;
mod raid;
mod recycler;
mod refit;
mod regime;
mod request;
mod screens;
mod shop;
mod soundboard;
mod studio;
mod sundry;
mod talents;
mod tracks;
mod trade;
mod translation;
mod wheel;
mod wired;
mod wired_tools;
mod words;

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::time::Instant;

use octane_game::room::pet::Words;
use octane_game::{Bot, Item, ItemId, Pet, Pinned, Pocket, Rights, Understanding, VisitId};
use octane_net::{ConnectionId, Outbound};
use octane_protocol::{Header, Packet, WriteError};
use octane_session::{Ticket, Visitor};

pub use arcade::ArcadeRequest;
pub use calendar::CalendarRequest;
pub use camera::CameraRequest;
pub use chest::ChestRequest;
pub use cinema::CinemaRequest;
pub use club::ClubRequest;
pub use collectibles::CollectibleRequest;
pub use composer::ComposerRequest;
pub use crafting::CraftRequest;
pub use door::DoorRequest;
pub use drawing::DrawingRequest;
pub use earnings::EarningsRequest;
pub use effects::EffectRequest;
pub use estate::EstateRequest;
pub(crate) use estate::SET_ROOM;
pub use events::EventRequest;
pub use finery::FineryRequest;
pub use forums::ForumRequest;
pub use friends::FriendRequest;
pub use front::{FrontRequest, NewScene};
pub use furniture::FurnitureRequest;
pub(crate) use furniture::is_figure;
pub use gestures::GestureRequest;
pub use guide::GuideRequest;
pub use guilds::GuildRequest;
pub use habbicon::HabbiconRequest;
pub use horses::HorseRequest;
pub use housekeeping::{HousekeepingRequest, RoomWish, Tags};
pub use insignia::InsigniaRequest;
pub use invitations::InvitationRequest;
pub use latency::Latency;
pub use lending::{LendingRequest, LoanWish};
pub use letters::LetterRequest;
pub use looks::LooksRequest;
pub use market::MarketRequest;
pub use mention::MentionRequest;
pub use moderation::{About, Call, ModerationRequest, Order, Pick, Term};
pub use money::MoneyRequest;
pub use music::MusicRequest;
pub use naming::NamingRequest;
pub use navigator::NavigatorRequest;
pub use newcomer::NewcomerRequest;
pub use pets::PetRequest;
pub use picnic::PicnicRequest;
pub use polls::PollRequest;
pub use profile::{Preference, ProfileRequest};
pub use quests::QuestRequest;
pub use raid::RaidRequest;
pub use recycler::RecyclerRequest;
pub use refit::RefitRequest;
pub use regime::RegimeRequest;
use request::pause_after;
pub use request::{ENTRY_BURST, FIRST_FLOOR, LOAD_ROOM, LOG_IN, PONG, ROOM_FLOOR, Request, Window};
pub use screens::ScreenRequest;
pub use shop::{ShopRequest, Wish, Wrap};
pub use soundboard::SoundRequest;
pub use studio::StudioRequest;
pub use sundry::SundryRequest;
pub use talents::TalentRequest;
pub use tracks::TrackRequest;
pub use trade::TradeRequest;
pub use translation::TranslationRequest;
pub use wheel::WheelRequest;
pub use wired::{BuildOrder, WiredRequest};
pub use words::WordRequest;

use crate::account::Account;
use crate::achievement::Worn;
use crate::badge::{Badge, is_same};
use crate::camera::Album;
use crate::chat::Pace;
use crate::effect::Closet;
use crate::hotel::{Expected, Handouts, Regulations};
use crate::house::House;
use crate::inventory::Inventory;
use crate::market::Stall;
use crate::room::{RoomRecord, Standing, Surface};
use crate::store::Caller;

/// A connection, from when it opened until it has closed.
#[derive(Debug)]
pub(crate) struct Session {
    /// Who it counts as, or `None` when nobody can say.
    pub(crate) visitor: Option<Visitor>,
    /// Whether it was counted, and has to be uncounted.
    pub(crate) is_counted: bool,
    /// The release it says it is.
    pub(crate) release: String,
    /// Where it calls from.
    pub(crate) caller: Caller,
    /// How far it has got.
    pub(crate) stage: Stage,
    /// The ticket it came with, until a web page has asked whose it was.
    pub(crate) ticket: Option<Ticket>,
    /// The web pages that have asked whose it is while that was being found out.
    pub(crate) asked_whose: Vec<SyncSender<Option<i32>>>,
    /// The connection it is on, by whichever it is known.
    pub(crate) line: ConnectionId,
    /// How long it takes to answer, once it has.
    pub(crate) latency: Option<Latency>,
    /// When it may ask again what it may not ask right away.
    asked: HashMap<Header, Instant>,
    /// How to write to it, until the hotel is done with it.
    outbound: Option<Outbound>,
}

/// How far a session has got.
#[derive(Debug)]
pub(crate) enum Stage {
    /// Nobody has logged in.
    Greeting,
    /// Its ticket is being looked at.
    Checking,
    /// It watches the livecam, and is nobody.
    Watching,
    /// Somebody is in.
    In(Box<Guest>),
    /// It is over, and only has to close.
    Over,
}

/// Somebody who is in the hotel.
#[derive(Debug)]
pub(crate) struct Guest {
    /// Who.
    pub(crate) account: Account,
    /// The ticket they came with.
    pub(crate) ticket: Option<Ticket>,
    /// Where.
    pub(crate) place: Place,
    /// The furniture they have that is in no room.
    pub(crate) furniture: Inventory<Item>,
    /// Until when the time has gone by for what of it is rented, in seconds since 1970.
    pub(crate) rents_at: i64,
    /// What they have put up for sale.
    pub(crate) stall: Stall,
    /// The bots they have that are in no room.
    pub(crate) bots: Inventory<Bot>,
    /// The pets they have that are in no room.
    pub(crate) pets: Inventory<Pet>,
    /// What they call what pets can do, as their client has it.
    pub(crate) words: Words,
    /// What their client understands of what wired does.
    pub(crate) understands: Understanding,
    /// The room they last asked for, and when.
    pub(crate) last_asked: Option<(i32, Instant)>,
    /// When they last drew a floor plan for a room, in seconds since 1970.
    pub(crate) drew_at: Option<i64>,
    /// How much they have been saying.
    pub(crate) pace: Pace,
    /// The effects they have, and the one of those that they wear from room to room.
    pub(crate) closet: Closet,
    /// The effect they have on by a command, which goes before that one. Zero is none.
    pub(crate) effect: i32,
    /// What comes of it when they use furniture.
    pub(crate) touch: Touch,
    /// The room whose bell they have rung, or for a place in which they wait.
    pub(crate) waits_at: Option<i32>,
    /// Where they are asked to come.
    pub(crate) invitation: Option<Invitation>,
    /// The teleporter in another room that the one they are in leads to.
    pub(crate) bound_for: Option<Bound>,
    /// The room they come to by a teleporter, and which.
    pub(crate) comes_by: Option<(i32, ItemId)>,
    /// How they are to come into the room a box has sent them to.
    pub(crate) expected: Option<Expected>,
    /// When a box last sent them anywhere.
    pub(crate) sent_at: Option<Instant>,
    /// What they looked like before they put on the clothes of a team, or a box dressed them, for as long as they
    /// wear that.
    pub(crate) own_figure: Option<String>,
    /// The name they have been told they can have.
    pub(crate) wanted_name: Option<String>,
    /// When they last looked for people.
    pub(crate) searched_at: Option<Instant>,
    /// When they last began a trade, or else came in.
    pub(crate) traded_at: Instant,
    /// How their last trade has ended, for as long as they may not have heard it.
    pub(crate) trade_ended: Option<crate::trade::Ending>,
    /// When they last wrote to a friend.
    pub(crate) wrote_at: Option<Instant>,
    /// When they last bought something, in seconds since 1970.
    pub(crate) bought_at: i64,
    /// When they last gave somebody something, likewise.
    pub(crate) gave_at: i64,
    /// Whether they are buying something, and it is not known what comes of it.
    pub(crate) is_buying: bool,
    /// When they were last told how they stand with the club, in seconds since 1970.
    pub(crate) club_told_at: i64,
    /// The photo they have taken.
    pub(crate) album: Album,
    /// When they came, in seconds since 1970.
    pub(crate) came_at: i64,
    /// The rooms they have been in since.
    pub(crate) been_in: HashSet<i32>,
    /// Whether they were new to the room they are going to, or are in.
    pub(crate) is_first_visit: bool,
}

impl Guest {
    /// Somebody who has just come in.
    pub(crate) fn new(account: Account) -> Self {
        Self {
            closet: Closet::default(),
            album: Album::default(),
            account,
            ticket: None,
            place: Place::Front,
            furniture: Inventory::default(),
            stall: Stall::default(),
            rents_at: 0,
            bots: Inventory::default(),
            pets: Inventory::default(),
            words: Words::default(),
            understands: Understanding::default(),
            last_asked: None,
            drew_at: None,
            pace: Pace::default(),
            effect: 0,
            touch: Touch::Uses,
            waits_at: None,
            invitation: None,
            bound_for: None,
            comes_by: None,
            expected: None,
            sent_at: None,
            own_figure: None,
            searched_at: None,
            traded_at: Instant::now(),
            trade_ended: None,
            wrote_at: None,
            bought_at: 0,
            gave_at: 0,
            is_buying: false,
            wanted_name: None,
            club_told_at: 0,
            came_at: 0,
            been_in: HashSet::new(),
            is_first_visit: false,
        }
    }

    /// What a room goes by to say what they have, now and as long as they are there.
    pub(crate) fn pocket(&mut self, house: &House, coming: &Handouts) -> Arc<Pocket> {
        let is_new = self.account.purse.shown_in().is_none();
        let money = &house.money;
        let meant = [money.primary, money.diamonds, house.front.bonus.given];
        let pocket = self.account.purse.pocket(meant);
        if is_new {
            coming.announce(self.account.id, &pocket);
        }
        pocket.let_trade(self.account.may_trade);
        pocket.earn_trading(self.account.has_earned_trading || !house.trading_is_earned);
        self.furniture.show_in(&pocket);
        self.pin_badges();
        pocket
    }

    /// Has rooms know which badges they have and wear.
    pub(crate) fn pin_badges(&self) {
        if let Some(pocket) = self.account.purse.shown_in() {
            pocket.pin(self.account.badges.iter().map(Pinned::from).collect());
        }
    }

    /// These are the badges they have. Something may have become of some while they came in. Where they wear them they know
    /// better themselves.
    pub(crate) fn compare_badges(&mut self, mut badges: Vec<Badge>) {
        for badge in &mut badges {
            let mut known = self.account.badges.iter();
            if let Some(known) = known.find(|known| known.id == badge.id) {
                badge.slot = known.slot;
            }
        }
        self.account.badges = badges;
        self.pin_badges();
    }

    /// They have one more badge.
    pub(crate) fn gain_badge(&mut self, badge: Badge) {
        let badges = &mut self.account.badges;
        badges.retain(|other| other.id != badge.id);
        badges.push(badge);
        self.pin_badges();
    }

    /// They have this badge in place of all like it.
    pub(crate) fn replace_badges(&mut self, badge: Badge, is_like_it: impl Fn(&str) -> bool) {
        let badges = &mut self.account.badges;
        badges.retain(|other| other.id != badge.id && !is_like_it(&other.code));
        badges.push(badge);
        self.pin_badges();
    }

    /// They have a badge no longer. Says whether they had it.
    pub(crate) fn lose_badge(&mut self, code: &str) -> bool {
        let had = self.account.badges.len();
        let badges = &mut self.account.badges;
        badges.retain(|badge| !is_same(&badge.code, code));
        self.pin_badges();
        self.account.badges.len() < had
    }

    /// They wear these of their badges from now on, and no others.
    pub(crate) fn wear_badges(&mut self, worn: &[Worn]) {
        for badge in &mut self.account.badges {
            let at = worn.iter().find(|worn| worn.code == badge.code);
            badge.slot = at.map_or(0, |worn| worn.slot);
        }
        self.pin_badges();
    }

    /// Where in a room they are, if they are in one.
    pub(crate) const fn stay(&self) -> Option<&Stay> {
        match &self.place {
            Place::Inside(stay) => Some(stay),
            _ => None,
        }
    }

    /// Where in a room they are, to change something about it.
    pub(crate) const fn stay_mut(&mut self) -> Option<&mut Stay> {
        match &mut self.place {
            Place::Inside(stay) => Some(stay),
            _ => None,
        }
    }
}

impl Place {
    /// Has whoever is in a room, or at its door, know it as it is set now.
    pub(crate) fn revise(&mut self, revised: &RoomRecord) {
        match self {
            Self::AtDoor(at) | Self::AtOpening(at) if at.0.id == revised.id => {
                at.0.revise(revised);
            }
            Self::Inside(stay) if stay.room == revised.id => {
                stay.protection = revised.chat.protection;
            }
            _ => {}
        }
    }

    /// The room they are at the door of, as it was looked up.
    pub(crate) fn record_mut(&mut self) -> Option<&mut RoomRecord> {
        match self {
            Self::AtDoor(at) | Self::AtOpening(at) => Some(&mut at.0),
            _ => None,
        }
    }

    /// What holds for the boxes in a room they are at the door of is something else now.
    pub(crate) fn hold_to(&mut self, rules: &Regulations) {
        if let Self::AtDoor(at) | Self::AtOpening(at) = self {
            rules.hold_in(&mut at.0);
        }
    }

    /// Has whoever is at the door of a room find this paper in it.
    pub(crate) fn put_paper(&mut self, room: i32, surface: Surface, paper: &str) {
        if let Self::AtDoor(at) | Self::AtOpening(at) = self
            && at.0.id == room
        {
            at.0.papers.put(surface, paper.to_owned());
        }
    }
}

/// A room somebody has been told to come to, whose door does not keep them out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Invitation {
    /// Which room.
    pub(crate) room: i32,
    /// Until when. A client that is told to go there does so at once.
    pub(crate) until: Instant,
    /// Whether they are, because they have rung its bell.
    pub(crate) is_by_bell: bool,
}

/// Where in the hotel somebody is.
#[derive(Debug)]
pub(crate) enum Place {
    /// In front of it.
    Front,
    /// On their way to a room that is being looked up.
    OnTheWay {
        /// Which lookup, so that an answer to an earlier one is not taken for this.
        lookup: u64,
    },
    /// At the door of a room, which their client is putting up.
    AtDoor(Box<(RoomRecord, Standing)>),
    /// At the door of a room nobody is in, whose furniture is being looked up. Their client has put
    /// the room up.
    AtOpening(Box<(RoomRecord, Standing)>),
    /// In a room.
    Inside(Stay),
}

/// Where a teleporter takes somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bound {
    /// The visit they are on.
    pub(crate) visit: VisitId,
    /// The room they go to.
    pub(crate) room: i32,
    /// The teleporter they come out of.
    pub(crate) to: ItemId,
    /// Whether that room lets them in even if it is locked by then.
    pub(crate) passes_locks: bool,
}

/// What comes of it when somebody uses furniture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Touch {
    /// It is used.
    #[default]
    Uses,
    /// They read all about it, and it stays as it is.
    Reads,
}

/// Somebody's stay in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stay {
    /// Which room.
    pub(crate) room: i32,
    /// As what the room knows them.
    pub(crate) visit: VisitId,
    /// What they are to it.
    pub(crate) standing: Standing,
    /// What they may do there.
    pub(crate) rights: Rights,
    /// Whether they may still like it.
    pub(crate) may_like: bool,
    /// How strictly the room stops a flood of chat.
    pub(crate) protection: i32,
    /// What has been done to them by typing it.
    pub(crate) spell: Spell,
    /// Whether they are on a horse, on which most of what they type does nothing.
    pub(crate) rides: bool,
    /// Whether they walk fast.
    pub(crate) walks_fast: bool,
}

/// What has been done to somebody in a room by typing it, for as long as they stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Spell {
    /// Whether somebody has had them stay where they are.
    pub(crate) is_frozen: bool,
    /// Whether they leap to where they click.
    pub(crate) leaps: bool,
    /// Whether nobody sees them.
    pub(crate) is_unseen: bool,
    /// Who goes, dances and waves when they want to do so themselves.
    pub(crate) leads: Option<VisitId>,
}

impl Session {
    pub(crate) fn new(visitor: Option<Visitor>, address: IpAddr, outbound: Outbound) -> Self {
        Self {
            ticket: None,
            asked_whose: Vec::new(),
            line: outbound.id(),
            visitor,
            is_counted: true,
            release: String::new(),
            caller: Caller {
                address,
                machine: String::new(),
            },
            stage: Stage::Greeting,
            latency: None,
            asked: HashMap::new(),
            outbound: Some(outbound),
        }
    }

    /// Whether it may ask this now, or has only just done so.
    pub(crate) fn may_ask(&mut self, what: Header, now: Instant) -> bool {
        let Some(pause) = pause_after(what) else {
            return true;
        };
        let what = market::counted_as(wired::counted_as(what));
        let is_too_soon = self.asked.get(&what).is_some_and(|&until| now < until);
        if let Some(until) = now.checked_add(pause).filter(|_| !is_too_soon) {
            self.asked.insert(what, until);
        }
        !is_too_soon
    }

    /// How to write to it, unless the hotel is done with it.
    pub(crate) const fn outbound(&self) -> Option<&Outbound> {
        self.outbound.as_ref()
    }

    /// Sends it something, if it is still there. A packet that could not be written is a fault of
    /// ours, and is reported; the session goes on without it.
    pub(crate) fn send(&self, packet: Result<Packet, WriteError>) {
        match packet {
            Ok(packet) => {
                if let Some(outbound) = &self.outbound {
                    // One that cannot be written to is closing, and says so by itself.
                    let _ = outbound.send(&packet);
                }
            }
            Err(error) => tracing::error!(%error, "a packet could not be written"),
        }
    }

    /// Ends it, telling the client to stay away. What it was sent before still reaches it.
    pub(crate) fn dismiss(&mut self) {
        self.stage = Stage::Over;
        if let Some(outbound) = self.outbound.take() {
            outbound.close();
        }
    }

    /// Ends it, leaving the client to try again.
    pub(crate) fn drop_line(&mut self) {
        self.stage = Stage::Over;
        self.outbound = None;
    }

    /// Whether this ticket is being looked up for whoever is on it.
    pub(crate) fn is_checked_with(&self, ticket: &Ticket) -> bool {
        matches!(self.stage, Stage::Checking) && self.ticket.as_ref() == Some(ticket)
    }

    /// Whoever is in, to look at.
    pub(crate) fn who(&self) -> Option<&Guest> {
        match &self.stage {
            Stage::In(guest) => Some(guest),
            _ => None,
        }
    }

    /// Whoever is in, if somebody is.
    pub(crate) fn guest(&mut self) -> Option<&mut Guest> {
        match &mut self.stage {
            Stage::In(guest) => Some(guest),
            _ => None,
        }
    }
}
