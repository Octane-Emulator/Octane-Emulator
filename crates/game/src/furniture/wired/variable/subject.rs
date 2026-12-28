//! Which variable a box is about, and of whom.

use super::built_in::RIGHTS;
use super::{Holder, Variable};
use crate::furniture::ItemId;
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::wired::table::Address;

/// The variables that are there by themselves and can be given to people all the same.
const GIVEN_TO_PEOPLE: [&str; 4] = ["@handitem_id", "@effect_id", "@has_rights", "@habbicon"];

/// The same for furniture.
const GIVEN_TO_FURNI: [&str; 1] = ["@can_move_freely"];

/// What one has as long as it is worn, and cannot be taken like that.
const ONLY_GIVEN: &str = "@effect_id";

/// A variable, and whatever has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subject {
    /// Which it is, if one was chosen.
    pub variable: Option<Variable>,
    /// What sort of thing has it.
    pub holder: Holder,
    /// The furniture that has it, if furniture does.
    pub furni: Picks,
    /// The people who have it, if people do.
    pub users: UserSource,
    /// Where in it the number is that is meant, if it is a whole table and somebody has said so.
    pub cell: Option<Address>,
}

impl Subject {
    /// The box that makes the variable, if one does.
    #[must_use]
    pub const fn made(&self) -> Option<ItemId> {
        match self.variable {
            Some(Variable::Made(id)) => Some(id),
            _ => None,
        }
    }

    /// The same, where a variable that is there by itself is only kept if it can be given to what this is
    /// about, or taken from it.
    #[must_use]
    pub fn handed_over(mut self, is_given: bool) -> Self {
        if let Some(Variable::BuiltIn(name)) = &self.variable {
            let given: &[&str] = match self.holder {
                Holder::User => &GIVEN_TO_PEOPLE,
                Holder::Furni => &GIVEN_TO_FURNI,
                Holder::Context | Holder::Room => &[],
            };
            let can_be = given.contains(&name.as_str()) && (is_given || name != ONLY_GIVEN);
            if !can_be {
                self.variable = None;
            }
        }
        self
    }

    /// The variable, if one is chosen, and what has it.
    pub(in crate::furniture::wired) fn named(&self) -> Option<(Holder, &Variable)> {
        Some((self.holder, self.variable.as_ref()?))
    }

    /// Whether it is about whoever set a trigger off.
    pub(in crate::furniture::wired) const fn needs_somebody(&self) -> bool {
        matches!(self.holder, Holder::User) && matches!(self.users, UserSource::Trigger)
    }

    /// Whether it is about who has rights in the room, which reaches further than anything else wired does.
    pub(in crate::furniture::wired) fn is_rights(&self) -> bool {
        matches!(&self.variable, Some(Variable::BuiltIn(name)) if name == RIGHTS)
    }

    /// The furniture that was picked for it, if it goes by that.
    pub(in crate::furniture::wired) fn picked(&self) -> &[ItemId] {
        let goes_by_picks = matches!(
            self.furni.source,
            FurniSource::Picked | FurniSource::SecondPicks
        );
        if self.holder == Holder::Furni && goes_by_picks {
            &self.furni.items
        } else {
            &[]
        }
    }
}

/// A number that is either the same every time or what a variable is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Operand {
    /// Whether it goes by the variable.
    pub is_variable: bool,
    /// The number if it does not.
    pub number: i32,
    /// The same where it goes with one in a table, which can be longer.
    pub in_table: i64,
    /// The variable if it does. This is remembered either way.
    pub what: Subject,
    /// Whether each thing the box is about goes by its own, and not by that of the others.
    pub is_own: bool,
}

impl Operand {
    /// What it is for boxes that go by a variable of the room unless somebody says otherwise.
    pub(in crate::furniture::wired) fn fresh() -> Self {
        Self {
            what: Subject {
                holder: Holder::Room,
                ..Subject::default()
            },
            ..Self::default()
        }
    }

    /// The box that makes the variable it goes by, if it goes by one.
    #[must_use]
    pub const fn made(&self) -> Option<ItemId> {
        if self.is_variable {
            self.what.made()
        } else {
            None
        }
    }
}
