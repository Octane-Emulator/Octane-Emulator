//! A packet that is finished and may go to any number of clients.

use core::fmt;
use std::sync::Arc;

use crate::Header;
use crate::writer::{PacketWriter, WriteError};

/// A finished packet, framed and ready to send. Cloning it shares the bytes.
///
/// A room tells everybody in it the same thing twice a second, so what it says is put together once
/// and every connection's queue holds the same bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Packet {
    header: Header,
    frame: Arc<[u8]>,
}

impl Packet {
    /// Seals what a writer holds. Nothing can be added to it afterwards.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when the packet is over the frame ceiling.
    pub fn seal(writer: PacketWriter) -> Result<Self, WriteError> {
        let header = writer.header();
        Ok(Self {
            header,
            frame: writer.finish()?.into(),
        })
    }

    /// Seals what may be longer than other packets, up to `most` bytes: something few people ask for, such as
    /// everything a shop has.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when it is longer than that.
    pub fn seal_long(writer: PacketWriter, most: usize) -> Result<Self, WriteError> {
        let header = writer.header();
        Ok(Self {
            header,
            frame: writer.finish_within(most)?.into(),
        })
    }

    /// Which packet it is.
    #[must_use]
    pub const fn header(&self) -> Header {
        self.header
    }

    /// The whole frame, length prefix included.
    #[must_use]
    pub fn frame(&self) -> &[u8] {
        &self.frame
    }
}

/// The whole frame, as [`Packet::frame`], so that a socket can write it without copying it.
impl AsRef<[u8]> for Packet {
    fn as_ref(&self) -> &[u8] {
        &self.frame
    }
}

impl fmt::Debug for Packet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packet")
            .field("header", &self.header)
            .field("bytes", &self.frame.len())
            .finish()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{Header, Packet, PacketWriter};

    #[test]
    fn it_is_the_whole_frame() {
        let mut writer = PacketWriter::new(Header::new(4));
        writer.write_i32(7);

        let packet = Packet::seal(writer).unwrap();

        assert_eq!(packet.header(), Header::new(4));
        assert_eq!(packet.frame(), [0, 0, 0, 6, 0, 4, 0, 0, 0, 7]);
        assert_eq!(packet.as_ref(), packet.frame());
    }

    #[test]
    fn a_long_one_is_as_long_as_it_may_be() {
        let mut writer = PacketWriter::new(Header::new(4));
        writer.write_raw(&vec![0; crate::MAX_FRAME_LENGTH]);

        assert!(Packet::seal(writer.clone()).is_err());
        assert!(Packet::seal_long(writer.clone(), crate::MAX_FRAME_LENGTH).is_err());
        let packet = Packet::seal_long(writer, crate::MAX_FRAME_LENGTH + 6).unwrap();
        assert_eq!(packet.frame().first_chunk(), Some(&[0, 6, 0x60, 2]));
    }

    #[test]
    fn copies_of_it_share_the_bytes() {
        let packet = Packet::seal(PacketWriter::new(Header::new(1))).unwrap();
        let copy = packet.clone();

        assert_eq!(copy.frame().as_ptr(), packet.frame().as_ptr());
    }
}
