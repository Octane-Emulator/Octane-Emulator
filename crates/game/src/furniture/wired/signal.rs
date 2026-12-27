//! Boxes that have others go off through antennas.

use super::source::{FurniSource, Picks, UserSource};
use crate::furniture::ItemId;

/// A signal that an effect sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signal {
    /// The antennas it goes to: those that were picked, or the one that set the trigger off.
    pub antennas: Picks,
    /// The furniture that goes along.
    pub furni: Picks,
    /// The people that go along.
    pub users: UserSource,
    /// Whether there is a signal for each piece of furniture.
    pub for_each_piece: bool,
    /// Whether there is one for each of the people.
    pub for_each_person: bool,
    /// The number of a channel, which older clients had and nothing goes by any more.
    pub channel: i32,
}

impl Default for Signal {
    fn default() -> Self {
        Self {
            antennas: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            furni: Picks::default(),
            users: UserSource::Trigger,
            for_each_piece: false,
            for_each_person: false,
            channel: 0,
        }
    }
}

/// What a trigger that waits for signals listens to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    /// The antennas.
    pub antennas: Picks,
    /// The antenna it listens to when it has no others.
    pub channel: i32,
}

impl Default for Listening {
    fn default() -> Self {
        Self {
            antennas: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            channel: 0,
        }
    }
}

impl Listening {
    /// Whether an effect sends to where it listens.
    pub(super) fn hears(&self, signal: &Signal) -> bool {
        let sent = &signal.antennas.items;
        if self.antennas.source == FurniSource::Picked && !self.antennas.items.is_empty() {
            return self.antennas.items.iter().any(|id| sent.contains(id));
        }
        self.channel > 0 && sent.contains(&ItemId::new(self.channel))
    }

    /// Does without an antenna that has left the room.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.antennas.items.retain(|item| *item != id);
        if self.antennas.source == FurniSource::Picked {
            self.channel = self.antennas.items.first().map_or(0, |id| id.get());
        } else if self.channel == id.get() {
            self.channel = 0;
        }
    }
}
