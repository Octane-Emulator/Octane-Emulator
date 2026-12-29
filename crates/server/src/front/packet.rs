//! What clients are told of the front of the hotel.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Bonus, Choices, Countdown, News, View, Winner, config};

const LANDING: Header = Header::new(9409);
const GOING_ON: Header = Header::new(1745);
const BEST: Header = Header::new(3005);
const NEWS: Header = Header::new(286);
const BONUS: Header = Header::new(1533);
const BADGE: Header = Header::new(2998);
const NEXT_RARE: Header = Header::new(44);
const SECONDS: Header = Header::new(3926);

fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// What it looks like to somebody who has chosen this, and whether they may change it.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn landing(view: &View, arranges: bool, choices: &Choices) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LANDING);
    packet.write_bool(arranges);
    for picture in &view.scene.pictures {
        packet.write_string(picture)?;
    }
    packet.write_i32(count(view.slots.len()));
    for slot in &view.slots {
        packet.write_i32(slot.id);
        packet.write_bool(slot.is_on);
        for text in [
            &slot.kind,
            &slot.title,
            &slot.text,
            &slot.picture,
            &slot.button,
            &slot.link,
        ] {
            packet.write_string(text)?;
        }
        packet.write_i32(slot.progress);
        packet.write_string(&slot.progress_text)?;
        match choices.get(&slot.id) {
            Some(&option) => packet.write_string(&config::chosen(slot, option).config)?,
            None => packet.write_string(&slot.config)?,
        }
    }
    let scene = &view.scene;
    packet.write_bool(scene.shows_people);
    packet.write_string(scene.fame.name())?;
    packet.write_i32(scene.currency);
    packet.write_i32(count(scene.people.len()));
    for face in &scene.people {
        packet.write_i32(face.id);
        packet.write_string(&face.name)?;
        packet.write_string(&face.figure)?;
        packet.write_string(&face.gender)?;
    }
    for place in scene.places {
        packet.write_i32(place);
    }
    packet.write_bool(scene.is_under_bar);
    packet.write_bool(scene.is_festive);
    Packet::seal(packet)
}

/// What goes on now by what a client has asked.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn going_on(schedule: &str, code: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(GOING_ON);
    packet.write_string(schedule)?;
    packet.write_string(code)?;
    Packet::seal(packet)
}

/// Who has done best at something.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn best(goal: &str, winners: &[Winner]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BEST);
    packet.write_string(goal)?;
    packet.write_i32(count(winners.len()));
    for winner in winners {
        packet.write_i32(winner.id);
        packet.write_string(&winner.name)?;
        packet.write_string(&winner.figure)?;
        packet.write_i32(winner.rank);
        packet.write_i32(winner.points);
    }
    Packet::seal(packet)
}

/// The news.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn news(news: &[News]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NEWS);
    packet.write_i32(count(news.len()));
    for one in news {
        packet.write_i32(one.id);
        packet.write_string(&one.title)?;
        packet.write_string(&one.text)?;
        packet.write_string(&one.button)?;
        packet.write_i32(i32::from(one.is_inside));
        packet.write_string(&one.link)?;
        packet.write_string(&one.picture)?;
    }
    Packet::seal(packet)
}

/// What somebody who has this much of it still lacks for what they get for spending enough.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn bonus(bonus: &Bonus, has: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BONUS);
    packet.write_string(&bonus.name)?;
    packet.write_i32(bonus.id);
    packet.write_i32(bonus.costs);
    packet.write_i32(bonus.costs.saturating_sub(has).max(0));
    Packet::seal(packet)
}

/// How a badge stands that somebody can ask for: whether they have it already, or, to a client that asks it the old way, which
/// it is and whether anybody gets it.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn badge(name: &str, is_it: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BADGE);
    packet.write_string(name)?;
    packet.write_bool(is_it);
    Packet::seal(packet)
}

/// How long it is until the next rare thing, and where it is once it is there.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn next_rare(countdown: &Countdown, now: i64) -> Result<Packet, WriteError> {
    let left = i64::from(countdown.at).saturating_sub(now).max(-1);
    let is_there = left <= 0;
    let mut packet = PacketWriter::new(NEXT_RARE);
    packet.write_i32(i32::try_from(left).unwrap_or(i32::MAX));
    packet.write_i32(if is_there { countdown.page } else { -1 });
    packet.write_i32(if is_there { countdown.item } else { -1 });
    packet.write_string(if is_there { &countdown.name } else { "" })?;
    Packet::seal(packet)
}

/// How many seconds there are until then.
///
/// # Errors
///
/// [`WriteError`] when it does not fit in a packet.
pub fn seconds_until(when: &str, seconds: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SECONDS);
    packet.write_string(when)?;
    packet.write_i32(seconds);
    Packet::seal(packet)
}
