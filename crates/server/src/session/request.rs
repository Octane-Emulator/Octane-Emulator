//! What a client may ask.

use std::time::Duration;

use octane_game::furniture::WallPlace;
use octane_game::{BotId, Direction, ItemId, PetId, Placement, Position, PromiseWish};
use octane_protocol::{Header, PacketReader, ReadError};

use super::activity;
use super::arcade::ArcadeRequest;
use super::calendar::{self, CalendarRequest};
use super::camera::{self, CameraRequest};
use super::chest::{self, ChestRequest};
use super::cinema::{self, CinemaRequest};
use super::club::{self, ClubRequest};
use super::collectibles::{self, CollectibleRequest};
use super::composer::{self, ComposerRequest};
use super::contest;
use super::door::DoorRequest;
use super::drawing::{self, DrawingRequest};
use super::earnings::{self, EarningsRequest};
use super::effects::{self, EffectRequest};
use super::estate::{self, EstateRequest};
use super::events::{self, EventRequest};
use super::finery::{self, FineryRequest};
use super::forums::{self, ForumRequest};
use super::friends::{self, FriendRequest};
use super::front::{self, FrontRequest};
use super::furniture::{self, FurnitureRequest};
use super::gestures::{self, GestureRequest};
use super::guide::{self, GuideRequest};
use super::guilds::{self, GuildRequest};
use super::habbicon::{self, HabbiconRequest};
use super::horses::HorseRequest;
use super::housekeeping::{self, HousekeepingRequest};
use super::insignia::{self, InsigniaRequest};
use super::invitations::{self, InvitationRequest};
use super::lending::LendingRequest;
use super::letters::{self, LetterRequest};
use super::looks::{self, LooksRequest};
use super::market::{self, MarketRequest};
use super::mention::MentionRequest;
use super::moderation::{self, ModerationRequest};
use super::money::MoneyRequest;
use super::music::{self, MusicRequest};
use super::naming::{self, NamingRequest};
use super::navigator::{self, NavigatorRequest};
use super::newcomer::{self, NewcomerRequest};
use super::pets::{self, PetRequest};
use super::picnic::{self, PicnicRequest};
use super::polls::{self, PollRequest};
use super::profile::{self, ProfileRequest};
use super::promises;
use super::quests::QuestRequest;
use super::raid::{self, RaidRequest};
use super::refit::RefitRequest;
use super::regime::{self, RegimeRequest};
use super::screens::ScreenRequest;
use super::shop::{self, ShopRequest};
use super::soundboard::{self, SoundRequest};
use super::studio::StudioRequest;
use super::sundry::{self, SundryRequest};
use super::talents::{self, TalentRequest};
use super::tracks::{self, TrackRequest};
use super::trade::TradeRequest;
use super::translation::{self, TranslationRequest};
use super::wheel::{self, WheelRequest};
use super::wired::{self, WiredRequest};
use super::words::WordRequest;
use crate::chat::{Said, Tone};
use crate::contest::Question;

const USE_FLOOR_ITEM: Header = Header::new(99);
const PONG_ASKED: Header = Header::new(295);
const LEAVE_ROOM: Header = Header::new(105);
const MOVE_WALL_ITEM: Header = Header::new(168);
const USE_WALL_ITEM: Header = Header::new(210);
const MOVE_ITEM: Header = Header::new(248);
const USER_DATA: Header = Header::new(357);
const UNWRAP: Header = Header::new(3558);
const CHOOSE_BUBBLE: Header = Header::new(1030);
const IGNORE_IN_ROOM: Header = Header::new(1117);
const PLACE_ITEM: Header = Header::new(1258);
const TALK: Header = Header::new(1314);
const STOP_TYPING: Header = Header::new(1474);
const WHISPER: Header = Header::new(1543);
const PLACE_BOT: Header = Header::new(1592);
const START_TYPING: Header = Header::new(1597);
const BOT_SETTING: Header = Header::new(1986);
const STOP_IGNORING: Header = Header::new(2061);
const SHOUT: Header = Header::new(2085);
const ACHIEVEMENTS: Header = Header::new(219);
const ROOM_DATA: Header = Header::new(2230);
/// A client asks what is in the room it has put up.
pub const ROOM_FLOOR: Header = Header::new(2300);
/// A client asks to go to a room.
pub const LOAD_ROOM: Header = Header::new(2312);
/// A client comes with a ticket.
pub const LOG_IN: Header = Header::new(2419);
const DISCONNECT: Header = Header::new(2445);
/// What an old client that is no web page asks for a key with, and gives its half of one with. It is shown out, as it
/// is by the emulator unless that has been given keys for it.
const ASK_FOR_KEY: Header = Header::new(3110);
const GIVE_KEY: Header = Header::new(773);
const MACHINE: Header = Header::new(2490);
const TEACH_BOT: Header = Header::new(2624);
const INVENTORY: Header = Header::new(3150);
const LOOK: Header = Header::new(3301);
const IGNORE: Header = Header::new(3314);
const WALK: Header = Header::new(3320);
const PICK_UP_BOT: Header = Header::new(3323);
const PICK_UP: Header = Header::new(3456);
/// What it picks up several things with that are ticked in the list of what is in a room.
const PICK_UP_MANY: Header = Header::new(10017);
/// What a client asks for the inventory with when it is in front of the hotel.
const INVENTORY_FROM_OUTSIDE: Header = Header::new(3500);
const BOTS: Header = Header::new(3848);
const IGNORED_USERS: Header = Header::new(3878);
/// What a client asks in place of [`ROOM_FLOOR`] for the first room it is shown.
pub const FIRST_FLOOR: Header = Header::new(3898);
const RELEASE: Header = Header::new(4000);
const CLICK: Header = Header::new(6002);
const MOVE_BOT: Header = Header::new(9498);

/// The packet a client answers a ping with. It is not a request: whoever sent the ping sees to it.
pub const PONG: Header = Header::new(2596);

/// What a client sends all at once when it goes to a room, right after everything it sends on
/// logging in. See [`GlobalLimit::Exempt`](octane_net::GlobalLimit::Exempt).
pub const ENTRY_BURST: [Header; 4] = [LOAD_ROOM, FIRST_FLOOR, ROOM_FLOOR, ROOM_DATA];

/// How many things may be picked up at once.
const MOST_PICKED_UP: usize = 100;

/// How much of a machine's name is kept, which is as much as the client makes up.
const MACHINE_LENGTH: usize = 64;

/// How much of a colour to write in is kept, which is more than any that means something. Everybody in
/// the room is sent it.
const COLOUR_LENGTH: usize = 32;

/// How soon a client may ask the same thing again. What comes sooner is not heard: a double click
/// is one click.
#[must_use]
pub(crate) fn pause_after(header: Header) -> Option<Duration> {
    match header {
        USE_FLOOR_ITEM | USE_WALL_ITEM | PLACE_ITEM | PICK_UP => Some(Duration::from_millis(100)),
        TEACH_BOT => Some(Duration::from_millis(200)),
        INVENTORY | INVENTORY_FROM_OUTSIDE => Some(Duration::from_millis(500)),
        _ => first([
            navigator::pause_after(header),
            moderation::pause_after(header),
            regime::pause_after(header),
            wired::pause_after(header),
            friends::pause_after(header),
            letters::pause_after(header),
            estate::pause_after(header),
            furniture::pause_after(header),
            shop::pause_after(header),
            club::pause_after(header),
            guilds::pause_after(header),
            invitations::pause_after(header),
            forums::pause_after(header),
            housekeeping::pause_after(header),
            chest::pause_after(header),
            activity::pause_after(header),
            talents::pause_after(header),
            promises::pause_after(header),
            tracks::pause_after(header),
            camera::pause_after(header),
            market::pause_after(header),
            collectibles::pause_after(header),
            soundboard::pause_after(header),
            polls::pause_after(header),
            wheel::pause_after(header),
            events::pause_after(header),
            gestures::pause_after(header),
            drawing::pause_after(header),
            effects::pause_after(header),
            insignia::pause_after(header),
            looks::pause_after(header),
            finery::pause_after(header),
            profile::pause_after(header),
            naming::pause_after(header),
            newcomer::pause_after(header),
            front::pause_after(header),
            calendar::pause_after(header),
            sundry::pause_after(header),
            raid::pause_after(header),
            cinema::pause_after(header),
            picnic::pause_after(header),
            translation::pause_after(header),
            composer::pause_after(header),
            music::pause_after(header),
            contest::pause_after(header),
            guide::pause_after(header),
            earnings::pause_after(header),
            habbicon::pause_after(header),
            pets::pause_after(header),
        ]),
    }
}

/// The first pause there is.
fn first<const COUNT: usize>(pauses: [Option<Duration>; COUNT]) -> Option<Duration> {
    pauses.into_iter().flatten().next()
}

/// A square that is on no floor.
pub(super) const NOWHERE: Position = Position::new(u16::MAX, u16::MAX);

/// Something about one of the windows that stand by themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Window {
    /// The calendar with doors.
    Calendar(CalendarRequest),
    /// What somebody has earned.
    Earnings(EarningsRequest),
    /// The videos in a room.
    Cinema(CinemaRequest),
    /// The picnic show over a room.
    Picnic(PicnicRequest),
    /// The protection of a room.
    Raid(RaidRequest),
    /// Having something translated.
    Translation(TranslationRequest),
    /// The games that are played elsewhere.
    Arcade(ArcadeRequest),
    /// The songs somebody makes.
    Composer(ComposerRequest),
    /// The competition between rooms.
    Contest(Question),
    /// Guides, guardians, and those who need them.
    Guide(GuideRequest),
    /// Something small that has little to do with the rest.
    Sundry(SundryRequest),
    /// The builders' club.
    Lending(LendingRequest),
    /// Something about changing the shop.
    Studio(Box<StudioRequest>),
    /// Changing furniture.
    Refit(RefitRequest),
}

impl Window {
    fn read(header: Header, body: &mut PacketReader<'_>) -> Result<Option<Self>, ReadError> {
        if let Some(request) = CalendarRequest::read(header, body)? {
            return Ok(Some(Self::Calendar(request)));
        }
        if let Some(request) = EarningsRequest::read(header, body)? {
            return Ok(Some(Self::Earnings(request)));
        }
        if let Some(request) = RaidRequest::read(header, body)? {
            return Ok(Some(Self::Raid(request)));
        }
        if let Some(request) = CinemaRequest::read(header, body)? {
            return Ok(Some(Self::Cinema(request)));
        }
        if let Some(request) = PicnicRequest::read(header, body)? {
            return Ok(Some(Self::Picnic(request)));
        }
        if let Some(request) = TranslationRequest::read(header, body)? {
            return Ok(Some(Self::Translation(request)));
        }
        if let Some(request) = ArcadeRequest::read(header, body)? {
            return Ok(Some(Self::Arcade(request)));
        }
        if let Some(request) = GuideRequest::read(header, body)? {
            return Ok(Some(Self::Guide(request)));
        }
        if let Some(question) = contest::read(header, body)? {
            return Ok(Some(Self::Contest(question)));
        }
        if let Some(request) = ComposerRequest::read(header, body)? {
            return Ok(Some(Self::Composer(request)));
        }
        if let Some(request) = RefitRequest::read(header, body) {
            return Ok(Some(Self::Refit(request)));
        }
        if let Some(request) = StudioRequest::read(header, body) {
            return Ok(Some(Self::Studio(Box::new(request))));
        }
        if let Some(request) = LendingRequest::read(header, body)? {
            return Ok(Some(Self::Lending(request)));
        }
        Ok(SundryRequest::read(header, body)?.map(Self::Sundry))
    }
}

/// Something a client asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// It says which release it is.
    Release(String),
    /// It says which machine it is on.
    Machine(String),
    /// Somebody wants to come in with this ticket, or else with a token they got when they were in last.
    LogIn(String, String),
    /// It wants this number back, to see how long that takes.
    Echo(i32),
    /// It wants to hear who it is.
    WhoAmI,
    /// It wants to hear about a room.
    RoomData {
        /// Which room.
        room: i32,
        /// Whether it is going there, rather than only curious.
        entering: bool,
    },
    /// It wants to go to a room.
    LoadRoom {
        /// Which room.
        room: i32,
        /// What was typed at the door, if anything.
        password: String,
    },
    /// It has the room's walls up and wants to be in it.
    EnterRoom,
    /// Somebody clicked a square to walk there. `None` is no square that any floor has.
    Walk(Option<Position>),
    /// Somebody clicked a square to look at it.
    Look(Option<Position>),
    /// It wants to know what furniture somebody has that is in no room.
    Inventory,
    /// Somebody puts something from their inventory in the room. `None` is no place at all.
    Place(ItemId, Option<Placement>),
    /// Somebody moves something on the floor, or turns it.
    Move(ItemId, Position, Direction),
    /// Somebody moves something on a wall. `None` is no place on one.
    MoveOnWall(ItemId, Option<WallPlace>),
    /// Somebody takes something out of the room, and whether they were asked if they mean it.
    PickUp(ItemId, bool),
    /// To pick several things up at once.
    PickUpMany(Vec<ItemId>),
    /// Somebody uses something.
    Use(ItemId, i32),
    /// Somebody has clicked something, whether they may use it or not.
    Click(ItemId),
    /// Somebody opens a gift.
    Unwrap(ItemId),
    /// It wants to know what there is to achieve, and how far somebody is.
    Achievements,
    /// Somebody has seen or done something in it that counts for these.
    Did(Vec<&'static str>),
    /// It wants to know what bots somebody has that are in no room.
    Bots,
    /// Somebody puts a bot of theirs in the room. `None` is no square that any floor has.
    PlaceBot(BotId, Option<Position>),
    /// Somebody sets a bot down somewhere else, or turns it.
    MoveBot(BotId, Option<Position>, Direction),
    /// Somebody takes a bot out of the room.
    PickUpBot(BotId),
    /// Somebody is about to change something about a bot, by the client's number for it, and the
    /// client wants to know how it is.
    BotSetting(BotId, i32),
    /// Somebody changes something about a bot, by the client's number for it, to this.
    TeachBot(BotId, i32, String),
    /// Something about what somebody is like.
    Looks(LooksRequest),
    /// Something about what names are dressed up with.
    Finery(FineryRequest),
    /// Something about another name.
    Naming(NamingRequest),
    /// Something of somebody who is new.
    Newcomer(NewcomerRequest),
    /// Something about habbicons.
    Habbicon(HabbiconRequest),
    /// Something about who has named somebody.
    Mention(MentionRequest),
    /// Something about what people see who are in no room.
    Front(FrontRequest),
    /// Something about a window of its own.
    Window(Window),
    /// Something about people.
    Profile(ProfileRequest),
    /// Something about badges.
    Insignia(InsigniaRequest),
    /// Something about the floor plan of a room.
    Drawing(DrawingRequest),
    /// Something about words that are filtered.
    Words(WordRequest),
    /// Something about pets.
    Pet(PetRequest),
    /// Somebody says something.
    Say(Said),
    /// Somebody starts typing, or stops.
    Type(bool),
    /// It wants to know whom its user ignores.
    IgnoredUsers,
    /// Somebody wants to hear nothing more of this user. Whether that is somebody in the room with them.
    Ignore(i32, bool),
    /// Somebody wants to hear this user again.
    StopIgnoring(i32),
    /// Somebody chooses the bubble they talk in, and perhaps how large they read, from 0 to 4.
    ChooseBubble(i32, Option<i32>),
    /// It is going back to the front of the hotel.
    LeaveRoom,
    /// It asks something about rooms as things to have.
    Estate(EstateRequest),
    /// Something asked of a piece of furniture.
    Furniture(FurnitureRequest),
    /// Something about songs, or the jukebox of a room.
    Music(MusicRequest),
    /// Something of a screen with videos.
    Screen(ItemId, ScreenRequest),
    /// Something about the effects somebody has.
    Effect(EffectRequest),
    /// Something about what people do, or what they are called.
    Gesture(GestureRequest),
    /// Something about a horse.
    Horse(PetId, HorseRequest),
    /// Something at the door of a room.
    Door(DoorRequest),
    /// Something about friends.
    Friends(FriendRequest),
    /// Something about what friends write to each other.
    Letters(LetterRequest),
    /// Something for, or by, those who look after the hotel.
    Moderation(ModerationRequest),
    /// Something of the staff's own window.
    Housekeeping(HousekeepingRequest),
    /// It asks something about who may do what in a room.
    Regime(RegimeRequest),
    /// It asks something about wired.
    Wired(WiredRequest),
    /// Something about a trade.
    Trade(TradeRequest),
    /// Somebody wants something with a chest.
    Chest(ChestRequest),
    /// Something about the shop.
    Shop(ShopRequest),
    /// Something about groups.
    Guild(GuildRequest),
    /// Something about the forums of groups.
    Forum(ForumRequest),
    /// Something about joining groups.
    Invitation(InvitationRequest),
    /// It wants to know what somebody becomes in the hotel.
    Talent(TalentRequest),
    /// It wants something with the promise on a statue.
    Promise(ItemId, PromiseWish),
    /// Something about quests.
    Quest(QuestRequest),
    /// Something about the camera.
    Camera(CameraRequest),
    /// Something about collectibles.
    Collectible(CollectibleRequest),
    /// Something about events in rooms.
    Event(EventRequest),
    /// Something about the wheel of fortune.
    Wheel(WheelRequest),
    /// Something about a poll.
    Poll(PollRequest),
    /// Something about the soundboard.
    Sound(SoundRequest),
    /// Something about the marketplace.
    Market(MarketRequest),
    /// Something about reward tracks.
    Track(TrackRequest),
    /// Something of the clubs.
    Club(ClubRequest),
    /// Something about money.
    Money(MoneyRequest),
    /// It wants something for its navigator.
    Navigator(NavigatorRequest),
    /// It is going.
    Disconnect,
}

impl Request {
    /// Reads a request. `None` is one the hotel does not know, which a client sends a good many of.
    ///
    /// # Errors
    ///
    /// [`ReadError`] when it is one the hotel knows and there is less in it than there should be.
    pub fn read(header: Header, body: &[u8]) -> Result<Option<Self>, ReadError> {
        let mut body = PacketReader::new(body);
        Ok(Some(match header {
            RELEASE => Self::Release(body.read_string()?.into_owned()),
            MACHINE => {
                let machine = body.read_string()?;
                Self::Machine(machine.chars().take(MACHINE_LENGTH).collect())
            }
            LOG_IN => {
                let ticket = body.read_string()?.into_owned();
                // How long the client took to load, which is of no use. Older ones end after it, or before.
                let is_known_to = body.remaining() >= 4 && body.read_i32().is_ok();
                let token = if is_known_to && body.remaining() > 0 {
                    body.read_string()?.into_owned()
                } else {
                    String::new()
                };
                Self::LogIn(ticket, token)
            }
            PONG_ASKED => Self::Echo(body.read_i32()?),
            USER_DATA => Self::WhoAmI,
            ROOM_DATA => Self::RoomData {
                room: body.read_i32()?,
                // Two numbers: whether it is entering and whether it was sent there by somebody. All
                // but one way of filling them in mean the same.
                entering: !(body.read_i32()? == 0 && body.read_i32()? == 1),
            },
            // The square to come in on may follow, which is not a client's to say.
            LOAD_ROOM => Self::LoadRoom {
                room: body.read_i32()?,
                password: body.read_string_clamped().into_owned(),
            },
            FIRST_FLOOR | ROOM_FLOOR => Self::EnterRoom,
            WALK => Self::Walk(position(&mut body)?),
            LOOK => Self::Look(position(&mut body)?),
            INVENTORY | INVENTORY_FROM_OUTSIDE => Self::Inventory,
            PLACE_ITEM => {
                let (item, at) = placement(&body.read_string()?);
                Self::Place(item, at)
            }
            // The client has moved it already and has to hear where it still is, so a square that
            // is on no floor is asked for as well.
            MOVE_ITEM => Self::Move(
                ItemId::new(body.read_i32()?),
                position(&mut body)?.unwrap_or(NOWHERE),
                Direction::from_rotation(body.read_i32()?),
            ),
            MOVE_WALL_ITEM => Self::MoveOnWall(
                ItemId::new(body.read_i32()?),
                WallPlace::parse(&body.read_string()?),
            ),
            PICK_UP => {
                // Whether it is on the floor or on a wall, which its number says as well.
                body.read_i32()?;
                let item = ItemId::new(body.read_i32()?);
                // Their client has asked them, if it had to.
                let is_meant = !body.is_empty() && body.read_bool()?;
                Self::PickUp(item, is_meant)
            }
            PICK_UP_MANY => Self::PickUpMany(several(&mut body)?),
            // Which state the client expects it to get follows. It gets the one that comes next.
            USE_FLOOR_ITEM | USE_WALL_ITEM => use_of(&mut body)?,
            // What follows is for things that do something else for each way they are clicked. The
            // client has the number of what is on a wall negated.
            CLICK => Self::Click(ItemId::new(body.read_i32()?.checked_abs().unwrap_or(0))),
            UNWRAP => Self::Unwrap(ItemId::new(body.read_i32()?)),
            ACHIEVEMENTS => Self::Achievements,
            BOTS => Self::Bots,
            PLACE_BOT => Self::PlaceBot(bot(&mut body)?, position(&mut body)?),
            MOVE_BOT => Self::MoveBot(
                bot(&mut body)?,
                position(&mut body)?,
                Direction::from_rotation(body.read_i32()?),
            ),
            PICK_UP_BOT => Self::PickUpBot(bot(&mut body)?),
            BOT_SETTING => Self::BotSetting(bot(&mut body)?, body.read_i32()?),
            TEACH_BOT => Self::TeachBot(
                bot(&mut body)?,
                body.read_i32()?,
                body.read_string()?.into_owned(),
            ),
            TALK => said(&mut body, |text| (Tone::Talk, text))?,
            SHOUT => said(&mut body, |text| (Tone::Shout, text))?,
            // Whom to, and then what: a name has no space in it.
            WHISPER => said(&mut body, |text| match text.split_once(' ') {
                Some((name, text)) => (Tone::Whisper(name.to_owned()), text),
                None => (Tone::Whisper(text.to_owned()), ""),
            })?,
            START_TYPING => Self::Type(true),
            STOP_TYPING => Self::Type(false),
            IGNORED_USERS => Self::IgnoredUsers,
            IGNORE => Self::Ignore(body.read_i32()?, false),
            IGNORE_IN_ROOM => Self::Ignore(body.read_i32()?, true),
            STOP_IGNORING => Self::StopIgnoring(body.read_i32()?),
            CHOOSE_BUBBLE => {
                let bubble = body.read_i32()?;
                let size = body.read_i32().ok().filter(|size| (0..=4).contains(size));
                Self::ChooseBubble(bubble, size)
            }
            LEAVE_ROOM => Self::LeaveRoom,
            DISCONNECT | ASK_FOR_KEY | GIVE_KEY => Self::Disconnect,
            _ => return elsewhere(header, &mut body),
        }))
    }
}

/// Reads a request that is in another file, with those like it.
fn elsewhere(header: Header, body: &mut PacketReader<'_>) -> Result<Option<Request>, ReadError> {
    if let Some(request) = NavigatorRequest::read(header, body)? {
        return Ok(Some(Request::Navigator(request)));
    }
    if let Some((item, wish)) = promises::read(header, body)? {
        return Ok(Some(Request::Promise(item, wish)));
    }
    if let Some(request) = TalentRequest::read(header, body)? {
        return Ok(Some(Request::Talent(request)));
    }
    if let Some(request) = TrackRequest::read(header, body)? {
        return Ok(Some(Request::Track(request)));
    }
    if let Some(request) = CameraRequest::read(header, body)? {
        return Ok(Some(Request::Camera(request)));
    }
    if let Some(request) = CollectibleRequest::read(header, body)? {
        return Ok(Some(Request::Collectible(request)));
    }
    if let Some(request) = WheelRequest::read(header, body)? {
        return Ok(Some(Request::Wheel(request)));
    }
    if let Some(request) = PollRequest::read(header, body)? {
        return Ok(Some(Request::Poll(request)));
    }
    if let Some(request) = SoundRequest::read(header, body)? {
        return Ok(Some(Request::Sound(request)));
    }
    if let Some(request) = MarketRequest::read(header, body)? {
        return Ok(Some(Request::Market(request)));
    }
    if let Some(request) = QuestRequest::read(header, body)? {
        return Ok(Some(Request::Quest(request)));
    }
    if let Some(names) = activity::read(header, body)? {
        return Ok(Some(Request::Did(names)));
    }
    if let Some(request) = DoorRequest::read(header, body)? {
        return Ok(Some(Request::Door(request)));
    }
    if let Some(request) = ForumRequest::read(header, body)? {
        return Ok(Some(Request::Forum(request)));
    }
    if let Some(request) = InvitationRequest::read(header, body)? {
        return Ok(Some(Request::Invitation(request)));
    }
    if let Some((screen, request)) = ScreenRequest::read(header, body)? {
        return Ok(Some(Request::Screen(screen, request)));
    }
    if let Some((horse, request)) = HorseRequest::read(header, body)? {
        return Ok(Some(Request::Horse(horse, request)));
    }
    if let Some(request) = EventRequest::read(header, body)? {
        return Ok(Some(Request::Event(request)));
    }
    in_a_room(header, body)
}

/// The same for what somebody does in a room, and for what is about the hotel's people.
fn in_a_room(header: Header, body: &mut PacketReader<'_>) -> Result<Option<Request>, ReadError> {
    if let Some(request) = PetRequest::read(header, body)? {
        return Ok(Some(Request::Pet(request)));
    }
    if let Some(request) = LooksRequest::read(header, body)? {
        return Ok(Some(Request::Looks(request)));
    }
    if let Some(request) = NamingRequest::read(header, body)? {
        return Ok(Some(Request::Naming(request)));
    }
    if let Some(request) = MentionRequest::read(header, body)? {
        return Ok(Some(Request::Mention(request)));
    }
    if let Some(request) = Window::read(header, body)? {
        return Ok(Some(Request::Window(request)));
    }
    if let Some(request) = FrontRequest::read(header, body)? {
        return Ok(Some(Request::Front(request)));
    }
    if let Some(request) = HabbiconRequest::read(header, body)? {
        return Ok(Some(Request::Habbicon(request)));
    }
    if let Some(request) = NewcomerRequest::read(header, body)? {
        return Ok(Some(Request::Newcomer(request)));
    }
    if let Some(request) = ProfileRequest::read(header, body)? {
        return Ok(Some(Request::Profile(request)));
    }
    if let Some(request) = FineryRequest::read(header, body)? {
        return Ok(Some(Request::Finery(request)));
    }
    if let Some(request) = InsigniaRequest::read(header, body)? {
        return Ok(Some(Request::Insignia(request)));
    }
    if let Some(request) = DrawingRequest::read(header, body)? {
        return Ok(Some(Request::Drawing(request)));
    }
    if let Some(request) = WordRequest::read(header, body)? {
        return Ok(Some(Request::Words(request)));
    }
    if let Some(request) = GestureRequest::read(header, body)? {
        return Ok(Some(Request::Gesture(request)));
    }
    if let Some(request) = EffectRequest::read(header, body)? {
        return Ok(Some(Request::Effect(request)));
    }
    if let Some(request) = MusicRequest::read(header, body)? {
        return Ok(Some(Request::Music(request)));
    }
    if let Some(request) = FurnitureRequest::read(header, body)? {
        return Ok(Some(Request::Furniture(request)));
    }
    if let Some(request) = GuildRequest::read(header, body)? {
        return Ok(Some(Request::Guild(request)));
    }
    if let Some(request) = ModerationRequest::read(header, body)? {
        return Ok(Some(Request::Moderation(request)));
    }
    if let Some(request) = HousekeepingRequest::read(header, body)? {
        return Ok(Some(Request::Housekeeping(request)));
    }
    if let Some(request) = RegimeRequest::read(header, body)? {
        return Ok(Some(Request::Regime(request)));
    }
    if let Some(request) = ChestRequest::read(header, body)? {
        return Ok(Some(Request::Chest(request)));
    }
    if let Some(request) = WiredRequest::read(header, body)? {
        return Ok(Some(Request::Wired(request)));
    }
    among_people(header, body)
}

/// The same for what people do with each other, and with what is theirs.
fn among_people(header: Header, body: &mut PacketReader<'_>) -> Result<Option<Request>, ReadError> {
    if let Some(request) = FriendRequest::read(header, body)? {
        return Ok(Some(Request::Friends(request)));
    }
    if let Some(request) = LetterRequest::read(header, body)? {
        return Ok(Some(Request::Letters(request)));
    }
    if let Some(request) = TradeRequest::read(header, body)? {
        return Ok(Some(Request::Trade(request)));
    }
    if let Some(request) = ClubRequest::read(header, body)? {
        return Ok(Some(Request::Club(request)));
    }
    if let Some(request) = ShopRequest::read(header, body)? {
        return Ok(Some(Request::Shop(request)));
    }
    if let Some(request) = MoneyRequest::read(header, body)? {
        return Ok(Some(Request::Money(request)));
    }
    Ok(EstateRequest::read(header, body)?.map(Request::Estate))
}

/// Something said, of which the words come first, and in them, for some, whom it is said to.
fn said(
    body: &mut PacketReader<'_>,
    tone: impl FnOnce(&str) -> (Tone, &str),
) -> Result<Request, ReadError> {
    let text = body.read_string()?;
    let (tone, text) = tone(&text);
    Ok(Request::Say(Said {
        tone,
        text: text.to_owned(),
        // Older clients leave out how it is to look.
        bubble: body.read_i32().unwrap_or(0),
        colour: body
            .read_string_clamped()
            .chars()
            .take(COLOUR_LENGTH)
            .collect(),
    }))
}

pub(super) fn position(body: &mut PacketReader<'_>) -> Result<Option<Position>, ReadError> {
    let (x, y) = (body.read_i32()?, body.read_i32()?);
    Ok(u16::try_from(x)
        .ok()
        .zip(u16::try_from(y).ok())
        .map(|(x, y)| Position::new(x, y)))
}

/// A bot, which a client knows by a number below zero once it is in a room.
fn bot(body: &mut PacketReader<'_>) -> Result<BotId, ReadError> {
    Ok(BotId::new(body.read_i32()?.checked_abs().unwrap_or(0)))
}

/// What is to be put down, and where: `12 3 4 2` on the floor, `12 :w=3,4 l=12,30 l` on a wall.
fn placement(text: &str) -> (ItemId, Option<Placement>) {
    let mut words = text.splitn(2, ' ');
    // The client has a present's number negated, to know it by.
    let item = words
        .next()
        .and_then(|item| item.parse::<i32>().ok())
        .map_or(0, |item| item.checked_abs().unwrap_or(0));
    let place = words.next().unwrap_or_default();

    let mut numbers = place.split(' ');
    let mut number = || numbers.next()?.parse::<i32>().ok();
    let on_floor = number()
        .zip(number())
        .zip(number())
        .and_then(|((x, y), rotation)| {
            let square = Position::new(u16::try_from(x).ok()?, u16::try_from(y).ok()?);
            Some(Placement::Floor(square, Direction::from_rotation(rotation)))
        });
    let at = on_floor.or_else(|| WallPlace::parse(place).map(Placement::Wall));
    (ItemId::new(item), at)
}

/// Somebody uses something. Which of the things it does they want follows, which matters to a jukebox.
/// What is to be picked up at once: as much of it as arrived, and nothing when it is more than may be asked.
fn several(body: &mut PacketReader<'_>) -> Result<Vec<ItemId>, ReadError> {
    let count = usize::try_from(body.read_i32()?).unwrap_or(0);
    if count > MOST_PICKED_UP {
        return Ok(Vec::new());
    }
    let items = std::iter::from_fn(|| body.read_i32().ok());
    Ok(items.take(count).map(ItemId::new).collect())
}

fn use_of(body: &mut PacketReader<'_>) -> Result<Request, ReadError> {
    let item = ItemId::new(body.read_i32()?);
    Ok(Request::Use(item, body.read_i32().unwrap_or(0)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use octane_game::furniture::WallPlace;
    use octane_game::{BotId, Direction, ItemId, PetId, Placement, Position, Understanding};
    use octane_protocol::{Header, PacketWriter, frame};

    use super::{NOWHERE, PetRequest, Request, WiredRequest};
    use crate::chat::{Said, Tone};

    /// Reads a packet with this body, as a client would have sent it.
    fn read(header: u16, write: impl Fn(&mut PacketWriter)) -> Option<Request> {
        let mut packet = PacketWriter::new(Header::new(header));
        write(&mut packet);
        let bytes = packet.finish().unwrap();
        let (frame, _) = frame::decode(&bytes).unwrap().unwrap();
        Request::read(frame.header, frame.body).unwrap()
    }

    #[test]
    fn a_login_is_its_ticket() {
        let request = read(2419, |body| {
            body.write_string("a ticket").unwrap();
            body.write_i32(1234);
            body.write_string("").unwrap();
        });
        assert_eq!(
            request,
            Some(Request::LogIn("a ticket".to_owned(), String::new()))
        );
    }

    #[test]
    fn a_room_may_be_asked_for_with_and_without_a_password() {
        let with = read(2312, |body| {
            body.write_i32(5);
            body.write_string("open sesame").unwrap();
            body.write_i32(1);
            body.write_i32(1);
        });
        let without = read(2312, |body| body.write_i32(5));

        assert_eq!(
            with,
            Some(Request::LoadRoom {
                room: 5,
                password: "open sesame".to_owned()
            })
        );
        assert_eq!(
            without,
            Some(Request::LoadRoom {
                room: 5,
                password: String::new()
            })
        );
    }

    #[test]
    fn a_client_says_what_it_understands_of_wired() {
        let said = |version, things| {
            let request = read(10029, |body| {
                body.write_i32(version);
                body.write_i32(things);
            });
            request.unwrap()
        };
        let understands = |bends, jumps, veils| {
            let what = Understanding {
                bends,
                jumps,
                veils,
            };
            Request::Wired(WiredRequest::Understand(what))
        };
        assert_eq!(said(1, 7), understands(true, true, true));
        assert_eq!(said(1, 2), understands(true, false, false));
        assert_eq!(said(2, 5), understands(false, true, true));
        for (version, things) in [(0, 7), (-1, 7), (1, 0), (1, -1)] {
            assert_eq!(said(version, things), understands(false, false, false));
        }
    }

    #[test]
    fn a_square_no_floor_has_is_no_square() {
        let walk = |x, y| {
            read(3320, |body| {
                body.write_i32(x);
                body.write_i32(y);
            })
        };
        assert_eq!(walk(3, 4), Some(Request::Walk(Some(Position::new(3, 4)))));
        assert_eq!(walk(-1, 4), Some(Request::Walk(None)));
        assert_eq!(walk(3, 70_000), Some(Request::Walk(None)));
    }

    #[test]
    fn only_a_client_sent_somewhere_without_entering_is_curious() {
        let ask = |first, second| {
            read(2230, |body| {
                body.write_i32(9);
                body.write_i32(first);
                body.write_i32(second);
            })
        };
        let answer = |entering| Some(Request::RoomData { room: 9, entering });
        assert_eq!(ask(0, 1), answer(false));
        assert_eq!(ask(1, 0), answer(true));
        assert_eq!(ask(0, 0), answer(true));
        assert_eq!(ask(1, 1), answer(true));
    }

    #[test]
    fn something_is_put_on_the_floor_or_on_a_wall() {
        let place = |text: &str| read(1258, |body| body.write_string(text).unwrap());
        let on_floor = Placement::Floor(Position::new(3, 4), Direction::East);
        let on_wall = Placement::Wall(WallPlace::parse(":w=3,4 l=12,30 l").unwrap());
        let placed = |at| Some(Request::Place(ItemId::new(12), at));

        assert_eq!(place("12 3 4 2"), placed(Some(on_floor.clone())));
        // A present, which is turned further than all the way round.
        assert_eq!(place("-12 3 4 10"), placed(Some(on_floor)));
        assert_eq!(place("12 :w=3,4 l=12,30 l"), placed(Some(on_wall)));
        for nowhere in ["12", "12 3 4", "12 -3 4 2", "12 :w=3,4", "12 "] {
            assert_eq!(place(nowhere), placed(None), "{nowhere:?}");
        }
        assert_eq!(
            place("something"),
            Some(Request::Place(ItemId::new(0), None))
        );
    }

    #[test]
    fn something_moved_off_the_floor_is_moved_nowhere() {
        let request = read(248, |body| {
            for number in [12, -1, 4, -2] {
                body.write_i32(number);
            }
        });
        let nowhere = Position::new(u16::MAX, u16::MAX);
        assert_eq!(
            request,
            Some(Request::Move(ItemId::new(12), nowhere, Direction::West))
        );
    }

    #[test]
    fn a_bot_is_the_same_in_a_room_and_out_of_it() {
        let numbers = |header, numbers: &[i32]| {
            read(header, |body| {
                for &number in numbers {
                    body.write_i32(number);
                }
            })
        };
        let bot = BotId::new(12);
        let square = Some(Position::new(3, 4));
        assert_eq!(
            numbers(1592, &[12, 3, 4]),
            Some(Request::PlaceBot(bot, square))
        );
        assert_eq!(
            numbers(9498, &[-12, 3, 4, 2]),
            Some(Request::MoveBot(bot, square, Direction::East))
        );
        assert_eq!(numbers(3323, &[-12]), Some(Request::PickUpBot(bot)));
        assert_eq!(numbers(1986, &[-12, 5]), Some(Request::BotSetting(bot, 5)));
        let nobody = BotId::new(0);
        assert_eq!(numbers(3323, &[i32::MIN]), Some(Request::PickUpBot(nobody)));
        assert_eq!(
            numbers(1592, &[12, -1, 4]),
            Some(Request::PlaceBot(bot, None))
        );
    }

    #[test]
    fn a_whisper_begins_with_whom_it_is_to() {
        let whisper = |text: &str| {
            read(1543, |body| {
                body.write_string(text).unwrap();
                body.write_i32(5);
                body.write_string("#ff0000").unwrap();
            })
        };
        let to = |name: &str, text: &str| {
            Some(Request::Say(Said {
                tone: Tone::Whisper(name.to_owned()),
                text: text.to_owned(),
                bubble: 5,
                colour: "#ff0000".to_owned(),
            }))
        };
        assert_eq!(whisper("Bob see you there"), to("Bob", "see you there"));
        assert_eq!(whisper("Bob"), to("Bob", ""));
        assert_eq!(whisper(" hello"), to("", "hello"));
    }

    #[test]
    fn something_said_is_plain_when_a_client_does_not_say_how_it_looks() {
        let talk = |colour: &str| {
            read(1314, |body| {
                body.write_string("hello").unwrap();
                if !colour.is_empty() {
                    body.write_i32(0);
                    body.write_string(colour).unwrap();
                }
            })
        };
        let said = |colour: &str| {
            Some(Request::Say(Said {
                tone: Tone::Talk,
                text: "hello".to_owned(),
                bubble: 0,
                colour: colour.to_owned(),
            }))
        };
        assert_eq!(talk(""), said(""));
        assert_eq!(talk(&"x".repeat(5000)), said(&"x".repeat(32)));
    }

    #[test]
    fn a_pet_goes_where_it_is_put_or_wherever_there_is_space() {
        let place = |x, y| {
            read(2647, |body| {
                for number in [5, x, y] {
                    body.write_i32(number);
                }
            })
        };
        let placed = |at| Some(Request::Pet(PetRequest::Place(PetId::new(5), at)));
        assert_eq!(place(2, 3), placed(Some(Position::new(2, 3))));
        assert_eq!(place(0, 3), placed(Some(Position::new(0, 3))));
        assert_eq!(place(0, 0), placed(None));
        assert_eq!(place(-1, 0), placed(Some(NOWHERE)));
    }

    #[test]
    fn a_text_is_as_large_as_a_client_can_draw_it() {
        let choose = |size| {
            read(1030, |body| {
                body.write_i32(7);
                if let Some(size) = size {
                    body.write_i32(size);
                }
            })
        };
        let chosen = |size| Some(Request::ChooseBubble(7, size));
        assert_eq!(choose(None), chosen(None));
        assert_eq!(choose(Some(4)), chosen(Some(4)));
        assert_eq!(choose(Some(5)), chosen(None));
        assert_eq!(choose(Some(-1)), chosen(None));
    }

    #[test]
    fn a_machine_has_no_more_name_than_a_client_makes_up() {
        let request = read(2490, |body| {
            body.write_string(&"é".repeat(100)).unwrap();
        });
        assert_eq!(request, Some(Request::Machine("é".repeat(64))));
    }

    #[test]
    fn what_the_hotel_does_not_know_is_nothing_and_what_is_cut_short_is_an_error() {
        assert_eq!(Request::read(Header::new(9999), b"anything"), Ok(None));
        assert!(Request::read(Header::new(3320), &[0, 0, 0, 1]).is_err());
    }
}
