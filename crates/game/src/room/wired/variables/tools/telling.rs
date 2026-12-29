//! Overviews whoever builds what has become of the variables of a room.
//!
//! Clients in the creator tools show all of it, and go by what they were told last. So whenever something is not as it was,
//! everybody who may look into boxes is told of all of it anew: once in a cycle, however much has changed. Whoever asks is
//! told at once, and so is whoever changes something.

use std::collections::BTreeSet;

use polaris_protocol::Packet;

use super::overview::number_of;
use super::packet;
use crate::furniture::ItemId;
use crate::furniture::wired::{Extra, Setup};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// Where a box lies that says something of variables, and how high.
type Lying = (ItemId, u16, u16, u64);

/// What all of it goes by that clients are told of variables.
#[derive(Debug, Default, PartialEq)]
struct Basis {
    /// What the numbers of the room were, by how often any has changed.
    changes: u64,
    /// How often a box had been set.
    settings: u64,
    /// Where the boxes lay that say something of it.
    lying: Vec<Lying>,
    /// Who was there.
    everybody: Vec<i32>,
}

/// What clients have been told of the variables of a room.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Overviews {
    basis: Basis,
    /// All of it as it was told last.
    last: Option<Packet>,
    /// Whose client knows that.
    told: BTreeSet<VisitId>,
}

/// Whether a box says something of variables: it makes one, or lies with those that do.
fn is_about_variables(setup: &Setup) -> bool {
    setup.made().is_some()
        || matches!(
            setup,
            Setup::Extra(
                Extra::Captions(_)
                    | Extra::Levels(_)
                    | Extra::Calendar(_)
                    | Extra::Import(_)
                    | Extra::Bookmark(_)
            )
        )
}

impl<C: Client> Room<C> {
    /// Somebody wants to know which variables there are, and what has them.
    pub(super) fn show_overview(&mut self, visit: VisitId) {
        if !self.may_look_into(visit) {
            return;
        }
        if let Some(packet) = self.sound(packet::overview(self.id.get(), &self.overview())) {
            self.tell_one(visit, Ok(packet.clone()));
            let telling = &mut self.wired.telling;
            if telling.last.as_ref() != Some(&packet) {
                telling.told.clear();
                telling.last = Some(packet);
            }
            telling.told.insert(visit);
        }
    }

    /// Tells whoever may look into boxes what has become of the variables, if anything has.
    pub(in crate::room::wired) fn tell_of_variables(&mut self) {
        let may_look = self.visitors.iter().filter(|v| v.wired.may_look);
        let may_look: Vec<VisitId> = may_look.map(|visitor| visitor.visit).collect();
        let telling = &mut self.wired.telling;
        telling.told.retain(|visit| may_look.contains(visit));
        if may_look.is_empty() {
            return;
        }
        let basis = self.basis_of_variables();
        if basis != self.wired.telling.basis {
            self.wired.telling.basis = basis;
            let packet = self.sound(packet::overview(self.id.get(), &self.overview()));
            let telling = &mut self.wired.telling;
            // Nobody is told that there are none, unless there were some.
            let is_news = telling.last.is_some() || self.wired.has_any_variables();
            let telling = &mut self.wired.telling;
            if is_news && packet.is_some() && telling.last != packet {
                telling.told.clear();
                telling.last = packet;
            }
        }
        let Some(packet) = self.wired.telling.last.clone() else {
            return;
        };
        for visit in may_look {
            if self.wired.telling.told.insert(visit) {
                self.tell_one(visit, Ok(packet.clone()));
            }
        }
    }

    fn basis_of_variables(&self) -> Basis {
        let boxes = self.wired.boxes.iter();
        let boxes = boxes.filter(|(_, placed)| is_about_variables(&placed.setup));
        let lying = boxes.filter_map(|(&id, _)| {
            let item = self.ground.arrangement.floor_item(id)?;
            Some((id, item.position.x, item.position.y, item.z.to_bits()))
        });
        Basis {
            changes: self.wired.values.changes(),
            settings: self.wired.settings,
            lying: lying.collect(),
            everybody: self.everybody_here().into_iter().map(number_of).collect(),
        }
    }
}

impl Overviews {
    /// Has everybody be told of all of it once more.
    pub(super) fn tell_again(&mut self) {
        self.told.clear();
    }
}
