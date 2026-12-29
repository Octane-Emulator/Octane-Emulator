//! Somebody having furniture put back the way it was when a box was set.

use super::Sway;
use super::moves::Manner;
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Aspects, Check, Condition, Deed, Effect, Looks, Setup, Snapshot, Trigger,
};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// The state a piece was in.
type State = (ItemId, String);

/// What a box remembers of how furniture was.
enum Remembered {
    /// All that the box is about.
    Looks(Snapshot),
    /// Its state alone.
    States(Vec<State>),
}

/// What a box that is set to this remembers, if it does.
fn remembered(setup: &Setup) -> Option<Remembered> {
    Some(match setup {
        Setup::Effect(Effect {
            deed: Deed::Restore(was),
            ..
        })
        | Setup::Condition(Condition {
            check: Check::Matches(was),
            ..
        }) => Remembered::Looks(was.clone()),
        Setup::Trigger(Trigger::Toggled(watch) | Trigger::Changed(watch)) => {
            Remembered::States(watch.states.clone())
        }
        _ => return None,
    })
}

impl<C: Client> Room<C> {
    /// Somebody who sets a box has the furniture that was picked for it put back as it was then, as far as the box goes by
    /// that. No trigger hears that something is in another state, for it is nothing that happens in the room.
    pub(in crate::room) fn apply_snapshot(&mut self, visit: VisitId, id: ItemId) {
        let pass = self.visitor(visit).map(|visitor| visitor.wired);
        if pass.is_none_or(|pass| pass.may_set == Sway::Nothing) {
            return;
        }
        let setup = self.wired.setup(id);
        let Some(remembered) = setup.and_then(|setup| remembered(setup)) else {
            return;
        };
        self.see_to(|room| {
            room.wired.news.open();
            match remembered {
                Remembered::Looks(was) => {
                    for looks in &was.looks {
                        room.restore_quietly(looks, was.aspects);
                    }
                }
                Remembered::States(states) => {
                    for (id, state) in states {
                        room.restore_state(id, &state);
                    }
                }
            }
            room.publish();
        });
    }

    fn restore_state(&mut self, id: ItemId, state: &str) {
        if self.is_in_another_state(id, state) {
            self.show_new_state(id, state.to_owned(), false);
        }
    }

    fn restore_quietly(&mut self, looks: &Looks, aspects: Aspects) {
        if aspects.state {
            self.restore_state(looks.id, &looks.state);
        }
        self.restore_place(&Manner::usual(), looks.id, looks, aspects);
    }
}
