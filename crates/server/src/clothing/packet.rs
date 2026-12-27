//! What clients are told about clothing that is sold.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Cloth, Clothing};
use crate::shop::notice::notice;

const WARDROBE: Header = Header::new(1450);

/// Which clothing somebody may wear that is sold, and which there is.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn wardrobe(clothing: &Clothing, theirs: &[i32]) -> Result<Packet, WriteError> {
    let theirs: Vec<&Cloth> = theirs.iter().filter_map(|&id| clothing.get(id)).collect();
    let mut packet = PacketWriter::new(WARDROBE);
    numbers(&mut packet, theirs.iter().flat_map(|cloth| &cloth.sets));
    count(&mut packet, theirs.len());
    for cloth in theirs {
        packet.write_string(&cloth.name)?;
    }
    count(&mut packet, clothing.iter().len());
    for cloth in clothing.iter() {
        packet.write_string(&cloth.name)?;
        numbers(&mut packet, cloth.sets.iter());
    }
    Packet::seal(packet)
}

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

fn numbers<'a>(packet: &mut PacketWriter, numbers: impl Iterator<Item = &'a i32> + Clone) {
    count(packet, numbers.clone().count());
    for &number in numbers {
        packet.write_i32(number);
    }
}

/// Some clothing is in somebody's wardrobe from now on, or has been before.
///
/// # Errors
///
/// Never.
pub fn redeemed(is_new: bool) -> Result<Packet, WriteError> {
    let name = if is_new {
        "figureset.redeemed.success"
    } else {
        "figureset.already.redeemed"
    };
    notice(name, &[])
}
