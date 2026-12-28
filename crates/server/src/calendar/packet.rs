//! What a client is told of a calendar.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Campaign, Opened, Reward};
use crate::furniture::Catalogue;
use crate::shop::Offer;
use crate::shop::packet::{Counter, write_offer};

const OF_THE_DAY: Header = Header::new(1889);
const BUBBLE: Header = Header::new(1992);
const FOLLOW: Header = Header::new(2023);
const CALENDAR: Header = Header::new(2531);
const DOOR: Header = Header::new(2551);

fn count(of: usize) -> i32 {
    i32::try_from(of).unwrap_or(i32::MAX)
}

/// How somebody looks at what is behind doors: the furniture there is, and how many times as many duckets they get.
#[derive(Debug, Clone, Copy)]
pub struct Eyes<'a> {
    /// The furniture.
    pub catalogue: &'a Catalogue,
    /// How many times as many duckets.
    pub times: f64,
}

/// A calendar, for somebody who has opened these doors.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn calendar(
    campaign: &Campaign,
    opened: &[Opened],
    eyes: Eyes<'_>,
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CALENDAR);
    packet.write_string(&campaign.name)?;
    packet.write_string(&campaign.image)?;
    packet.write_i32(campaign.day(now));
    packet.write_i32(campaign.days);
    packet.write_i32(count(opened.len()));
    for opened in opened {
        packet.write_i32(opened.day);
    }
    let closed = campaign.closed(now, opened);
    packet.write_i32(count(closed.len()));
    for day in closed {
        packet.write_i32(day);
    }
    let mut behind: Vec<(i32, &Reward)> = Vec::new();
    for &door in opened {
        if let Some(reward) = campaign.was_behind(door)
            && behind.iter().all(|(day, _)| *day != door.day)
        {
            behind.push((door.day, reward));
        }
    }
    packet.write_i32(count(behind.len()));
    for (day, reward) in behind {
        packet.write_i32(day);
        write_reward(&mut packet, reward, eyes)?;
    }
    Packet::seal(packet)
}

/// What was behind the door somebody has opened, or that it stays closed.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn door(reward: Option<&Reward>, eyes: Eyes<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DOOR);
    packet.write_bool(reward.is_some());
    if let Some(reward) = reward {
        write_reward(&mut packet, reward, eyes)?;
    } else {
        for _ in 0..4 {
            packet.write_string("")?;
        }
        for _ in 0..4 {
            packet.write_i32(0);
        }
        packet.write_string("")?;
        packet.write_i32(0);
    }
    Packet::seal(packet)
}

fn write_reward(
    packet: &mut PacketWriter,
    reward: &Reward,
    eyes: Eyes<'_>,
) -> Result<(), WriteError> {
    let duckets = reward.duckets_for(eyes.times);
    let furniture = reward.article(eyes.catalogue);
    let furniture = furniture.map(|article| article.definition.name.as_str());
    let mut name = reward
        .name
        .replace("%credits%", &reward.credits.to_string())
        .replace("%pixels%", &duckets.to_string())
        .replace("%points%", &reward.points.to_string())
        .replace("%points_type%", &reward.currency.to_string())
        .replace("%badge%", &reward.badge);
    if let Some(club) = &reward.club {
        name = name
            .replace("%subscription_type%", club)
            .replace("%subscription_days%", &reward.club_days.to_string());
    }
    if let Some(furniture) = furniture {
        name = name.replace("%item%", furniture);
    }
    packet.write_string(&name)?;
    packet.write_string(&reward.image)?;
    packet.write_string(furniture.unwrap_or_default())?;
    packet.write_string(&reward.badge)?;
    packet.write_i32(reward.credits);
    packet.write_i32(duckets);
    packet.write_i32(reward.points);
    packet.write_i32(reward.currency);
    packet.write_string(reward.club.as_deref().unwrap_or_default())?;
    packet.write_i32(reward.club_days);
    Ok(())
}

/// The calendar is to be opened.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn open() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOLLOW);
    packet.write_string("openView/calendar")?;
    Packet::seal(packet)
}

/// A bubble for each thing somebody has got from behind a door.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn bubbles(reward: &Reward, eyes: Eyes<'_>) -> Result<Vec<Packet>, WriteError> {
    let of_money = |kind: &str, amount: i32, currency: i32| {
        (amount > 0).then(|| bubble(kind, amount, Some(("currency", &currency.to_string()))))
    };
    let club = reward.club.as_deref().filter(|club| !club.is_empty());
    let club = club.filter(|_| reward.club_days > 0);
    let furniture = reward.article(eyes.catalogue);
    let furniture = furniture.map(|article| article.definition.name.as_str());
    [
        of_money("credits", reward.credits, -1),
        of_money("pixels", reward.duckets_for(eyes.times), 0),
        of_money("points", reward.points, reward.currency),
        club.map(|club| bubble("club", reward.club_days, Some(("subscription", club)))),
        furniture
            .filter(|name| !name.is_empty())
            .map(|name| bubble("furni", 1, Some(("furni", name)))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn bubble(kind: &str, amount: i32, more: Option<(&str, &str)>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BUBBLE);
    packet.write_string(&format!("calendar.reward.{kind}"))?;
    let amount = amount.to_string();
    let words = [
        Some(("display", "BUBBLE")),
        Some(("amount", &*amount)),
        more,
    ];
    packet.write_i32(count(words.iter().flatten().count()));
    for (name, word) in words.into_iter().flatten() {
        packet.write_string(name)?;
        packet.write_string(word)?;
    }
    Packet::seal(packet)
}

/// The offer of the shop that is held out today, and the page it is on.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub(crate) fn of_the_day(counter: Counter<'_>, offer: &Offer) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OF_THE_DAY);
    packet.write_i32(offer.record.page);
    write_offer(&mut packet, counter, offer)?;
    Packet::seal(packet)
}
