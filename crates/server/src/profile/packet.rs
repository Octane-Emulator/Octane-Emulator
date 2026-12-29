//! What clients are told of somebody.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Bond, Portrait, ProfileCare, Seen, level};
use crate::date::DateFormat;
use crate::guild::badge::{PartKind, Parts};
use crate::guild::packet::entry;

const PORTRAIT: Header = Header::new(3898);
const BONDS: Header = Header::new(2016);
const BLOCKED: Header = Header::new(2649);
const BLOCKING: Header = Header::new(366);

/// What is sent in place of something that is hidden.
const HIDDEN: i32 = -1;

/// Whoever looks at somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewer {
    /// Whether they look at themselves.
    pub is_self: bool,
    /// Whether they are a friend.
    pub is_friend: bool,
    /// Whether they see what is hidden.
    pub sees_all: bool,
}

fn count(of: usize) -> i32 {
    i32::try_from(of).unwrap_or(i32::MAX)
}

/// Everything there is to say about somebody, at this moment and as the clocks there have it.
///
/// # Errors
///
/// [`WriteError`] when it has a text too long to send.
pub fn portrait(
    who: &Portrait,
    viewer: Viewer,
    care: ProfileCare,
    parts: &Parts,
    (now, timezone): (i64, &str),
) -> Result<Packet, WriteError> {
    let is_open = !who.is_hidden || viewer.is_self || viewer.sees_all;
    let unless_hidden = |number: i32| if is_open { number } else { HIDDEN };
    let mut packet = PacketWriter::new(PORTRAIT);
    packet.write_i32(who.id);
    packet.write_string(&who.name)?;
    packet.write_string(&who.figure)?;
    packet.write_string(&who.motto)?;
    packet.write_string(&DateFormat::new("dd-MM-yyyy").write(who.joined, timezone))?;
    packet.write_i32(who.score);
    packet.write_i32(unless_hidden(who.friends));
    packet.write_bool(viewer.is_friend);
    packet.write_bool(who.is_asked);
    packet.write_bool(who.seen == Seen::Here);
    let guilds = if is_open { who.guilds.as_slice() } else { &[] };
    packet.write_i32(count(guilds.len()));
    for guild in guilds {
        let is_shown = who.shown_guild == Some(guild.id);
        // Here the emulator looks for both among the colours of symbols.
        entry(&mut packet, guild, is_shown, parts, PartKind::SymbolColour)?;
    }
    let ago = now.saturating_sub(who.last_here);
    packet.write_i32(unless_hidden(i32::try_from(ago).unwrap_or(i32::MAX)));
    packet.write_bool(true);
    let backdrop = who.setting.backdrop;
    for part in [
        backdrop.background,
        backdrop.stand,
        backdrop.overlay,
        backdrop.card,
    ] {
        packet.write_i32(part);
    }
    let style = &who.name_style;
    for text in [
        &style.icon,
        &style.prefix,
        &style.prefix_colour,
        &style.prefix_icon,
        &style.prefix_effect,
        &style.prefix_font,
        &style.order,
    ] {
        packet.write_string(text)?;
    }
    packet.write_i32(who.badges);
    packet.write_i32(match who.seen {
        Seen::Here => 1,
        Seen::Hidden if viewer.is_self => 2,
        Seen::Away | Seen::Hidden => 0,
    });
    let (level, next) = level(who.score);
    packet.write_i32(level);
    packet.write_i32(next);
    packet.write_bool(who.is_hidden);
    let if_on = |is_on: bool, number: i32| if is_on { number } else { 0 };
    packet.write_i32(backdrop.border);
    packet.write_i32(if_on(care.has_banners, who.setting.flourish.banner));
    packet.write_i32(if_on(care.has_colours, who.setting.flourish.accent));
    let [banner, background] = &who.pictures;
    packet.write_string(if care.has_banners && care.has_pictures {
        banner
    } else {
        ""
    })?;
    packet.write_string(if care.has_pictures { background } else { "" })?;
    packet.write_string(&who.mixture)?;
    packet.write_i32(care.parts());
    let pose = who.setting.pose;
    packet.write_i32(pose.direction);
    packet.write_i32(pose.offset_x);
    packet.write_i32(pose.offset_y);
    Packet::seal(packet)
}

/// Whom somebody has a feeling for: how many, and one of them. `pick` says which, of so many.
///
/// # Errors
///
/// [`WriteError`] when it has a text too long to send.
pub fn bonds(
    user: i32,
    bonds: &[Bond],
    pick: impl Fn(usize) -> usize,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BONDS);
    packet.write_i32(user);
    let felt = [1, 2, 3].map(|relation| {
        let felt = bonds.iter().filter(|bond| bond.relation == relation);
        felt.collect::<Vec<_>>()
    });
    packet.write_i32(count(felt.iter().filter(|felt| !felt.is_empty()).count()));
    for felt in felt {
        let Some(one) = felt.get(pick(felt.len())).or_else(|| felt.first()) else {
            continue;
        };
        packet.write_i32(one.relation);
        packet.write_i32(count(felt.len()));
        packet.write_i32(one.friend);
        packet.write_string(&one.name)?;
        packet.write_string(&one.figure)?;
    }
    Packet::seal(packet)
}

/// Whom somebody has blocked.
///
/// # Errors
///
/// [`WriteError`] when there are too many of them to send.
pub fn blocked(users: &[i32]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BLOCKED);
    packet.write_i32(count(users.len()));
    for &user in users {
        packet.write_i32(user);
    }
    Packet::seal(packet)
}

/// Somebody is blocked from now on, or no longer.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn blocking(user: i32, is_blocked: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BLOCKING);
    packet.write_i32(is_blocked.into());
    packet.write_i32(user);
    Packet::seal(packet)
}
