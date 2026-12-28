//! Pads of the soundboard, which everybody in the room hears.

use super::Room;
use super::packet;
use super::visitor::{Client, VisitId};

/// A pad that somebody has pressed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pad {
    /// Which pad.
    pub id: i32,
    /// What is on it.
    pub name: String,
    /// What the client knows the sound by, or nothing.
    pub classname: String,
    /// Where the sound is, or nothing.
    pub url: String,
}

impl<C: Client> Room<C> {
    /// Has everybody hear a pad that somebody has pressed.
    pub(super) fn play_pad(&mut self, visit: VisitId, pad: &Pad) {
        let Some(who) = self.visitors.iter().find(|v| v.visit == visit) else {
            return;
        };
        let (user, name) = (who.profile.id, &who.profile.name);
        self.tell(packet::pad_pressed(pad, user, who.unit.id(), name));
    }
}
