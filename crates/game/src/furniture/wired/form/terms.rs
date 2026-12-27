//! What a form goes by that is not on it.

use super::{Fault, FormLimits};
use crate::furniture::ItemId;
use crate::furniture::wired::setup::Setup;
use crate::furniture::wired::variable::{Holder, Maker, Subject, Variable};

/// What holds for somebody who sets a box in a room.
#[derive(Debug, Clone, Default)]
pub struct Terms {
    /// How far people may go.
    pub(super) limits: FormLimits,
    /// Whether they may say who has rights in the room.
    may_give_rights: bool,
    /// The other boxes that make variables, and what those are.
    makers: Vec<(ItemId, Maker)>,
}

impl Terms {
    /// What holds where people may go this far, for somebody who may say who has rights in the room or may not.
    #[must_use]
    pub const fn new(limits: FormLimits, may_give_rights: bool) -> Self {
        Self {
            limits,
            may_give_rights,
            makers: Vec::new(),
        }
    }

    /// The same with what the other boxes of the room are set to.
    #[must_use]
    pub fn beside<'a>(self, others: impl IntoIterator<Item = (ItemId, &'a Setup)>) -> Self {
        let makers = others.into_iter().filter_map(|(id, setup)| match setup {
            Setup::Maker(maker) => Some((id, maker.clone())),
            _ => None,
        });
        Self {
            makers: makers.collect(),
            ..self
        }
    }

    /// What the variables of the other boxes are called.
    pub(super) fn names(&self) -> Vec<&str> {
        let names = self.makers.iter().map(|(_, maker)| maker.name.as_str());
        names.collect()
    }

    /// Whether something of some sort can have a variable, and a number with it if that matters.
    pub(super) fn knows(&self, of: Holder, variable: &Variable, has_number: bool) -> bool {
        match variable {
            Variable::BuiltIn(name) => of.can_have(name),
            Variable::Made(id) => self.makers.iter().any(|(other, maker)| {
                let is_it = other == id && maker.of == of && maker.is_named();
                is_it && (maker.has_value || !has_number)
            }),
        }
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
            .filter(|(_, maker)| maker.of == holder && maker.lasts.is_kept());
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
