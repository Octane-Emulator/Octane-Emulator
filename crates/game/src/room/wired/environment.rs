//! What clients have to know of the wired of a room before anybody does anything.
//!
//! Which clicks they have to tell the hotel of, and with which achievements people can get further here. They are told when
//! they come in, and again whenever a box that has a say in it is set, put down or taken away.

use super::packet;
use crate::furniture::ItemId;
use crate::furniture::wired::{Deed, Extra, Setup};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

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

/// Whether a box has a say in what clients are told.
fn has_a_say(setup: &Setup) -> bool {
    match setup {
        Setup::Extra(Extra::Achievements(_)) => true,
        Setup::Effect(effect) => match &effect.deed {
            Deed::Progress(progress) => progress.is_told_of(),
            _ => false,
        },
        _ => false,
    }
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
            achievements,
            ..Environment::default()
        }
    }

    /// Tells somebody who comes in.
    pub(in crate::room) fn describe_wired_to(&self, visit: VisitId) {
        self.tell_one(visit, packet::environment(&self.environment()));
    }

    /// Whether everybody is to be told again when this box is not as it was, or not there any more.
    pub(in crate::room) fn is_told_of(&self, id: ItemId) -> bool {
        self.wired.setup(id).is_some_and(|setup| has_a_say(setup))
    }

    /// Tells everybody.
    pub(in crate::room) fn describe_wired(&self) {
        self.tell(packet::environment(&self.environment()));
    }
}
