//! What the window for a Link is told.

use polaris_game::ItemId;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Answer, Code, NetworkView, Operation};

const DISSOLVED: Header = Header::new(999);
const SHOWN: Header = Header::new(3405);
const DONE: Header = Header::new(3961);
const LISTED: Header = Header::new(3962);

/// What stands for the number of a network there is none of.
const NONE: i32 = 0;

/// What has become of something somebody wanted with a Link of theirs.
///
/// # Errors
///
/// [`WriteError`] when there is more of it than a packet holds.
pub fn answered(room: i32, link: ItemId, answer: &Answer) -> Result<Packet, WriteError> {
    match answer {
        Answer::Shown {
            network,
            hears_itself,
            networks,
        } => {
            let mut packet = begin(SHOWN, room, link);
            number(&mut packet, *network)?;
            packet.write_bool(*hears_itself);
            views(&mut packet, networks)?;
            Packet::seal(packet)
        }
        Answer::Done {
            what,
            set,
            dissolved,
            networks,
        } => {
            let mut packet = begin(DONE, room, link);
            packet.write_i32(*what as i32);
            packet.write_i32(0);
            packet.write_bool(set.is_some());
            if let Some((network, hears_itself)) = set {
                number(&mut packet, *network)?;
                packet.write_bool(*hears_itself);
            }
            number(&mut packet, *dissolved)?;
            views(&mut packet, networks)?;
            Packet::seal(packet)
        }
        Answer::Refused(what, why) => refused(room, link, *what, *why),
        Answer::Listed(network, links) => {
            let mut packet = begin(LISTED, room, link);
            packet.write_string(&network.to_string())?;
            packet.write_i32(length(links.len()));
            for listed in links {
                packet.write_i32(listed.endpoint.room);
                packet.write_string(&listed.room_name)?;
                packet.write_i32(listed.endpoint.link.get());
                // Whether it is on loan from a builders' club, which the emulator never says.
                packet.write_bool(false);
                packet.write_bool(listed.endpoint.hears_itself);
            }
            Packet::seal(packet)
        }
    }
}

/// Somebody cannot have what they want.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub fn refused(room: i32, link: ItemId, what: Operation, why: Code) -> Result<Packet, WriteError> {
    let mut packet = begin(DONE, room, link);
    packet.write_i32(what as i32);
    packet.write_i32(why as i32);
    packet.write_bool(false);
    number(&mut packet, None)?;
    views(&mut packet, &[])?;
    Packet::seal(packet)
}

/// A network is gone that a Link was on whose window is open.
///
/// # Errors
///
/// None that can happen: the packet is of a few dozen bytes.
pub fn dissolved(room: i32, link: ItemId, network: i32) -> Result<Packet, WriteError> {
    let mut packet = begin(DISSOLVED, room, link);
    packet.write_string(&network.to_string())?;
    Packet::seal(packet)
}

fn begin(header: Header, room: i32, link: ItemId) -> PacketWriter {
    let mut packet = PacketWriter::with_capacity(header, 64);
    packet.write_i32(room);
    packet.write_i32(link.get());
    packet
}

/// The number of a network, which the client has as a text.
fn number(packet: &mut PacketWriter, network: Option<i32>) -> Result<(), WriteError> {
    packet.write_string(&network.unwrap_or(NONE).to_string())
}

fn views(packet: &mut PacketWriter, networks: &[NetworkView]) -> Result<(), WriteError> {
    packet.write_i32(length(networks.len()));
    for view in networks {
        number(packet, Some(view.network.id))?;
        packet.write_string(&view.network.name)?;
        packet.write_i32(length(view.links));
        packet.write_bool(view.is_here);
    }
    Ok(())
}

fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
