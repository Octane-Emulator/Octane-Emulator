//! The light in a room, and the dimmer that sets it.

use super::Room;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::furniture::{ItemId, Light, Nature, packet};

/// What somebody wants of the dimmer of the room they are in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dimming {
    /// To know how it is set.
    Look,
    /// To switch it on or off.
    Switch,
    /// To set one of its lights, and have that be the one that is on if the second says so.
    Set(Light, bool),
}

impl<C: Client> Room<C> {
    /// Somebody does something with the dimmer.
    pub(super) fn dim(&mut self, visit: VisitId, dimming: &Dimming) {
        if *dimming == Dimming::Look {
            self.tell_lights(visit);
            return;
        }
        if self.check_rights(visit).is_err() {
            return;
        }
        match dimming {
            Dimming::Look => {}
            Dimming::Switch => {
                for (id, state) in self.switched_dimmers() {
                    self.light_dimmer(id, state);
                }
            }
            Dimming::Set(light, is_applied) => {
                let light = self.settings.lights.set(light, *is_applied);
                if let Some(light) = light.filter(|_| *is_applied) {
                    for id in self.dimmers() {
                        self.light_dimmer(id, light.to_string());
                    }
                }
                let lights = self.settings.lights.clone();
                self.ledger.enter(Entry::Lit(Box::new(lights)));
                self.tell_lights(visit);
            }
        }
    }

    /// Wired switches the dimmer.
    pub(super) fn switch_by_wired(&mut self, who: Option<Who>) {
        for (id, state) in self.switched_dimmers() {
            self.put_in_state(id, state, who, true);
        }
    }

    /// Has a dimmer that was just hung up shine as the room is lit.
    pub(super) fn light_anew(&mut self, id: ItemId) {
        let lights = self.settings.lights.clone();
        // The emulator goes through all that are on, and there may be more than one.
        for light in lights.in_order().into_iter().filter(|light| light.is_on) {
            self.light_dimmer(id, light.to_string());
        }
    }

    /// Whether there is a dimmer. A room has one at most.
    pub(super) fn has_dimmer(&self) -> bool {
        !self.dimmers().is_empty()
    }

    fn dimmers(&self) -> Vec<ItemId> {
        let hanging = self.ground.arrangement.wall_items().map(|item| &item.item);
        hanging
            .filter(|item| item.definition.kind.nature == Nature::Dimmer)
            .map(|item| item.id)
            .collect()
    }

    /// The dimmers, with the state each has once it is switched.
    fn switched_dimmers(&self) -> Vec<(ItemId, String)> {
        let dimmers = self.dimmers().into_iter();
        dimmers
            .filter_map(|id| {
                let dimmer = self.ground.arrangement.item(id)?;
                Some((id, self.settings.lights.switched(&dimmer.state)))
            })
            .collect()
    }

    fn light_dimmer(&mut self, id: ItemId, state: String) {
        self.ground.arrangement.set_state(id, state);
        self.show_anew(id);
        self.save(id);
    }

    fn tell_lights(&self, visit: VisitId) {
        let dimmer = self.dimmers().first().copied();
        let dimmer = dimmer.and_then(|id| self.ground.arrangement.item(id));
        self.tell_one(visit, packet::lights(&self.settings.lights, dimmer));
    }
}
