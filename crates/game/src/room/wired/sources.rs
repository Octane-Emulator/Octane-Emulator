//! Finding the furniture and the people a box is about.

use super::event::Who;
use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::{FurniSource, Picks, UserSource};
use crate::room::Room;
use crate::room::visitor::Client;

impl<C: Client> Room<C> {
    /// The furniture a box is about, as far as it is in the room.
    pub(super) fn furniture_for(&self, picks: &Picks, scene: &Scene) -> Vec<ItemId> {
        self.furniture_from(picks.source, picks.items.iter().copied(), scene)
    }

    /// The furniture from some source, these being the pieces that were picked.
    pub(super) fn furniture_from(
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
                let found = scene.selection.furni.sought().unwrap_or_default();
                found.iter().copied().filter(is_here).collect()
            }
            FurniSource::Signal => {
                let carried = scene.event.signal.iter().flat_map(|signal| &signal.furni);
                carried.copied().filter(is_here).collect()
            }
        }
    }

    /// The people a box is about, as far as they are in the room.
    pub(super) fn people_for(&self, users: UserSource, scene: &Scene) -> Vec<Who> {
        let people = match users {
            UserSource::Trigger => scene.event.who.into_iter().collect(),
            UserSource::Reached | UserSource::Clicked => Vec::new(),
            UserSource::Selector => {
                let found = scene.selection.people.sought();
                found.unwrap_or_default().to_vec()
            }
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
