//! Looking up the variables there are: those that boxes make, and those worked out of them.

use super::super::Wired;
use super::reading::Target;
use super::{Held, Place};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Described, Holder, Maker, Naming, Part, PartId, Reference, Setup, Trimmings,
};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;

/// A variable that something can have.
#[derive(Debug, Clone, Copy)]
pub(super) struct Known {
    /// Whether it is a number.
    pub(super) has_number: bool,
    /// Whether that can be set.
    pub(super) is_set: bool,
}

/// A variable that is worked out of another.
#[derive(Debug, Clone, Copy)]
pub(super) struct WorkedOut<'a> {
    /// The box that makes the other.
    pub(super) of: ItemId,
    pub(super) part: Part<'a>,
}

impl Wired {
    fn setup_of(&self, id: ItemId) -> Option<&Setup> {
        self.setup(id).map(|setup| &**setup)
    }

    /// The variable a box makes for some sort of thing, if there is such a box and it has been named. It may be another
    /// room's.
    pub(super) fn maker(&self, id: ItemId, holder: Holder) -> Option<&Maker> {
        let made = self.setup_of(id)?.made()?;
        (made.of == holder && made.is_named()).then_some(made)
    }

    /// Which variable of another room a box has be one of this, if it does.
    pub(super) fn reference(&self, id: ItemId) -> Option<&Reference> {
        match self.setup_of(id)? {
            Setup::Reference(reference) => Some(reference),
            _ => None,
        }
    }
}

impl<C: Client> Room<C> {
    /// All variables there are in the room, by the boxes that make them.
    pub(in crate::room::wired) fn known_variables(&self) -> Vec<Described<'_>> {
        Described::all(
            self.wired.boxes.keys().copied(),
            &self.ground.arrangement,
            &self.wired.commons.offers,
            |id| self.wired.setup_of(id),
        )
    }

    /// What the extras beside a box say about the variable it makes.
    pub(super) fn trimmings(&self, id: ItemId) -> Trimmings<'_> {
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(id);
        lies.map_or_else(Trimmings::default, |lies| {
            Trimmings::beside(lies, arrangement, &self.wired.commons.offers, |id| {
                self.wired.setup_of(id)
            })
        })
    }

    /// The variable something of some sort can have that is worked out of another, if it is one of those.
    pub(super) fn worked_out(&self, id: ItemId, holder: Holder) -> Option<WorkedOut<'_>> {
        let part = PartId::of(id, holder)?;
        let maker = self.wired.maker(part.of, holder)?;
        let trimmings = self.trimmings(part.of);
        Some(WorkedOut {
            of: part.of,
            part: trimmings.part(part, maker.has_value)?,
        })
    }

    /// The variable of a number that something of some sort can have, if there is one.
    pub(super) fn known(&self, id: ItemId, holder: Holder) -> Option<Known> {
        let is_read_only = |id| {
            let reference = self.wired.reference(id);
            reference.is_some_and(|reference| reference.is_read_only)
        };
        if let Some(WorkedOut { part, of }) = self.worked_out(id, holder) {
            return Some(Known {
                has_number: !part.is_a_sign(),
                is_set: part.can_be_set() && !is_read_only(of),
            });
        }
        let maker = self.wired.maker(id, holder)?;
        Some(Known {
            has_number: maker.has_value,
            is_set: maker.has_value && !is_read_only(id),
        })
    }

    /// What the numbers of a variable are called, if it is one a box makes and they are called anything.
    pub(super) fn naming(&self, id: ItemId, holder: Holder) -> Option<Naming<'_>> {
        let maker = self.wired.maker(id, holder)?;
        let naming = self.trimmings(id).naming;
        (maker.has_value && naming.is_there()).then_some(naming)
    }

    /// What a variable is for something, if it has it. One that is worked out of another is had with that, and
    /// as long.
    pub(super) fn held(&self, target: Target, variable: ItemId, scene: &Scene) -> Option<Held> {
        match target {
            Target::Occasion => self.wired.scopes.get(scene.scope, variable).copied(),
            Target::Lasting(keeper) => self.kept((keeper, variable)),
        }
    }

    /// The same for something that keeps it for longer than an occasion.
    pub(super) fn kept(&self, (keeper, variable): Place) -> Option<Held> {
        let Some(WorkedOut { of, part }) = self.worked_out(variable, keeper.holder()) else {
            return self.wired.values.get((keeper, variable)).copied();
        };
        let held = self.wired.values.get((keeper, of)).copied()?;
        let number = part.value(&held, &self.settings.wired.zone);
        (number.is_some() || !part.is_a_sign()).then_some(Held { number, ..held })
    }
}
