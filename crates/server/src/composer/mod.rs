//! People making songs of their own.
//!
//! Somebody pays for an empty song and gets a disc with it, which goes into a jukebox like any other. What is on it is
//! theirs to change for as long as it is theirs.

pub mod packet;
pub mod records;
mod table;

use crate::house::Settings;
use crate::navigator::trimmed;
use crate::purse::{Booking, Currency};

/// What is on a song nobody has worked on yet.
pub(crate) const EMPTY: &str = "1:0,1:2:0,1:3:0,1:4:0,1:";
/// For how many seconds that lasts.
pub(crate) const EMPTY_LASTS: i32 = 2;
/// How much of it there may be.
const LONGEST: usize = 12_288;
/// How many sounds there may be at once.
const MOST_CHANNELS: i32 = 4;
/// How many sounds there are. The one of number 0 is silence.
const MOST_SOUNDS: i32 = 648;
/// How long it may last, in steps of two seconds.
const MOST_STEPS: i32 = 300;
const SECONDS_IN_A_STEP: i32 = 2;
const LONGEST_NAME: usize = 64;

/// What is settled about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComposerCare {
    /// Whether anybody can make songs at all.
    pub is_on: bool,
    /// How many each may have.
    pub most: i32,
    /// What one is paid with.
    pub currency: Currency,
    /// How much of it one costs.
    pub costs: i32,
    /// The piece of furniture it comes on, or 0 for the first there is.
    pub disc: i32,
}

impl ComposerCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        Self {
            is_on: settings.flag("trax.editor.enabled", true),
            most: settings.number("trax.editor.max_songs", 5),
            currency: Currency::new(settings.number("trax.editor.song.cost.currency", 5)),
            costs: settings.number("trax.editor.song.cost.amount", 25),
            disc: settings.number("trax.editor.disk.base_item", 0),
        }
    }

    /// What somebody pays for one, if it costs anything.
    #[must_use]
    pub fn price(&self, user: i32) -> Option<Booking> {
        let reason = if self.currency == Currency::CREDITS {
            "economy.api.credits"
        } else {
            "economy.api.currency"
        };
        let costs = self.costs.saturating_neg();
        (self.costs > 0).then(|| Booking::grant(user, self.currency, costs, reason))
    }
}

/// Why something does not come of it, by the numbers clients know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Nobody makes songs here.
    Off = 1,
    /// They have as many as they may have.
    Enough = 2,
    /// They cannot pay for it.
    TooPoor = 3,
    /// It is no name or no song.
    Invalid = 4,
    /// It is not theirs.
    NotTheirs = 5,
}

/// What a song is to be called, once `censor` has been over it. `None` is nothing it can be called.
pub fn name_of(asked: &str, censor: impl FnOnce(&str) -> String) -> Option<String> {
    let asked = asked.replace(|sign: char| sign.is_ascii_control(), " ");
    let name = censor(trimmed(&asked));
    let is_one = !name.is_empty() && name.encode_utf16().count() <= LONGEST_NAME;
    is_one.then_some(name)
}

/// For how many seconds a song lasts, or `None` if it is none.
#[must_use]
pub fn lasts(notes: &str) -> Option<i32> {
    if notes.is_empty() || notes.encode_utf16().count() > LONGEST {
        return None;
    }
    // There may be nothing after the last colon.
    let notes = notes.strip_suffix(':').unwrap_or(notes);
    let mut parts = notes.split(':');
    let mut longest = 0;
    for channel in 1_i32.. {
        let Some(number) = parts.next() else {
            break;
        };
        if channel > MOST_CHANNELS || number != channel.to_string() {
            return None;
        }
        longest = longest.max(steps(parts.next()?)?);
    }
    (longest > 0).then(|| longest.saturating_mul(SECONDS_IN_A_STEP))
}

/// How many steps there are in one channel, each sound of which lasts for some.
fn steps(channel: &str) -> Option<i32> {
    let mut steps = 0_i32;
    for sound in channel.split(';') {
        let (sound, length) = sound.split_once(',')?;
        let (sound, length) = (small(sound)?, small(length)?);
        steps = steps.checked_add(length)?;
        if sound > MOST_SOUNDS || length < 1 || steps > MOST_STEPS {
            return None;
        }
    }
    Some(steps)
}

/// A number of up to four digits.
fn small(text: &str) -> Option<i32> {
    let is_one = (1..=4).contains(&text.len()) && text.bytes().all(|digit| digit.is_ascii_digit());
    is_one.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_lasts_as_long_as_its_longest_channel() {
        for (notes, right) in [
            (EMPTY, Some(EMPTY_LASTS)),
            ("1:5,2;0,3:2:7,1", Some(10)),
            ("1:0,300:", Some(600)),
            ("1:0,301:", None),
            ("2:0,1:", None),
            ("1:0,1::", None),
            ("1:", None),
            ("", None),
        ] {
            assert_eq!(lasts(notes), right, "{notes}");
        }
    }
}
