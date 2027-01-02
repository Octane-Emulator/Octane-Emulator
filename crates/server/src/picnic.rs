//! The New Year's picnic show: a minute of fireworks over a room, which its owner or the staff can have played there.
//!
//! What it looks like is for the clients, which all draw the same. The hotel says that it is on, and since when.

use std::time::{Duration, Instant};

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

const ON: Header = Header::new(10_331);

/// What is asked for to end it.
const STOP: &str = "stop";
/// The longest name of a city that is passed on, in bytes.
const LONGEST: usize = 32;
/// How long the longest show is.
const LASTS: Duration = Duration::from_secs(60);

/// A show that is on in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    /// Where it is New Year, or which version of it is played. Nothing is the usual one.
    what: String,
    since: Instant,
}

impl Show {
    /// The show that somebody asks for, or `None` if they want it to end.
    ///
    /// # Errors
    ///
    /// [`Unheard`] when it cannot be the name of one.
    pub fn asked_for(what: &str, now: Instant) -> Result<Option<Self>, Unheard> {
        let what = what.trim().to_lowercase();
        if what.len() > LONGEST || what.chars().any(char::is_control) {
            return Err(Unheard);
        }
        Ok((what != STOP).then_some(Self { what, since: now }))
    }

    /// How long it has been on, or `None` once it is over.
    fn gone_by(&self, now: Instant) -> Option<Duration> {
        let gone_by = now.saturating_duration_since(self.since);
        (gone_by < LASTS).then_some(gone_by)
    }

    /// What somebody is told who comes in now, unless it is over.
    #[must_use]
    pub fn for_latecomers(&self, room: i32, now: Instant) -> Option<Result<Packet, WriteError>> {
        self.gone_by(now)
            .map(|gone_by| tell(room, &self.what, gone_by))
    }
}

/// Nobody can have asked for this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unheard;

/// Has the clients play a show from its beginning, or end the one that is on.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn changed(room: i32, show: Option<&Show>) -> Result<Packet, WriteError> {
    tell(
        room,
        show.map_or(STOP, |show| show.what.as_str()),
        Duration::ZERO,
    )
}

/// In which room, what is on, and for how many milliseconds already.
fn tell(room: i32, what: &str, gone_by: Duration) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ON);
    packet.write_i32(room);
    packet.write_string(what)?;
    packet.write_i32(i32::try_from(gone_by.as_millis()).unwrap_or(i32::MAX));
    Packet::seal(packet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_show_is_over_after_a_minute() {
        let now = Instant::now();
        let show = Show::asked_for(" New York ", now).ok().flatten();
        let after = |seconds| {
            let then = now.checked_add(Duration::from_secs(seconds));
            let show = show.as_ref()?;
            show.for_latecomers(1, then?).and_then(Result::ok)
        };
        assert_eq!(
            after(59),
            tell(1, "new york", Duration::from_secs(59)).ok(),
            "it is still on"
        );
        assert_eq!(after(60), None);
    }

    #[test]
    fn what_cannot_be_a_city_is_not_passed_on() {
        let now = Instant::now();
        assert_eq!(Show::asked_for("STOP", now), Ok(None));
        assert_eq!(Show::asked_for(&"a".repeat(33), now), Err(Unheard));
        assert_eq!(Show::asked_for("a\nb", now), Err(Unheard));
    }
}
