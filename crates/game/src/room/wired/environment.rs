//! What clients have to know of the wired of a room before anybody does anything.
//!
//! Which clicks they have to tell the hotel of, and with which achievements people can get further here. They are told when
//! they come in, and again whenever that changes.

use std::collections::BTreeSet;
use std::sync::Arc;

use octane_protocol::{Packet, WriteError};

use super::event::Cause;
use super::packet;
use crate::furniture::wired::{Deed, Extra, Setup};
use crate::room::Room;
use crate::room::syllabus::Syllabus;
use crate::room::visitor::Client;

/// All there is to tell.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Environment {
    /// Whether clicking somebody may set something off. The client does not open its own menu at once then.
    pub(super) hears_clicks_on_people: bool,
    /// The achievements people can get further with, each once.
    pub(super) achievements: Vec<String>,
    /// What people can do in windows that wired opens which a trigger waits for.
    pub(super) inputs: Vec<String>,
    /// Whether wired opens windows here at all.
    pub(super) has_windows: bool,
    /// Whether wired has something in the menus of furniture.
    pub(super) has_menus: bool,
}

impl<C: Client> Room<C> {
    /// The achievements that the extras of the room name.
    pub(super) fn named_achievements(&self) -> impl Iterator<Item = &str> {
        let setups = self.wired.boxes.values().map(|placed| &*placed.setup);
        let named = setups.filter_map(|setup| match setup {
            Setup::Extra(Extra::Achievements(names)) => Some(names),
            _ => None,
        });
        named.flatten().map(String::as_str)
    }

    /// Goes by other achievements, quests and tasks than before. Whoever is here hears of the achievements.
    pub(super) fn learn(&mut self, achievements: Arc<BTreeSet<String>>, syllabus: Arc<Syllabus>) {
        self.settings.wired.achievements = achievements;
        self.settings.wired.syllabus = syllabus;
        self.wired.settings = self.wired.settings.wrapping_add(1);
    }

    fn environment(&self) -> Environment {
        let setups = self.wired.boxes.values().map(|placed| &*placed.setup);
        let given = setups.filter_map(|setup| match setup {
            Setup::Effect(effect) => match &effect.deed {
                Deed::Progress(progress) => progress.given_name(),
                _ => None,
            },
            _ => None,
        });
        // What an extra names only counts if the hotel lets wired do something with it.
        let allowed = &self.settings.wired.achievements;
        let named = self.named_achievements();
        let named = named.filter(|name| allowed.contains(*name));
        let mut achievements: Vec<String> = Vec::new();
        for name in given.chain(named) {
            if !achievements.iter().any(|other| other == name) {
                achievements.push(name.to_owned());
            }
        }
        Environment {
            hears_clicks_on_people: self.wired.waits_for(Cause::Tapped) || self.has_menu(true),
            achievements,
            inputs: self.awaited_inputs(),
            has_windows: self.has_windows(),
            has_menus: self.has_menu(false),
        }
    }

    /// What is told of it to somebody who has just come in.
    pub(in crate::room) fn note_environment(&mut self) -> Result<Packet, WriteError> {
        let now = self.environment();
        let packet = packet::environment(&now);
        // The others hear of what is new to them as well, once this is done.
        if self.visitors.len() == 1 {
            self.wired.environment = Some((self.wired.settings, now));
        }
        packet
    }

    /// Tells everybody if it is something else than it was. It cannot be unless a box has been set, put down or taken away.
    pub(in crate::room) fn tell_environment(&mut self) {
        let settings = self.wired.settings;
        let is_new = |(known, _): &(u64, Environment)| *known != settings;
        if self.visitors.is_empty()
            || self
                .wired
                .environment
                .as_ref()
                .is_some_and(|known| !is_new(known))
        {
            return;
        }
        let now = self.environment();
        let packet = packet::environment(&now);
        let before = self.wired.environment.replace((settings, now));
        let now = self.wired.environment.as_ref().map(|(_, now)| now);
        if before.as_ref().map(|(_, before)| before) != now {
            self.tell(packet);
        }
    }
}
