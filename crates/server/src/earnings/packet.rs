//! What a client is told of what somebody has earned.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Category, Claimed, Entry, Reward, Status};

const NEWS: Header = Header::new(1753);
const WINDOW: Header = Header::new(9407);
const CLAIMED: Header = Header::new(9408);

fn count(of: usize) -> i32 {
    i32::try_from(of).unwrap_or(i32::MAX)
}

/// The rows of the window.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn window(entries: &[Entry]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WINDOW);
    packet.write_i32(count(entries.len()));
    for entry in entries {
        write_entry(&mut packet, entry)?;
    }
    Packet::seal(packet)
}

/// What has come of collecting these.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn claimed(claimed: &[Claimed]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CLAIMED);
    packet.write_i32(count(claimed.len()));
    for claimed in claimed {
        packet.write_string(claimed.category.map_or("", Category::key))?;
        packet.write_string(match claimed.status {
            Status::Success => "success",
            Status::Disabled => "disabled",
            Status::Unknown => "unknown_category",
            Status::AlreadyClaimed => "already_claimed",
            Status::NoReward => "no_reward",
            Status::Error => "error",
        })?;
        packet.write_bool(claimed.status == Status::Success);
        packet.write_bool(claimed.entry.is_some());
        if let Some(entry) = &claimed.entry {
            write_entry(&mut packet, entry)?;
        }
    }
    Packet::seal(packet)
}

/// There is something new to collect in a row.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn news(category: Category) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NEWS);
    packet.write_u8(category.number());
    Packet::seal(packet)
}

fn write_entry(packet: &mut PacketWriter, entry: &Entry) -> Result<(), WriteError> {
    packet.write_string(entry.category.key())?;
    packet.write_bool(entry.is_on);
    packet.write_bool(entry.is_open);
    packet.write_i32(entry.next);
    packet.write_i32(count(entry.rewards.len()));
    for reward in &entry.rewards {
        let (kind, amount, currency, what) = match reward {
            Reward::Credits(amount) => ("credits", *amount, 0, String::new()),
            Reward::Duckets(amount) => ("pixels", *amount, 0, String::new()),
            Reward::Points(amount, currency) => ("points", *amount, *currency, String::new()),
            Reward::Badge(badge) => ("badge", 1, 0, badge.clone()),
            Reward::Pieces(amount, piece) => ("item", *amount, 0, piece.to_string()),
            Reward::Days(days) => ("hc_days", *days, 0, String::new()),
        };
        packet.write_string(kind)?;
        packet.write_i32(amount);
        packet.write_i32(currency);
        packet.write_string(&what)?;
    }
    Ok(())
}
