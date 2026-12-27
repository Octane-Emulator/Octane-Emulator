//! What a form goes by that is not on it.

use super::{Fault, FormLimits};
use crate::furniture::ItemId;
use crate::furniture::wired::setup::Setup;
use crate::furniture::wired::shared::{Neighbour, Reference, SharedId};
use crate::furniture::wired::variable::{Described, Holder, Maker, Subject, Variable};

/// What holds for somebody who sets a box in a room.
#[derive(Debug, Clone, Default)]
pub struct Terms<'a> {
    /// How far people may go.
    pub(super) limits: FormLimits,
    /// Whether they may say who has rights in the room.
    may_give_rights: bool,
    /// The other boxes that make variables, and what those are.
    makers: Vec<&'a Maker>,
    /// Those that have a variable of another room be one of this.
    references: Vec<&'a Reference>,
    /// What the other rooms of the owner offer. It is only known for forms that go by that.
    pub(super) neighbours: &'a [Neighbour],
    /// The variables there are in the room.
    known: Vec<Described<'a>>,
}

impl<'a> Terms<'a> {
    /// What holds where people may go this far, for somebody who may say who has rights in the room or may not.
    #[must_use]
    pub const fn new(limits: FormLimits, may_give_rights: bool) -> Self {
        Self {
            limits,
            may_give_rights,
            makers: Vec::new(),
            references: Vec::new(),
            neighbours: &[],
            known: Vec::new(),
        }
    }

    /// The same with what the other boxes of the room are set to.
    #[must_use]
    pub fn beside(self, others: impl IntoIterator<Item = &'a Setup>) -> Self {
        let (mut makers, mut references) = (Vec::new(), Vec::new());
        for setup in others {
            match setup {
                Setup::Maker(maker) => makers.push(maker),
                Setup::Reference(reference) => references.push(reference),
                _ => {}
            }
        }
        Self {
            makers,
            references,
            ..self
        }
    }

    /// The same with what the other rooms of the owner offer.
    #[must_use]
    pub fn among(self, neighbours: &'a [Neighbour]) -> Self {
        Self { neighbours, ..self }
    }

    /// Whether whoever sets the box may write to variables of other rooms.
    pub(super) const fn may_write_elsewhere(&self) -> bool {
        self.may_give_rights
    }

    /// Whether another box has this variable be one of the room.
    pub(super) fn refers_to(&self, id: SharedId) -> bool {
        self.references.iter().any(|reference| reference.of == id)
    }

    /// The same with the variables there are, whichever box makes them.
    #[must_use]
    pub fn knowing(self, known: Vec<Described<'a>>) -> Self {
        Self { known, ..self }
    }

    /// What the variables of the other boxes are called.
    pub(super) fn names(&self) -> Vec<&str> {
        let references = self.references.iter().map(|reference| &reference.made);
        let makers = self.makers.iter().copied().chain(references);
        makers.map(|maker| maker.name.as_str()).collect()
    }

    /// Whether something of some sort can have a variable, and a number with it if that matters.
    pub(super) fn knows(&self, of: Holder, variable: &Variable, has_number: bool) -> bool {
        match variable {
            Variable::BuiltIn(name) => of.can_have(name),
            Variable::Made(_) => self
                .described(of, variable)
                .is_some_and(|known| known.has_number() || !has_number),
        }
    }

    /// Whether the numbers of one that a box makes are called something.
    pub(super) fn has_names(&self, of: Holder, variable: &Variable) -> bool {
        let known = self.described(of, variable);
        known.is_some_and(Described::has_names)
    }

    /// Whether a box makes this variable for something of some sort, with a number, and it is not just worked out of
    /// one that a box makes.
    pub(super) fn makes(&self, of: Holder, variable: ItemId) -> bool {
        let known = self.described(of, &Variable::Made(variable));
        known.is_some_and(|known| known.has_number() && !known.is_worked_out())
    }

    fn described(&self, of: Holder, variable: &Variable) -> Option<&Described<'a>> {
        let Variable::Made(id) = variable else {
            return None;
        };
        self.known.iter().find(|known| known.is(*id, of))
    }

    /// Whether the room remembers as many variables of some sort for good as it may.
    pub(super) fn is_full(&self, holder: Holder) -> bool {
        let most = match holder {
            Holder::User => self.limits.lasting.users,
            Holder::Furni => self.limits.lasting.furni,
            Holder::Room => self.limits.lasting.room,
            Holder::Context => return false,
        };
        let same = self
            .makers
            .iter()
            .filter(|maker| maker.of == holder && maker.lasts.is_kept());
        same.count() >= most
    }

    /// Makes sure that whoever says something about rights may do so.
    pub(super) fn check_rights(&self, what: &Subject) -> Result<(), Fault> {
        if what.is_rights() && !self.may_give_rights {
            Err(Fault::Rights)
        } else {
            Ok(())
        }
    }
}
