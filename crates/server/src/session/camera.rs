//! What a client asks about the camera.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::camera::{LARGEST_PHOTO, LARGEST_THUMBNAIL, Purpose};

const PRICES: Header = Header::new(796);
const THUMBNAIL: Header = Header::new(1982);
const PUBLISH: Header = Header::new(2068);
const BUY: Header = Header::new(2408);
const PHOTO: Header = Header::new(3226);
const ENTER: Header = Header::new(3959);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        BUY => Some(Duration::from_millis(250)),
        ENTER => Some(Duration::from_secs(2)),
        _ => None,
    }
}

/// Something a client asks about the camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraRequest {
    /// It wants to know what photos cost.
    Prices,
    /// Somebody takes a photo, or the picture of a room for the navigator. This is what is on it, or what there is to
    /// see. `None` is nothing that makes sense.
    Take(Purpose, Option<Vec<u8>>),
    /// Somebody buys the photo they have taken.
    Buy,
    /// Somebody wants everybody to see it.
    Publish,
    /// Somebody wants to win something with it.
    Enter,
}

/// As many bytes as it says there are, if there are, and if these are not too many.
fn sent(body: &mut PacketReader<'_>, most: usize) -> Option<Vec<u8>> {
    let count = usize::try_from(body.read_i32().ok()?).ok()?;
    if !(1..=most).contains(&count) {
        return None;
    }
    body.read_bytes(count).ok().map(<[u8]>::to_vec)
}

impl CameraRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PRICES => Self::Prices,
            PHOTO => Self::Take(Purpose::Photo, sent(body, LARGEST_PHOTO)),
            THUMBNAIL => Self::Take(Purpose::Thumbnail, sent(body, LARGEST_THUMBNAIL)),
            BUY => {
                body.read_string()?;
                Self::Buy
            }
            PUBLISH => Self::Publish,
            ENTER => Self::Enter,
            _ => return Ok(None),
        }))
    }
}
