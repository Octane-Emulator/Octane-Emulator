//! Boxes that have a variable go by another name.
//!
//! An [echo](Echo) is one variable under a name of its own, for good: what is read of it is read of that one, and so is
//! what is written. A [pointer](Pointer) stands for whichever variable the stack that goes off says, and for none as long
//! as nothing goes off.

use super::maker::LONGEST_NAME;
use super::{Holder, Maker, Variable};
use crate::furniture::ItemId;
use crate::furniture::wired::letters::cut;

/// What a box makes that has another variable go by one more name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Echo {
    /// The variable as it is known by that name.
    pub made: Maker,
    /// The one it stands for, which the same sort of thing has.
    pub of: Option<Variable>,
    /// What that was called when it was chosen.
    pub name_there: String,
}

impl Echo {
    /// One that nobody has set.
    #[must_use]
    pub fn unset() -> Self {
        Self::new(Holder::User, String::new(), None)
    }

    /// One of a variable that something of this sort has.
    #[must_use]
    pub fn new(holder: Holder, name: String, of: Option<Variable>) -> Self {
        Self {
            made: named(holder, name),
            of,
            name_there: String::new(),
        }
    }

    /// The variable that was written down by a name and the number of a box. That number only counts if the name does not
    /// say what sort of variable it is.
    #[must_use]
    pub fn stored(name: &str, number: i32) -> Option<Variable> {
        let is_plain = !name
            .trim_start_matches(|character| character <= ' ')
            .contains(':');
        let numbered = (number > 0 && is_plain).then(|| Variable::Made(ItemId::new(number)));
        numbered.or_else(|| Variable::stored(name))
    }

    /// The box whose variable it stands for, if a box makes that or it is worked out of such a one.
    #[must_use]
    pub const fn made_there(&self) -> Option<ItemId> {
        match self.of {
            Some(Variable::Made(id)) => Some(id),
            _ => None,
        }
    }

    /// The name it has unless somebody has typed one, made out of what the variable is called.
    pub(in crate::furniture::wired) fn name_after(called: &str) -> String {
        let called = called.trim_start_matches(['~', '@']);
        let mut name = String::with_capacity(called.len());
        for character in called.chars() {
            if character.is_ascii_alphanumeric() {
                name.push(character);
            } else if !name.ends_with('_') {
                name.push('_');
            }
        }
        cut(name.trim_matches('_'), LONGEST_NAME)
    }
}

/// What a box makes that stands for whichever variable is called for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pointer {
    /// The variable as it is chosen by others.
    pub made: Maker,
    /// The one that goes with the occasion and says, by the number of the box that makes it, which it stands for.
    pub by: Option<ItemId>,
}

impl Pointer {
    /// One that nobody has set.
    #[must_use]
    pub fn unset() -> Self {
        Self::new(Holder::Furni, String::new(), None)
    }

    /// One for a variable that something of this sort has.
    #[must_use]
    pub fn new(holder: Holder, name: String, by: Option<ItemId>) -> Self {
        Self {
            made: named(holder, name),
            by,
        }
    }
}

/// A variable that is a number, and is not kept by itself.
fn named(holder: Holder, name: String) -> Maker {
    Maker::new(holder, name, true, 0)
}

#[cfg(test)]
mod tests {
    use super::Echo;

    #[test]
    fn a_name_is_made_out_of_what_a_variable_is_called() {
        for (called, name) in [
            ("punti.current_level", "punti_current_level"),
            ("~@position_x", "position_x"),
            ("@time.day-of..week.", "time_day_of_week"),
            ("@@", ""),
            ("è@_a", "a"),
        ] {
            assert_eq!(Echo::name_after(called), name, "{called}");
        }
        assert_eq!(Echo::name_after(&"n".repeat(60)).len(), 40);
    }
}
