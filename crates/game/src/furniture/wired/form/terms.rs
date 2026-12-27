//! What a form goes by that is not on it.

use super::{Fault, FormLimits};
use crate::furniture::wired::setup::Setup;
use crate::furniture::wired::variable::{Holder, Subject};

/// What holds for somebody who sets a box in a room.
#[derive(Debug, Clone, Default)]
pub struct Terms {
    /// How far people may go.
    pub(super) limits: FormLimits,
    /// Whether they may say who has rights in the room.
    may_give_rights: bool,
    /// What the variables of the other boxes are called.
    pub(super) names: Vec<String>,
    /// What has those of them that are remembered for good.
    lasting: Vec<Holder>,
}

impl Terms {
    /// What holds where people may go this far, for somebody who may say who has rights in the room or may not.
    #[must_use]
    pub const fn new(limits: FormLimits, may_give_rights: bool) -> Self {
        Self {
            limits,
            may_give_rights,
            names: Vec::new(),
            lasting: Vec::new(),
        }
    }

    /// The same with what the other boxes of the room are set to.
    #[must_use]
    pub fn beside<'a>(self, others: impl IntoIterator<Item = &'a Setup>) -> Self {
        let mut terms = Self::new(self.limits, self.may_give_rights);
        for setup in others {
            if let Setup::Maker(maker) = setup {
                terms.names.push(maker.name.clone());
                if maker.lasts.is_kept() {
                    terms.lasting.push(maker.of);
                }
            }
        }
        terms
    }

    /// Whether the room remembers as many variables of some sort for good as it may.
    pub(super) fn is_full(&self, holder: Holder) -> bool {
        let most = match holder {
            Holder::User => self.limits.lasting.users,
            Holder::Furni => self.limits.lasting.furni,
            Holder::Room => self.limits.lasting.room,
            Holder::Context => return false,
        };
        let same = self.lasting.iter().filter(|&&other| other == holder);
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
