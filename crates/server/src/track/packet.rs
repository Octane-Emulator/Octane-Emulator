//! What clients are told of reward tracks.

use std::collections::BTreeMap;

use polaris_game::Goal;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::edit::{Outcome, REWARDS};
use super::{Claim, Journey, Level, Prize, Track, Tracks, Upgrade, nearest};
use crate::furniture::{Article, Catalogue};
use crate::prize;

const UPGRADED: Header = Header::new(2248);
const LIST: Header = Header::new(2327);
const CLAIMED: Header = Header::new(9451);
const MOVED: Header = Header::new(9452);
const RECORDS: Header = Header::new(10100);
const EDITED: Header = Header::new(10105);
const FURNITURE: Header = Header::new(10107);
const TEXTS: Header = Header::new(10109);

/// How far somebody is on nothing yet.
static NOWHERE: Journey = Journey {
    points: 0,
    has_paid: false,
    times: BTreeMap::new(),
    taken: std::collections::BTreeSet::new(),
};

/// The words for all tracks people can see something of. A client has to have them before it draws those.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn texts(tracks: &Tracks, now: i64, grace: i64) -> Result<Packet, WriteError> {
    let open = tracks.open(now, grace);
    let texts: Vec<(&str, &String, &String)> = open
        .flat_map(|track| {
            let texts = track.texts.iter();
            texts.map(|(name, text)| (&*track.id, name, text))
        })
        .collect();
    let mut packet = PacketWriter::with_capacity(TEXTS, 4 + texts.len() * 64);
    packet.write_i32(count(texts.len()));
    for (track, name, text) in texts {
        packet.write_string(&format!("reward_track.{track}.{name}"))?;
        packet.write_string(text)?;
    }
    Packet::seal(packet)
}

/// All tracks somebody can do something on, how far they are, and whether that is because something of it has changed. Those
/// that are over they are only shown when there is something left for them to take.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn list(
    tracks: &Tracks,
    journeys: &super::Journeys,
    catalogue: &Catalogue,
    (now, grace): (i64, i64),
    has_changed: bool,
) -> Result<Packet, WriteError> {
    let open = tracks.open(now, grace);
    let open = open.map(|track| (track, journeys.on(&track.id).unwrap_or(&NOWHERE)));
    let shown: Vec<_> = open
        .filter(|(track, journey)| {
            let can_take = |prize: &Prize| {
                journey.is_within_reach(prize) && !journey.taken.contains(&prize.id)
            };
            track.is_running(now) || track.prizes.iter().any(can_take)
        })
        .collect();
    let mut packet = PacketWriter::with_capacity(LIST, 16 + shown.len() * 1024);
    packet.write_bool(tracks.is_empty());
    packet.write_i32(count(shown.len()));
    for (track, journey) in &shown {
        write(&mut packet, track, journey, catalogue)?;
    }
    packet.write_bool(has_changed);
    let over = shown.iter().filter(|(track, _)| !track.is_running(now));
    let over: Vec<_> = over.collect();
    packet.write_i32(count(over.len()));
    for (track, _) in over {
        packet.write_string(&track.id)?;
        packet.write_i32(whole(track.closes_at(grace)));
    }
    Packet::seal(packet)
}

fn write(
    packet: &mut PacketWriter,
    track: &Track,
    journey: &Journey,
    catalogue: &Catalogue,
) -> Result<(), WriteError> {
    packet.write_string(&track.id)?;
    packet.write_string(&track.theme)?;
    packet.write_i32(journey.points);
    packet.write_bool(track.has_premium);
    if track.has_premium {
        packet.write_f64(track.premium.boost);
        packet.write_i32(track.premium.at_once);
        packet.write_i32(track.premium.diamonds);
        packet.write_i32(track.premium.credits);
    }
    packet.write_bool(journey.has_paid);
    let has_all = |is_premium: bool| {
        let mut prizes = track.prizes.iter().filter(|p| p.is_premium == is_premium);
        prizes.all(|prize| journey.taken.contains(&prize.id))
    };
    packet.write_bool(has_all(false));
    packet.write_bool(!track.has_premium || (has_all(false) && has_all(true)));
    packet.write_i32(count(track.tasks.len()));
    for task in &track.tasks {
        packet.write_string(&task.id)?;
        packet.write_string(&task.action)?;
        packet.write_string(&task.detail)?;
        packet.write_i32(journey.of(&task.id).now);
        packet.write_bool(task.is_premium);
        write_levels(packet, &task.levels);
    }
    packet.write_i32(count(track.prizes.len()));
    for prize in &track.prizes {
        let (picture, extra) = drawn(prize, catalogue);
        packet.write_string(&prize.id)?;
        packet.write_i32(prize.needed);
        packet.write_i16(picture);
        packet.write_string(&prize.reward.kind)?;
        packet.write_string(&extra)?;
        packet.write_i32(prize.reward.amount);
        packet.write_bool(prize.is_premium);
        packet.write_bool(journey.is_within_reach(prize));
        packet.write_bool(journey.taken.contains(&prize.id));
    }
    Ok(())
}

fn write_levels(packet: &mut PacketWriter, levels: &[Level]) {
    packet.write_i32(count(levels.len()));
    for level in levels {
        packet.write_i32(level.needed);
        packet.write_i32(level.points);
        packet.write_bool(level.is_premium);
    }
}

/// What clients draw a prize by. There is no picture of what has a number too large for them.
fn drawn(prize: &Prize, catalogue: &Catalogue) -> (i16, String) {
    let as_written = |picture| (picture, prize.reward.extra.clone());
    let (picture, extra) = match prize.reward.prize() {
        prize::Prize::Furniture(name) => catalogue.called(&name).map_or_else(
            || as_written(prize.picture),
            |piece| {
                let name = &piece.definition.name;
                let extra = format!("{}:{name}", piece.sort.letter());
                (piece.definition.sprite, extra)
            },
        ),
        prize::Prize::Habbicon(number) => as_written(number),
        // The number of it cannot be read.
        prize::Prize::Unreadable if prize.reward.kind.trim().eq_ignore_ascii_case("habbicon") => {
            as_written(0)
        }
        prize::Prize::Bot(bot) => (prize.picture, bot.figure),
        prize::Prize::Pet(pet) => (prize.picture, pet.figure()),
        _ => as_written(prize.picture),
    };
    let picture = i16::try_from(picture).unwrap_or(0).max(0);
    (picture, extra)
}

/// Somebody has done a task this often, and has so many points.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn moved(track: &str, task: &str, times: i32, points: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(MOVED, 64);
    packet.write_string(track)?;
    packet.write_string(task)?;
    packet.write_i32(times);
    packet.write_i32(points);
    Packet::seal(packet)
}

/// Whether somebody gets a prize.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn claimed(track: &str, prize: &str, claim: Claim) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(CLAIMED, 64);
    packet.write_string(track)?;
    packet.write_string(prize)?;
    packet.write_i32(claim.code());
    Packet::seal(packet)
}

/// Whether somebody gets more of a track, and how many points they have on it.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn upgraded(track: &str, upgrade: Upgrade, points: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(UPGRADED, 64);
    packet.write_string(track)?;
    packet.write_i32(upgrade.code());
    packet.write_i32(points);
    Packet::seal(packet)
}

/// Everything there is of all tracks, for whoever looks after them, with how many people have taken each prize.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn records(
    tracks: &[Track],
    taken: &BTreeMap<(String, String), i32>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(RECORDS, 2048 + tracks.len() * 2048);
    packet.write_i32(count(Goal::ALL.len()));
    for goal in Goal::ALL {
        packet.write_string(goal.action())?;
    }
    packet.write_i32(count(REWARDS.len()));
    for reward in REWARDS {
        packet.write_string(reward)?;
    }
    packet.write_i32(count(tracks.len()));
    for track in tracks {
        write_record(&mut packet, track, taken)?;
    }
    Packet::seal(packet)
}

fn write_record(
    packet: &mut PacketWriter,
    track: &Track,
    taken: &BTreeMap<(String, String), i32>,
) -> Result<(), WriteError> {
    packet.write_string(&track.id)?;
    packet.write_string(&track.theme)?;
    packet.write_i32(track.order);
    packet.write_i32(whole(track.starts_at));
    packet.write_i32(whole(track.ends_at));
    packet.write_bool(track.has_premium);
    packet.write_i32(nearest(track.premium.boost * 100.0));
    packet.write_i32(track.premium.at_once);
    packet.write_i32(track.premium.diamonds);
    packet.write_i32(track.premium.credits);
    packet.write_bool(track.is_on);
    packet.write_i32(count(track.tasks.len()));
    for task in &track.tasks {
        packet.write_string(&task.id)?;
        packet.write_string(&task.action)?;
        packet.write_string(&task.detail)?;
        packet.write_bool(task.is_premium);
        packet.write_i32(task.order);
        write_levels(packet, &task.levels);
    }
    packet.write_i32(count(track.prizes.len()));
    for prize in &track.prizes {
        packet.write_string(&prize.id)?;
        packet.write_i32(prize.needed);
        packet.write_i32(prize.picture);
        packet.write_string(&prize.reward.kind)?;
        packet.write_string(&prize.reward.extra)?;
        packet.write_i32(prize.reward.amount);
        packet.write_bool(prize.is_premium);
        packet.write_i32(prize.order);
        let which = (track.id.clone(), prize.id.clone());
        packet.write_i32(taken.get(&which).copied().unwrap_or(0));
    }
    packet.write_i32(count(track.texts.len()));
    for (name, text) in &track.texts {
        packet.write_string(name)?;
        packet.write_string(text)?;
    }
    Ok(())
}

/// What came of changing something.
///
/// # Errors
///
/// [`WriteError`] when a name of it is too long to send.
pub fn edited(outcome: &Outcome) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(EDITED, 128);
    packet.write_bool(outcome.problem.is_none());
    packet.write_string(outcome.problem.as_deref().unwrap_or(""))?;
    packet.write_string(&outcome.what)?;
    packet.write_string(&outcome.track)?;
    packet.write_string(&outcome.id)?;
    Packet::seal(packet)
}

/// The furniture that is called something like this.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn furniture(asked: &str, pieces: &[&Article]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(FURNITURE, 64 + pieces.len() * 48);
    packet.write_string(asked)?;
    packet.write_i32(count(pieces.len()));
    for piece in pieces {
        packet.write_string(&piece.definition.name)?;
        packet.write_i32(piece.definition.sprite);
        packet.write_string(piece.sort.letter())?;
    }
    Packet::seal(packet)
}

fn count(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn whole(number: i64) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}
