//! What a client is told about friends.

use polaris_game::room::profile::Gender;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Asker, Friend, Heading, Obstacle, Person, count};

const ASKERS: Header = Header::new(280);
const OBSTACLE: Header = Header::new(892);
const OBSTACLES: Header = Header::new(896);
const FOUND: Header = Header::new(973);
const LIMITS: Header = Header::new(1605);
const ASKS: Header = Header::new(2219);
const CHANGED: Header = Header::new(2800);
const ACTIVITY: Header = Header::new(3082);
const CANNOT_FOLLOW: Header = Header::new(3048);
const FRIENDS: Header = Header::new(3130);

/// How many friends are told of at once.
const IN_ONE_PACKET: usize = 750;
/// What is said to be the normal limit of somebody without one.
const NO_LIMIT_SHOWN_AS: i32 = 1337;

/// A friend, and what is to be seen of where they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<'a> {
    /// Who.
    pub friend: &'a Friend,
    /// Whether they are in the hotel, as far as they let that be known.
    pub is_in: bool,
    /// Whether they are in a room.
    pub is_in_room: bool,
}

/// What has become of friends somebody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    /// Something about them is different, or may be.
    Changed,
    /// They are new.
    Added,
}

/// Why somebody cannot be followed, as the client numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Lost {
    /// They are no friend.
    NoFriend = 0,
    /// They are not in the hotel, or do not want it known.
    Away = 1,
    /// They are in no room.
    NowhereYet = 2,
    /// They do not want to be followed.
    Unwilling = 3,
}

/// How many friends somebody may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// They.
    pub own: i32,
    /// Everybody.
    pub normal: i32,
    /// Those in the club.
    pub in_club: i32,
}

/// How many friends somebody may have, or `None` for any number, and the headings they keep them under.
///
/// # Errors
///
/// [`WriteError`] when a heading is too long to send.
pub fn limits(limits: Option<Limits>, headings: &[Heading]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LIMITS);
    let limits = limits.unwrap_or(Limits {
        own: i32::MAX,
        normal: NO_LIMIT_SHOWN_AS,
        in_club: i32::MAX,
    });
    packet.write_i32(limits.own);
    packet.write_i32(limits.normal);
    packet.write_i32(limits.in_club);
    write_headings(&mut packet, headings)?;
    Packet::seal(packet)
}

/// Every friend somebody has, in as many packets as it takes, and at least one.
#[must_use]
pub fn friends(friends: &[Shown<'_>]) -> Vec<Result<Packet, WriteError>> {
    let parts = friends.len().div_ceil(IN_ONE_PACKET);
    let mut chunks: Vec<&[Shown<'_>]> = friends.chunks(IN_ONE_PACKET).collect();
    if chunks.is_empty() {
        chunks.push(&[]);
    }
    let part = |(number, friends): (usize, &[Shown<'_>])| {
        let mut packet = PacketWriter::new(FRIENDS);
        packet.write_i32(count(parts));
        packet.write_i32(count(number));
        packet.write_i32(count(friends.len()));
        for friend in friends {
            write_friend(&mut packet, *friend)?;
        }
        Packet::seal(packet)
    };
    chunks.into_iter().enumerate().map(part).collect()
}

/// A friend has an event on, which is called this.
///
/// # Errors
///
/// [`WriteError`] when that is too long to send.
pub fn hosts(friend: i32, event: &str) -> Result<Packet, WriteError> {
    does(friend, 0, event)
}

/// A friend has got to a level of an achievement, which this is the badge for.
///
/// # Errors
///
/// [`WriteError`] when the code of that is too long to send.
pub fn achieved(friend: i32, badge: &str) -> Result<Packet, WriteError> {
    does(friend, 1, badge)
}

/// A friend has completed a quest, which goes by the names of its campaign and its own with a dot between.
///
/// # Errors
///
/// [`WriteError`] when those are too long to send.
pub fn completed_quest(friend: i32, quest: &str) -> Result<Packet, WriteError> {
    does(friend, 2, quest)
}

fn does(friend: i32, kind: i32, what: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ACTIVITY);
    packet.write_string(&friend.to_string())?;
    packet.write_i32(kind);
    packet.write_string(what)?;
    Packet::seal(packet)
}

/// Something has become of these friends, or of the headings they are under.
///
/// # Errors
///
/// [`WriteError`] when there is more than fits in a packet.
pub fn changed(
    headings: &[Heading],
    news: News,
    friends: &[Shown<'_>],
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    write_headings(&mut packet, headings)?;
    packet.write_i32(count(friends.len()));
    for friend in friends {
        packet.write_i32(match news {
            News::Changed => 0,
            News::Added => 1,
        });
        write_friend(&mut packet, *friend)?;
    }
    Packet::seal(packet)
}

/// These are friends no longer.
///
/// # Errors
///
/// None that can happen: there are not that many at once.
pub fn removed(users: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CHANGED);
    packet.write_i32(0);
    packet.write_i32(count(users.len()));
    for &user in users {
        packet.write_i32(-1);
        packet.write_i32(user);
    }
    Packet::seal(packet)
}

/// Somebody would like to be a friend.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn asks(user: i32, name: &str, figure: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ASKS);
    packet.write_i32(user);
    packet.write_string(name)?;
    packet.write_string(figure)?;
    Packet::seal(packet)
}

/// Everybody who would like to be a friend.
///
/// # Errors
///
/// [`WriteError`] when there are more than fit in a packet.
pub fn askers(askers: &[Asker]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ASKERS);
    // How many there are, and how many of them follow.
    packet.write_i32(count(askers.len()));
    packet.write_i32(count(askers.len()));
    for asker in askers {
        packet.write_i32(asker.id);
        packet.write_string(&asker.name)?;
        packet.write_string(&asker.figure)?;
    }
    Packet::seal(packet)
}

/// Why somebody does not become a friend.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn obstacle(why: Obstacle) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OBSTACLE);
    packet.write_i32(0);
    packet.write_i32(why as i32);
    Packet::seal(packet)
}

/// Why these have not become friends.
///
/// # Errors
///
/// None that can happen: there are not that many at once.
pub fn obstacles(obstacles: &[(i32, Obstacle)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OBSTACLES);
    packet.write_i32(count(obstacles.len()));
    for &(user, why) in obstacles {
        packet.write_i32(user);
        packet.write_i32(why as i32);
    }
    Packet::seal(packet)
}

/// Why somebody cannot be followed.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn cannot_follow(why: Lost) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CANNOT_FOLLOW);
    packet.write_i32(why as i32);
    Packet::seal(packet)
}

/// Who has been found: the friends among them, and everybody else, each with whether they are to be seen
/// in the hotel. Those with the shortest names come first.
///
/// # Errors
///
/// [`WriteError`] when there are more than fit in a packet.
pub fn found(friends: &[Shown<'_>], others: &[(&Person, bool)]) -> Result<Packet, WriteError> {
    let mut friends = friends.to_vec();
    friends.sort_by_cached_key(|shown| order(&shown.friend.name));
    let mut others = others.to_vec();
    others.retain(|(other, _)| friends.iter().all(|shown| shown.friend.name != other.name));
    others.sort_by_cached_key(|(other, _)| order(&other.name));

    let mut packet = PacketWriter::new(FOUND);
    packet.write_i32(count(friends.len()));
    for Shown { friend, is_in, .. } in friends {
        packet.write_i32(friend.id);
        packet.write_string(&friend.name)?;
        packet.write_string(&friend.motto)?;
        packet.write_bool(is_in);
        // Whether they can be followed. The staff are nowhere.
        packet.write_bool(is_in && friend.id > 0);
        packet.write_string("")?;
        packet.write_i32(match friend.gender {
            Gender::Male => 1,
            Gender::Female => 2,
        });
        packet.write_string(&friend.figure)?;
        packet.write_string("")?;
    }
    packet.write_i32(count(others.len()));
    for (other, is_in) in others {
        packet.write_i32(other.id);
        packet.write_string(&other.name)?;
        // The emulator does not look up their motto, nor which of the two they are.
        packet.write_string("")?;
        packet.write_bool(is_in);
        packet.write_bool(false);
        packet.write_string("")?;
        packet.write_i32(1);
        packet.write_string(if is_in { &other.figure } else { "" })?;
        packet.write_string("")?;
    }
    Packet::seal(packet)
}

/// Where a name comes among those that were found.
fn order(name: &str) -> (usize, String) {
    let folded = name.chars().flat_map(char::to_uppercase);
    (
        name.encode_utf16().count(),
        folded.flat_map(char::to_lowercase).collect(),
    )
}

fn write_headings(packet: &mut PacketWriter, headings: &[Heading]) -> Result<(), WriteError> {
    packet.write_i32(count(headings.len()));
    for heading in headings {
        packet.write_i32(heading.id);
        packet.write_string(&heading.name)?;
    }
    Ok(())
}

fn write_friend(packet: &mut PacketWriter, shown: Shown<'_>) -> Result<(), WriteError> {
    let friend = shown.friend;
    packet.write_i32(friend.id);
    packet.write_string(&friend.name)?;
    packet.write_i32(match friend.gender {
        Gender::Male => 0,
        Gender::Female => 1,
    });
    packet.write_bool(shown.is_in);
    packet.write_bool(shown.is_in && shown.is_in_room);
    packet.write_string(&friend.figure)?;
    packet.write_i32(friend.heading);
    packet.write_string(&friend.motto)?;
    // When they were last here, and what they are called elsewhere.
    packet.write_string("")?;
    packet.write_string("")?;
    // They can be written to while they are away.
    packet.write_bool(true);
    packet.write_bool(false);
    packet.write_bool(false);
    packet.write_i16(i16::try_from(friend.relation).unwrap_or_default());
    Ok(())
}
