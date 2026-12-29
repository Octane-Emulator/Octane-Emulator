//! Finding the furniture and the people a box is about.

use super::event::{Cause, Event, Who};
use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::{FurniSource, Picks, UserSource};
use crate::room::Room;
use crate::room::visitor::Client;

/// Whom somebody has clicked, or has chosen a button in the menu of.
fn clicked_in(event: &Event) -> Option<Who> {
    let is_click = matches!(event.cause, Cause::Tapped | Cause::Chose);
    event.target.filter(|_| is_click)
}

impl<C: Client> Room<C> {
    /// The furniture a box is about, as far as it is in the room. If there is none, that is something to tell whoever
    /// builds with it.
    pub(super) fn furniture_for(&self, picks: &Picks, scene: &Scene) -> Vec<ItemId> {
        self.furniture_from(picks.source, picks.items.iter().copied(), scene)
    }

    /// The same where it does not matter if there is none.
    pub(super) fn picked_at(&self, picks: &Picks, scene: &Scene) -> Vec<ItemId> {
        self.furniture_at(picks.source, picks.items.iter().copied(), scene)
    }

    /// The furniture from some source, these being the pieces that were picked.
    pub(super) fn furniture_from(
        &self,
        source: FurniSource,
        picked: impl Iterator<Item = ItemId>,
        scene: &Scene,
    ) -> Vec<ItemId> {
        let furniture = self.furniture_at(source, picked, scene);
        if furniture.is_empty() {
            self.wired.miss(|unmet| unmet.no_furni(source));
        }
        furniture
    }

    /// The same where it does not matter if there is none.
    pub(super) fn furniture_at(
        &self,
        source: FurniSource,
        picked: impl Iterator<Item = ItemId>,
        scene: &Scene,
    ) -> Vec<ItemId> {
        let is_here = |id: &ItemId| self.ground.arrangement.item(*id).is_some();
        match source {
            FurniSource::Trigger | FurniSource::SecondPicks => {
                let source = scene.event.item.unwrap_or(scene.trigger);
                Some(source).into_iter().filter(is_here).collect()
            }
            FurniSource::Picked => picked.filter(is_here).collect(),
            FurniSource::Selector => {
                let found = scene.selection.ask_for_furni();
                found.iter().copied().filter(is_here).collect()
            }
            FurniSource::Signal => {
                let carried = scene.event.signal.iter().flat_map(|signal| &signal.furni);
                carried.copied().filter(is_here).collect()
            }
        }
    }

    /// The people a box is about, as far as they are in the room. If there is nobody, that is something to tell whoever
    /// builds with it.
    pub(super) fn people_for(&self, users: UserSource, scene: &Scene) -> Vec<Who> {
        let people = self.people_at(users, scene);
        if people.is_empty() {
            self.wired.miss(|unmet| unmet.nobody(users));
        }
        people
    }

    /// The same where it does not matter if there is nobody.
    pub(super) fn people_at(&self, users: UserSource, scene: &Scene) -> Vec<Who> {
        let people = match users {
            UserSource::Trigger => scene.event.who.into_iter().collect(),
            UserSource::Reached if scene.event.cause == Cause::Met => {
                scene.event.target.into_iter().collect()
            }
            UserSource::Reached => Vec::new(),
            UserSource::Clicked => clicked_in(&scene.event).into_iter().collect(),
            UserSource::Selector => scene.selection.ask_for_people().to_vec(),
            UserSource::Signal => match &scene.event.signal {
                Some(signal) if !signal.people.is_empty() => signal.people.clone(),
                Some(_) => scene.event.who.into_iter().collect(),
                None => Vec::new(),
            },
        };
        let is_here = |who: &Who| self.unit_of(*who).is_some();
        people.into_iter().filter(is_here).collect()
    }
}
