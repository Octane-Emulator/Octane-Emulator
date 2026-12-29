//! What a room tells its clients.
//!
//! A packet is put together once and shared by everybody it goes to. The layouts are the reference
//! implementation's, checked byte for byte against what its own composers write.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::bot::{Bot, BotId, Trade};
use super::chat::{Line, Voice};
use super::pads::Pad;
use super::profile::{Gender, Group, GroupRole, NameStyle, Profile};
use super::visitor::Entrance;
use crate::floor::{Layout, Position, Tells, height};
use crate::furniture::ItemId;
use crate::walking::{StatusRecord, Unit};

const BOT_SKILLS: Header = Header::new(69);
const HOTEL_VIEW: Header = Header::new(122);
const NOTICE: Header = Header::new(909);
const LEAVE_A_NOTE: Header = Header::new(2366);

/// What the client is told in place of a note that whoever writes there writes commands.
const COMMANDS: i32 = -1234;
const IGNORING: Header = Header::new(207);
const BOT_MENU: Header = Header::new(296);
pub(super) const USERS: Header = Header::new(374);
const BOT_REFUSED: Header = Header::new(639);
pub(super) const SHOUT: Header = Header::new(1036);
const EFFECT: Header = Header::new(1167);
const FLOOR_MODEL: Header = Header::new(1301);
pub(super) const TALK: Header = Header::new(1446);
const IS_PLAYING: Header = Header::new(448);
const LIVES: Header = Header::new(2324);
const HAND_ITEM: Header = Header::new(1474);
const HANDED: Header = Header::new(354);
const BOT_SETTING: Header = Header::new(1618);
const TAGS: Header = Header::new(1255);
const ACTION: Header = Header::new(1631);
const USER_STATUS: Header = Header::new(1640);
const TYPING: Header = Header::new(1717);
const USER_IDLE: Header = Header::new(1797);
const NAMED: Header = Header::new(2182);
const DANCE: Header = Header::new(2233);
const GROUP_BADGES: Header = Header::new(2402);
const USER_REMOVED: Header = Header::new(2661);
pub(super) const WHISPER: Header = Header::new(2704);
const HEIGHT_MAP: Header = Header::new(2753);
const LEVEL: Header = Header::new(2816);
const HABBICON: Header = Header::new(9410);
const LOCK_BEGINS: Header = Header::new(3753);
const LOCK_IS_AGREED: Header = Header::new(382);
const LOCK_IS_DONE: Header = Header::new(770);
const RENAMED: Header = Header::new(2182);
const LOOKS: Header = Header::new(3920);
const ROOM_MAKER: Header = Header::new(2064);
const UNSEEN: Header = Header::new(5104);
const HANDS_ARE_TIED: Header = Header::new(5105);
const HIDDEN_AREA: Header = Header::new(6001);
const RULES: Header = Header::new(1508);
const MYSTERY_IS_OVER: Header = Header::new(596);
const MYSTERY_WAITS: Header = Header::new(3201);
const BUBBLE: Header = Header::new(1992);
const SOUND: Header = Header::new(2303);
const LEAPT: Header = Header::new(3207);
const FAVOURITE_GROUP: Header = Header::new(3403);
const PAD_PRESSED: Header = Header::new(9406);
const QUIZ: Header = Header::new(2665);
const VOTE: Header = Header::new(2589);
const VOTES: Header = Header::new(1066);
const SQUARES_TAKEN: Header = Header::new(3990);
const RESPECTED: Header = Header::new(2815);

/// The kind of unit a record describes: a user, as opposed to a pet or a bot.
const KIND_USER: i32 = 1;

/// The kind of unit a record describes: a pet.
pub(super) const KIND_PET: i32 = 2;

/// The kind of unit a record describes: a bot.
const KIND_BOT: i32 = 4;

/// What a bot can be taught or asked, by the client's numbers, in the order its menu gets them.
const BOT_SKILLS_OFFERED: [i16; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11];

/// What can be had of Frank: that he turns.
const ESCORT_SKILLS: [i16; 1] = [11];

/// Those of them that take something to go with them, which the client makes buttons of. There is
/// nothing to go with them here, so the buttons would be empty.
const BOT_SKILLS_WITH_DATA: [i16; 2] = [7, 8];

/// How high, in hundredths, somebody has set things to be placed on a tile.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn level(tile: ItemId, height: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LEVEL, 8);
    packet.write_i32(tile.shown());
    packet.write_i32(height);
    Packet::seal(packet)
}

/// A box of the room cannot do what it is to, which the client says in a bubble of its own. It has the text by this
/// key.
///
/// # Errors
///
/// Never.
pub fn wired_fails(why: &str) -> Result<Packet, WriteError> {
    wired_warns(why, "WIRD2")
}

/// The same for a box that does too much of something, with another picture.
///
/// # Errors
///
/// Never.
pub fn wired_overdoes(what: &str) -> Result<Packet, WriteError> {
    wired_warns(what, "WIRD0")
}

fn wired_warns(why: &str, picture: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BUBBLE);
    packet.write_string("wired.error")?;
    packet.write_i32(2);
    for text in [
        "image",
        &format!("${{image.library.url}}album1584/{picture}.png"),
        "message",
        &format!("${{room.error.wired.{why}}}"),
    ] {
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}

/// One of the sounds that songs are made of is heard in a room.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn sound(room: i32, sound: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(SOUND, 8);
    packet.write_i32(room);
    packet.write_i32(sound);
    Packet::seal(packet)
}

/// Sends the client back to the hotel view.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn hotel_view() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(HOTEL_VIEW, 0))
}

/// How high things stand on each square, and where nothing may be stacked.
///
/// For a model with a row of the wrong length this differs from the reference implementation, which
/// leaves such rows out of the count of squares, works the width out from that count, and then sends
/// every square after all. One model it ships has such a row, `the_den`: its clients are told of a
/// floor 15 wide where it is 16, and read every row but the first out of step.
///
/// # Errors
///
/// [`WriteError`] when the packet comes out too large to send.
pub fn height_map(layout: &Layout, tells: Tells) -> Result<Packet, WriteError> {
    let width = i32::from(layout.width());
    let squares = width * i32::from(layout.length());
    let bytes = usize::from(layout.width()) * usize::from(layout.length()) * 2;

    let mut packet = PacketWriter::with_capacity(HEIGHT_MAP, bytes + 8);
    packet.write_i32(width);
    packet.write_i32(squares);
    for tile in layout.tiles() {
        packet.write_i16(tells.of(*tile));
    }
    Packet::seal(packet)
}

/// The floor itself, which the client draws. `wall_height` is `-1` for walls as high as the floor
/// makes them.
///
/// # Errors
///
/// [`WriteError`] when the model is too long to send.
pub fn floor_model(layout: &Layout, wall_height: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FLOOR_MODEL, layout.map().len() + 7);
    // Which of its two scales the client starts from: true is 32, false 64.
    packet.write_bool(true);
    packet.write_i32(wall_height);
    packet.write_string(layout.map())?;
    Packet::seal(packet)
}

/// Who is in the room, or who has just come in, each with how they have.
///
/// # Errors
///
/// [`WriteError`] when somebody has a text too long to send, or there are too many of them.
pub fn users<'a, People>(people: People) -> Result<Packet, WriteError>
where
    People: IntoIterator<Item = (&'a Profile, &'a Unit, Entrance)>,
    People::IntoIter: ExactSizeIterator + Clone,
{
    let people = people.into_iter();
    let count = length(people.len());

    let mut packet = PacketWriter::with_capacity(USERS, people.len() * 192);
    packet.write_i32(count);
    for (profile, unit, by) in people.clone() {
        user(&mut packet, profile, unit, by)?;
    }

    // Added to the packet later than the rest, and so written after the last record: a client that
    // knows nothing of them reads what it knows and leaves these.
    packet.write_i32(count);
    for (profile, unit, _) in people.clone() {
        packet.write_i32(unit.id());
        packet.write_i32(profile.pose.direction);
        packet.write_i32(profile.pose.offset_x);
        packet.write_i32(profile.pose.offset_y);
    }
    packet.write_i32(count);
    for (profile, unit, _) in people {
        packet.write_i32(unit.id());
        packet.write_i32(role_number(profile.group_role));
    }
    Packet::seal(packet)
}

/// One user's record.
fn user(
    packet: &mut PacketWriter,
    profile: &Profile,
    unit: &Unit,
    by: Entrance,
) -> Result<(), WriteError> {
    packet.write_i32(profile.id);
    packet.write_string(&profile.name)?;
    packet.write_string(&profile.motto)?;
    packet.write_i32(profile.backdrop.background);
    packet.write_i32(profile.backdrop.stand);
    packet.write_i32(profile.backdrop.overlay);
    packet.write_i32(profile.backdrop.card);
    packet.write_string(&profile.figure)?;

    packet.write_i32(unit.id());
    packet.write_i32(i32::from(unit.position().x));
    packet.write_i32(i32::from(unit.position().y));
    packet.write_string(&height::text(unit.height()))?;
    packet.write_i32(i32::from(unit.body().rotation()));

    packet.write_i32(KIND_USER);
    packet.write_string(match profile.gender {
        Gender::Male => "M",
        Gender::Female => "F",
    })?;
    if let Some(group) = &profile.favourite_group {
        packet.write_i32(group.id);
        // The group's status, which is only ever this.
        packet.write_i32(1);
        packet.write_string(&group.name)?;
    } else {
        packet.write_i32(-1);
        packet.write_i32(-1);
        packet.write_string("")?;
    }
    // A figure for the swimming pool, which nobody has.
    packet.write_string("")?;
    packet.write_i32(profile.achievement_score);
    // Whether they are a moderator. The reference implementation says so of everybody.
    packet.write_bool(true);

    packet.write_string(&profile.name_style.icon)?;
    prefix(packet, &profile.name_style)?;
    packet.write_string(&profile.name_style.order)?;
    packet.write_i32(profile.badge_rank.unwrap_or(-1));

    // How they came in, and by which teleporter.
    let (way, teleporter) = match by {
        Entrance::Door => ("door", 0),
        Entrance::Link => ("room_network", 0),
        Entrance::Teleporter(teleporter) => ("teleport", teleporter.shown()),
    };
    packet.write_string(way)?;
    packet.write_i32(teleporter);
    packet.write_i32(profile.backdrop.border);
    Ok(())
}

/// Somebody in the room is called something else from now on.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn renamed(user: i32, unit: i32, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RENAMED);
    packet.write_i32(user);
    packet.write_i32(unit);
    packet.write_string(name)?;
    Packet::seal(packet)
}

/// What somebody in the room has come to look like.
///
/// # Errors
///
/// [`WriteError`] when a text of theirs is too long to send.
pub fn looks(profile: &Profile, unit: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LOOKS, 192);
    packet.write_i32(unit);
    packet.write_string(&profile.figure)?;
    packet.write_string(profile.gender.letter())?;
    packet.write_string(&profile.motto)?;
    packet.write_i32(profile.achievement_score);
    packet.write_i32(profile.backdrop.background);
    packet.write_i32(profile.backdrop.stand);
    packet.write_i32(profile.backdrop.overlay);
    packet.write_i32(profile.backdrop.card);
    packet.write_string(&profile.name_style.icon)?;
    prefix(&mut packet, &profile.name_style)?;
    packet.write_string(&profile.name_style.order)?;
    packet.write_i32(profile.backdrop.border);
    packet.write_i32(profile.pose.direction);
    packet.write_i32(profile.pose.offset_x);
    packet.write_i32(profile.pose.offset_y);
    Packet::seal(packet)
}

/// Which furniture is not to be seen, if there is something on that hides it.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than fits in a packet.
pub fn unseen(room: i32, is_on: bool, items: &[ItemId]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(UNSEEN, 9 + items.len() * 4);
    packet.write_i32(room);
    packet.write_bool(is_on);
    packet.write_i32(i32::try_from(items.len()).unwrap_or(i32::MAX));
    for item in items {
        packet.write_i32(item.shown());
    }
    Packet::seal(packet)
}

/// Whether nobody can hand anybody anything in a room.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn hands_are_tied(room: i32, are_tied: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(HANDS_ARE_TIED, 5);
    packet.write_i32(room);
    packet.write_bool(are_tied);
    Packet::seal(packet)
}

/// What rules a room for somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own, and any goes with any"
)]
pub struct Ruling {
    /// Nobody can hand anybody anything.
    pub ties_hands: bool,
    /// The list of who is here is only for those with rights.
    pub hides_people: bool,
    /// They may move furniture in any room.
    pub moves_furniture: bool,
    /// Furniture that is there to be out of sight is not seen.
    pub hides_unseen: bool,
    /// Nobody can take photos.
    pub forbids_photos: bool,
}

/// What rules a room for somebody.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn ruling(ruling: &Ruling) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(RULES, 6);
    packet.write_bool(ruling.ties_hands);
    packet.write_bool(ruling.hides_people);
    packet.write_bool(ruling.moves_furniture);
    packet.write_bool(ruling.hides_unseen);
    // The client reads this one and does nothing with it.
    packet.write_bool(false);
    packet.write_bool(ruling.forbids_photos);
    Packet::seal(packet)
}

/// A part of a room that something hides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and any goes with any"
)]
pub struct HiddenArea {
    /// What hides it.
    pub item: ItemId,
    /// Whether it does.
    pub is_on: bool,
    /// The first of its squares.
    pub root: (i32, i32),
    /// How many squares it is wide and long.
    pub size: (i32, i32),
    /// Whether it is everything else that is hidden.
    pub is_inverted: bool,
    /// Whether what hangs on the walls is hidden as well.
    pub hides_walls: bool,
    /// Whether what is hidden is not seen at all.
    pub is_unseen: bool,
}

/// Has a part of a room be hidden, or be seen again.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn hidden_area(area: &HiddenArea) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(HIDDEN_AREA, 24);
    packet.write_i32(area.item.shown());
    packet.write_bool(area.is_on);
    for number in [area.root.0, area.root.1, area.size.0, area.size.1] {
        packet.write_i32(number);
    }
    packet.write_bool(area.is_inverted);
    packet.write_bool(area.hides_walls);
    packet.write_bool(area.is_unseen);
    Packet::seal(packet)
}

/// Asks somebody whether they want to lock something with somebody else, as the first of the two or not.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn lock_begins(item: ItemId, is_first: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LOCK_BEGINS, 5);
    packet.write_i32(item.shown());
    packet.write_bool(is_first);
    Packet::seal(packet)
}

/// The other has agreed to lock it.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn lock_is_agreed(item: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LOCK_IS_AGREED, 4);
    packet.write_i32(item.shown());
    Packet::seal(packet)
}

/// It is locked, or it will not be: either way there is nothing more to ask.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn lock_is_done(item: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LOCK_IS_DONE, 4);
    packet.write_i32(item.shown());
    Packet::seal(packet)
}

/// Opens the window in which somebody makes a room.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn room_maker() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(ROOM_MAKER, 0))
}

/// Which bots are in the room, or what one of them has come to look like. They are told of like people
/// are, but by themselves.
///
/// # Errors
///
/// [`WriteError`] when a bot has a text too long to send, or there are too many of them.
pub fn bots<'a, Bots>(bots: Bots) -> Result<Packet, WriteError>
where
    Bots: IntoIterator<Item = (&'a Bot, &'a Unit)>,
    Bots::IntoIter: ExactSizeIterator,
{
    let bots = bots.into_iter();
    let mut packet = PacketWriter::with_capacity(USERS, 4 + bots.len() * 192);
    packet.write_i32(length(bots.len()));
    for (bot, unit) in bots {
        bot_record(&mut packet, bot, unit)?;
    }
    Packet::seal(packet)
}

/// One bot's record.
fn bot_record(packet: &mut PacketWriter, bot: &Bot, unit: &Unit) -> Result<(), WriteError> {
    packet.write_i32(bot.id.in_room());
    packet.write_string(&bot.name)?;
    packet.write_string(&bot.motto)?;
    // Where people have a background, a stand, an overlay and a card.
    for _ in 0..4 {
        packet.write_i32(0);
    }
    packet.write_string(&bot.figure)?;

    packet.write_i32(unit.id());
    packet.write_i32(i32::from(unit.position().x));
    packet.write_i32(i32::from(unit.position().y));
    packet.write_string(&height::text(unit.height()))?;
    packet.write_i32(i32::from(unit.body().rotation()));

    packet.write_i32(KIND_BOT);
    packet.write_string(match bot.gender {
        Gender::Male => "M",
        Gender::Female => "F",
    })?;
    packet.write_i32(bot.owner.id);
    packet.write_string(&bot.owner.name)?;
    let skills: &[i16] = if bot.trade == Trade::Escort {
        &ESCORT_SKILLS
    } else {
        &BOT_SKILLS_OFFERED
    };
    packet.write_i32(length(skills.len()));
    for &skill in skills {
        packet.write_i16(skill);
    }

    // How it came in, by which teleporter, and its border.
    packet.write_string("unknown")?;
    packet.write_i32(0);
    packet.write_i32(0);
    Ok(())
}

/// The text before a name, and what it is dressed up with.
fn prefix(packet: &mut PacketWriter, style: &NameStyle) -> Result<(), WriteError> {
    packet.write_string(&style.prefix)?;
    packet.write_string(&style.prefix_colour)?;
    packet.write_string(&style.prefix_icon)?;
    packet.write_string(&style.prefix_effect)?;
    packet.write_string(&style.prefix_font)
}

/// Where units are going and what they are doing.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn user_status(records: &[StatusRecord]) -> Result<Packet, WriteError> {
    Packet::seal(statuses(records)?)
}

/// Somebody is something else in the group of the room from now on, which is told with what they are
/// doing.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn enrolled(record: &StatusRecord, role: GroupRole) -> Result<Packet, WriteError> {
    let mut packet = statuses(std::slice::from_ref(record))?;
    packet.write_i32(1);
    packet.write_i32(record.id);
    packet.write_i32(role_number(role));
    Packet::seal(packet)
}

fn statuses(records: &[StatusRecord]) -> Result<PacketWriter, WriteError> {
    let mut packet = PacketWriter::with_capacity(USER_STATUS, 4 + records.len() * 48);
    packet.write_i32(length(records.len()));
    for record in records {
        packet.write_i32(record.id);
        packet.write_i32(i32::from(record.position.x));
        packet.write_i32(i32::from(record.position.y));
        packet.write_string(&record.height)?;
        packet.write_i32(i32::from(record.head.rotation()));
        packet.write_i32(i32::from(record.body.rotation()));
        packet.write_string(&record.statuses)?;
    }
    Ok(packet)
}

/// The client's number for what somebody is in the group of the room.
const fn role_number(role: GroupRole) -> i32 {
    match role {
        GroupRole::None => 0,
        GroupRole::Admin => 1,
        GroupRole::Owner => 2,
        GroupRole::Member => 3,
    }
}

/// Somebody is at a gate that only opens for the club.
///
/// # Errors
///
/// None in practice: there is no text in it.
pub fn gate_is_for_the_club() -> Result<Packet, WriteError> {
    notice(3)
}

/// Somebody uses a hopper that only takes who wears an effect.
///
/// # Errors
///
/// None in practice: there is no text in it.
pub fn hopper_wants_a_costume() -> Result<Packet, WriteError> {
    notice(1)
}

/// Somebody uses a hopper that only takes who is in the club.
///
/// # Errors
///
/// None in practice: there is no text in it.
pub fn hopper_is_for_the_club() -> Result<Packet, WriteError> {
    notice(2)
}

/// Has somebody write on a note that they leave, or several commands at once if it is `None`.
///
/// # Errors
///
/// None in practice: the text in it is empty.
pub fn leave_a_note(note: Option<ItemId>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LEAVE_A_NOTE, 8);
    packet.write_i32(note.map_or(COMMANDS, ItemId::shown));
    packet.write_string("")?;
    Packet::seal(packet)
}

/// Everybody is asked something for so many thousandths of a second.
///
/// # Errors
///
/// [`WriteError`] when the question is too long.
pub fn quiz(question: &str, left: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(QUIZ);
    packet.write_string(question)?;
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_i32(left);
    // Its number, which question it is, and that it takes a yes or a no.
    packet.write_i32(-1);
    packet.write_i32(0);
    packet.write_i32(3);
    packet.write_string(question)?;
    Packet::seal(packet)
}

fn write_votes(packet: &mut PacketWriter, no: i32, yes: i32) -> Result<(), WriteError> {
    packet.write_i32(2);
    packet.write_string("0")?;
    packet.write_i32(no);
    packet.write_string("1")?;
    packet.write_i32(yes);
    Ok(())
}

/// A user says yes or no to it, and how many have by now.
///
/// # Errors
///
/// None in practice.
pub fn vote(user: i32, is_yes: bool, no: i32, yes: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(VOTE);
    packet.write_i32(user);
    packet.write_string(if is_yes { "1" } else { "0" })?;
    write_votes(&mut packet, no, yes)?;
    Packet::seal(packet)
}

/// How many have said yes and no to it.
///
/// # Errors
///
/// None in practice.
pub fn votes(no: i32, yes: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(VOTES);
    packet.write_i32(-1);
    write_votes(&mut packet, no, yes)?;
    Packet::seal(packet)
}

/// Somebody has pressed a pad of the soundboard: which user, who they are in the room, and what they are called.
///
/// # Errors
///
/// [`WriteError`] when a text in it is too long.
pub fn pad_pressed(pad: &Pad, user: i32, unit: i32, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PAD_PRESSED);
    packet.write_i32(pad.id);
    packet.write_string(&pad.url)?;
    packet.write_string(&pad.name)?;
    packet.write_i32(user);
    packet.write_i32(unit);
    packet.write_string(name)?;
    packet.write_string(&pad.classname)?;
    Packet::seal(packet)
}

/// On which squares there is furniture, for whoever draws a floor plan.
///
/// # Errors
///
/// None that can happen: there are not that many squares.
pub fn squares_taken(squares: &[Position]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SQUARES_TAKEN);
    packet.write_i32(i32::try_from(squares.len()).unwrap_or(i32::MAX));
    for square in squares {
        packet.write_i32(square.x.into());
        packet.write_i32(square.y.into());
    }
    Packet::seal(packet)
}

/// Somebody is respected, for the so manieth time.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn respected(user: i32, received: i32) -> Result<Packet, WriteError> {
    numbers(RESPECTED, &[user, received])
}

/// Why somebody cannot be respected in a room for shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unworthy {
    /// They are not on the stage.
    NotOnStage,
    /// There are too few people to see them.
    NoAudience,
}

/// Tells somebody why nobody is respected.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn unworthy(why: Unworthy) -> Result<Packet, WriteError> {
    notice(match why {
        Unworthy::NotOnStage => 4,
        Unworthy::NoAudience => 5,
    })
}

/// Something the client has words for, by its number for it.
fn notice(what: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NOTICE, 4);
    packet.write_i32(what);
    Packet::seal(packet)
}

/// The badges of groups that people in the room show.
///
/// # Errors
///
/// [`WriteError`] when one has a code too long to send.
pub fn group_badges(groups: &[&Group]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(GROUP_BADGES);
    packet.write_i32(length(groups.len()));
    for group in groups {
        packet.write_i32(group.id);
        packet.write_string(&group.badge)?;
    }
    Packet::seal(packet)
}

/// Somebody in the room shows this group from now on, or none.
///
/// # Errors
///
/// [`WriteError`] when it has a name too long to send.
pub fn favourite_group(unit: i32, group: Option<&Group>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FAVOURITE_GROUP);
    packet.write_i32(unit);
    packet.write_i32(group.map_or(0, |group| group.id));
    // Who may join it. That of no group is that of a large one.
    packet.write_i32(group.map_or(3, |group| group.state));
    packet.write_string(group.map_or("", |group| &group.name))?;
    Packet::seal(packet)
}

/// Puts groups in the order in which the emulator finds them, which keeps them in a hash map.
pub fn as_in_a_map(groups: &mut [&Group]) {
    let mut places = 16_u32;
    while length(groups.len()).unsigned_abs().saturating_mul(4) > places.saturating_mul(3) {
        places = places.saturating_mul(2);
    }
    groups.sort_by_key(|group| {
        let number = group.id.cast_unsigned();
        (number ^ (number >> 16)) & places.saturating_sub(1)
    });
}

/// A unit fell asleep or woke up.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn user_idle(unit: i32, asleep: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(USER_IDLE, 5);
    packet.write_i32(unit);
    packet.write_bool(asleep);
    Packet::seal(packet)
}

/// A unit dances, or stops: zero is no dance.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn dance(unit: i32, dance: i32) -> Result<Packet, WriteError> {
    numbers(DANCE, &[unit, dance])
}

/// A unit holds up a habbicon.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn habbicon(unit: i32, icon: i32) -> Result<Packet, WriteError> {
    numbers(HABBICON, &[unit, icon])
}

/// A unit wears an effect, or none if it is zero.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn effect(unit: i32, effect: i32) -> Result<Packet, WriteError> {
    // How long the client waits before it shows it.
    let delay = 0;
    numbers(EFFECT, &[unit, effect, delay])
}

/// A unit has something in its hand, or nothing if it is zero.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn hand_item(unit: i32, item: i32) -> Result<Packet, WriteError> {
    numbers(HAND_ITEM, &[unit, item])
}

/// A unit has given somebody what it held.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn handed(unit: i32, item: i32) -> Result<Packet, WriteError> {
    numbers(HANDED, &[unit, item])
}

/// A unit does something once, such as laugh or wave.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn action(unit: i32, action: i32) -> Result<Packet, WriteError> {
    numbers(ACTION, &[unit, action])
}

/// The tags somebody has.
///
/// # Errors
///
/// [`WriteError`] when one is too long to send.
pub fn tags(unit: i32, tags: &[String]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TAGS);
    packet.write_i32(unit);
    packet.write_i32(i32::try_from(tags.len()).unwrap_or(i32::MAX));
    for tag in tags {
        packet.write_string(tag)?;
    }
    Packet::seal(packet)
}

/// A unit is on another square without having walked there. The client is told the way it is told of
/// a roller that has carried somebody along, and without one puts them there at once.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn leapt(
    unit: i32,
    roller: Option<ItemId>,
    (from, from_height): (Position, f64),
    (to, to_height): (Position, f64),
) -> Result<Packet, WriteError> {
    /// How the unit gets there: it slides, as opposed to walking or not moving at all.
    const SLIDES: i32 = 2;

    let mut packet = PacketWriter::with_capacity(LEAPT, 48);
    for coordinate in [from.x, from.y, to.x, to.y] {
        packet.write_i32(i32::from(coordinate));
    }
    // No furniture comes along.
    packet.write_i32(0);
    packet.write_i32(roller.map_or(0, ItemId::shown));
    packet.write_i32(SLIDES);
    packet.write_i32(unit);
    packet.write_string(&height::text(from_height))?;
    packet.write_string(&height::text(to_height))?;
    Packet::seal(packet)
}

/// Whether somebody is in a team of a game now, for them alone.
///
/// # Errors
///
/// None that can happen: the packet is of one byte.
pub fn is_playing(is_playing: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(IS_PLAYING, 1);
    packet.write_bool(is_playing);
    Packet::seal(packet)
}

/// How many lives somebody has left in Freeze.
///
/// # Errors
///
/// None that can happen: the packet is of two numbers.
pub fn lives(unit: i32, lives: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LIVES, 8);
    packet.write_i32(unit);
    packet.write_i32(lives);
    Packet::seal(packet)
}

/// A piece slides from one square to another, on a roller or by itself.
///
/// # Errors
///
/// None that can come of a few numbers.
pub fn rolled(
    item: ItemId,
    (from, from_height): (Position, f64),
    (to, to_height): (Position, f64),
    roller: Option<ItemId>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(LEAPT, 56);
    for number in [from.x, from.y, to.x, to.y, 1] {
        packet.write_i32(number.into());
    }
    packet.write_i32(item.shown());
    packet.write_string(&height::text(from_height))?;
    packet.write_string(&height::text(to_height))?;
    packet.write_i32(roller.map_or(-1, ItemId::shown));
    Packet::seal(packet)
}

/// A box waits for somebody, and whoever is to open it with them.
///
/// # Errors
///
/// None: there is nothing in it.
pub fn mystery_waits() -> Result<Packet, WriteError> {
    numbers(MYSTERY_WAITS, &[])
}

/// It does not any more.
///
/// # Errors
///
/// None: there is nothing in it.
pub fn mystery_is_over() -> Result<Packet, WriteError> {
    numbers(MYSTERY_IS_OVER, &[])
}

/// Somebody is told that a cannonball has blown them out of the room, in the words of the client.
///
/// # Errors
///
/// None that can happen: the words are short.
pub fn blown_away() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BUBBLE);
    packet.write_string("cannon.png")?;
    packet.write_i32(2);
    for (key, text) in [
        ("title", "${notification.room.kick.cannonball.title}"),
        ("message", "${notification.room.kick.cannonball.message}"),
    ] {
        packet.write_string(key)?;
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}

/// A packet of nothing but numbers.
pub(super) fn numbers(header: Header, numbers: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, numbers.len() * 4);
    for &number in numbers {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// A unit left the room. The client reads its number as text.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn user_removed(unit: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(USER_REMOVED, 13);
    packet.write_string(&unit.to_string())?;
    Packet::seal(packet)
}

/// A unit says something. The packet says how, but not to whom.
///
/// # Errors
///
/// [`WriteError`] when one of the texts is too long to send.
pub fn line(line: &Line, unit: i32, style: &NameStyle) -> Result<Packet, WriteError> {
    line_in(line, unit, style, Balloon::default())
}

/// How the bubble looks that somebody says something in, where wired has them say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Balloon {
    /// Its width, by the client's number, if it is not for the client to say.
    pub width: Option<u8>,
    /// Whether it does not say who it is.
    pub is_anonymous: bool,
    /// The colour of the mark on it, by the client's number, where wired has said who hears it.
    pub mark: Option<u8>,
}

/// The same, in a bubble that looks like this.
///
/// # Errors
///
/// [`WriteError`] when the line is too long to send.
pub fn line_in(
    line: &Line,
    unit: i32,
    style: &NameStyle,
    balloon: Balloon,
) -> Result<Packet, WriteError> {
    let header = match line.voice {
        Voice::Talk => TALK,
        Voice::Shout => SHOUT,
        Voice::Whisper(_) => WHISPER,
    };
    let mut packet = PacketWriter::with_capacity(header, line.text.len() + 128);
    packet.write_i32(unit);
    packet.write_string(&line.text)?;
    packet.write_i32(line.emotion.number());
    packet.write_i32(line.bubble);
    // How many links there are in it. The client finds them by itself.
    packet.write_i32(0);
    packet.write_string(&line.colour)?;
    // The length as the client counts it, which is not in letters.
    packet.write_i32(length(line.text.encode_utf16().count()));
    prefix(&mut packet, style)?;
    packet.write_string(&style.icon)?;
    packet.write_string(&style.order)?;
    packet.write_i32(balloon.width.map_or(-1, i32::from));
    packet.write_bool(balloon.is_anonymous);
    packet.write_i32(balloon.mark.map_or(-1, i32::from));
    Packet::seal(packet)
}

/// A unit starts typing, or stops.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn typing(unit: i32, is_typing: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(TYPING, 8);
    packet.write_i32(unit);
    packet.write_bool_as_i32(is_typing);
    Packet::seal(packet)
}

/// A unit goes by another name from now on.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn named(user: i32, unit: i32, name: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(NAMED, name.len() + 10);
    packet.write_i32(user);
    packet.write_i32(unit);
    packet.write_string(name)?;
    Packet::seal(packet)
}

/// Why something could not be done with a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotRefusal {
    /// They may not put one here.
    NotWelcome,
    /// There are as many in the room as it holds.
    TooMany,
    /// Something or somebody is on the square already.
    SquareTaken,
    /// It may not go by that name.
    BadName,
}

/// Something could not be done with a bot.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn bot_refused(why: BotRefusal) -> Result<Packet, WriteError> {
    let number = match why {
        BotRefusal::NotWelcome => 1,
        BotRefusal::TooMany => 2,
        BotRefusal::SquareTaken => 3,
        BotRefusal::BadName => 4,
    };
    numbers(BOT_REFUSED, &[number])
}

/// How something about a bot is set, for whoever is about to change it.
///
/// # Errors
///
/// [`WriteError`] when its lines are too long to send.
pub fn bot_setting(bot: &Bot, skill: i32) -> Result<Packet, WriteError> {
    /// What it says.
    const PATTER: i32 = 2;
    const NAME: i32 = 5;
    const MOTTO: i32 = 9;
    /// What the client shows in place of lines, in its own language.
    const NO_LINES: &str = "${bot.skill.chatter.configuration.text.placeholder}";

    let setting = match skill {
        PATTER => {
            let patter = &bot.patter;
            let mut lines: String = patter.lines.iter().flat_map(|l| [l, "\r"]).collect();
            if patter.lines.is_empty() {
                lines.push_str(NO_LINES);
            }
            format!(
                "{lines};#;{};#;{};#;{}",
                patter.is_spoken, patter.every, patter.is_shuffled
            )
        }
        NAME => bot.name.clone(),
        MOTTO => bot.motto.clone(),
        _ => String::new(),
    };
    let mut packet = PacketWriter::with_capacity(BOT_SETTING, setting.len() + 10);
    packet.write_i32(bot.id.in_room());
    packet.write_i32(skill);
    packet.write_string(&setting)?;
    Packet::seal(packet)
}

/// What a bot's menu has in it.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn bot_skills(bot: BotId) -> Result<Packet, WriteError> {
    let skills = BOT_SKILLS_OFFERED
        .into_iter()
        .filter(|skill| !BOT_SKILLS_WITH_DATA.contains(skill));
    let mut packet = PacketWriter::with_capacity(BOT_SKILLS, 64);
    packet.write_i32(bot.in_room());
    packet.write_i32(length(skills.clone().count()));
    for skill in skills {
        packet.write_i32(i32::from(skill));
        packet.write_string("")?;
    }
    Packet::seal(packet)
}

/// Opens the menu of a bot again, which the client closes on a click.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn bot_menu(bot: BotId) -> Result<Packet, WriteError> {
    numbers(BOT_MENU, &[bot.in_room()])
}

/// What has become of somebody's ignoring somebody else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignoring {
    /// They ignore them.
    Begun,
    /// They ignore them, and no longer the one they had ignored for longest: there is a limit.
    BegunInPlaceOfAnother,
    /// They do not ignore them any more.
    Ended,
}

/// Whether the client's user ignores somebody.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn ignoring(user: i32, ignoring: Ignoring) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(IGNORING, 8);
    packet.write_i32(match ignoring {
        Ignoring::Begun => 1,
        Ignoring::BegunInPlaceOfAnother => 2,
        Ignoring::Ended => 3,
    });
    packet.write_i32(user);
    Packet::seal(packet)
}

/// A count as the wire has it. One too large for it is a packet too large to send in any case.
pub(super) fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
