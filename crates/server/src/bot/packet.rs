//! What a client is told about the bots somebody has.

use polaris_game::room::profile::Gender;
use polaris_game::{Bot, BotId};
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

const BOT_REMOVED: Header = Header::new(233);
const BOT_ADDED: Header = Header::new(1352);
const BOTS: Header = Header::new(3086);

/// Every bot somebody has that is in no room.
///
/// # Errors
///
/// [`WriteError`] when a bot has a text too long to send, or there are too many of them.
pub fn inventory(bots: &[&Bot]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOTS);
    packet.write_i32(i32::try_from(bots.len()).unwrap_or(i32::MAX));
    for bot in bots {
        write_bot(&mut packet, bot)?;
    }
    Packet::seal(packet)
}

/// Somebody has one more, which the client opens the inventory for.
///
/// # Errors
///
/// [`WriteError`] when it has a text too long to send.
pub fn added(bot: &Bot) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOT_ADDED);
    write_bot(&mut packet, bot)?;
    packet.write_bool(true);
    Packet::seal(packet)
}

/// Somebody has a bot no longer.
///
/// # Errors
///
/// None that can happen: the packet is of one size.
pub fn removed(bot: BotId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOT_REMOVED);
    packet.write_i32(bot.get());
    Packet::seal(packet)
}

fn write_bot(packet: &mut PacketWriter, bot: &Bot) -> Result<(), WriteError> {
    packet.write_i32(bot.id.get());
    packet.write_string(&bot.name)?;
    packet.write_string(&bot.motto)?;
    packet.write_string(match bot.gender {
        Gender::Male => "m",
        Gender::Female => "f",
    })?;
    packet.write_string(&bot.figure)
}
