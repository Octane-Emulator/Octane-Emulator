//! Boxes that make variables.

use std::sync::Arc;

use super::Holder;
use crate::furniture::wired::letters::{cut, length};
use crate::furniture::wired::table::Layout;

/// The longest name a variable can have, in the client's units.
pub(super) const LONGEST_NAME: usize = 40;

/// How long what a variable is for somebody is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lasting {
    /// Until whoever has it leaves, or the room closes.
    #[default]
    Visit,
    /// For good.
    Always,
    /// For good, and other rooms can go by it as well.
    Shared,
}

impl Lasting {
    /// Whether it is remembered when the room closes.
    #[must_use]
    pub const fn is_kept(self) -> bool {
        !matches!(self, Self::Visit)
    }
}

/// What a box makes: a variable that something can have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maker {
    /// What has it.
    pub of: Holder,
    /// What it is called. Until somebody has named it, it is as good as not there.
    pub name: String,
    /// Whether it is a number. If not, something has it or does not, and that is all.
    pub has_value: bool,
    /// How it is laid out, if it is a whole table of numbers and not one.
    pub table: Option<Arc<Layout>>,
    /// How long it is remembered.
    pub lasts: Lasting,
}

/// Why something is no name for a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFault {
    /// There is nothing of it, or too much.
    Length,
    /// There is something in it other than letters without accents, digits and lines below them.
    Syntax,
    /// Another variable of the room is called that.
    Taken,
}

impl NameFault {
    /// What whoever has typed it is told: a key into the client's own texts.
    pub(in crate::furniture::wired) const fn text(self) -> &'static str {
        match self {
            Self::Length => "wiredfurni.error.variables.name_length",
            Self::Syntax => "wiredfurni.error.variables.name_syntax",
            Self::Taken => "wiredfurni.error.variables.name_uniq",
        }
    }
}

impl Maker {
    pub(in crate::furniture::wired) fn fresh(of: Holder) -> Self {
        Self::new(of, String::new(), false, 0)
    }

    /// A variable, by the number for how long it is remembered. The room always has a number, and what goes
    /// with an occasion is gone with it.
    #[must_use]
    pub fn new(of: Holder, name: String, has_value: bool, availability: i32) -> Self {
        let lasts = match (of, availability) {
            (Holder::Context, _) => Lasting::Visit,
            (_, 10) => Lasting::Always,
            (Holder::User | Holder::Room, 11) => Lasting::Shared,
            _ => Lasting::Visit,
        };
        Self {
            of,
            name,
            has_value: has_value || of == Holder::Room,
            table: None,
            lasts,
        }
    }

    /// The same as a table that is laid out like this, if it is to be one.
    #[must_use]
    pub fn laid_out(self, table: Option<Layout>) -> Self {
        Self {
            has_value: self.has_value && table.is_none(),
            table: table.map(Arc::new),
            ..self
        }
    }

    /// Whether whatever has it has a number, or numbers.
    #[must_use]
    pub const fn is_in_numbers(&self) -> bool {
        self.has_value || self.table.is_some()
    }

    /// The number for how long it is remembered.
    #[must_use]
    pub const fn availability(&self) -> i32 {
        match (self.lasts, self.of) {
            (Lasting::Always, _) => 10,
            (Lasting::Shared, _) => 11,
            (Lasting::Visit, Holder::Furni | Holder::Room) => 1,
            (Lasting::Visit, Holder::User | Holder::Context) => 0,
        }
    }

    /// Whether other rooms can go by it.
    #[must_use]
    pub const fn is_shared(&self) -> bool {
        self.is_named() && matches!(self.lasts, Lasting::Shared)
    }

    /// Whether it makes anything yet.
    #[must_use]
    pub const fn is_named(&self) -> bool {
        !self.name.is_empty()
    }

    /// What somebody has typed as a name, as it is kept if it is not too long.
    pub(in crate::furniture::wired) fn tidied(typed: &str) -> String {
        let name = joined(typed);
        if length(&name) > LONGEST_NAME {
            name
        } else {
            name.to_ascii_lowercase().trim_matches('_').to_owned()
        }
    }

    /// The name somebody has typed, as it is kept if it can be one.
    pub(in crate::furniture::wired) fn typed_name(
        typed: &str,
        taken: &[&str],
    ) -> Result<String, NameFault> {
        let name = Self::tidied(typed);
        if name.is_empty() || length(&name) > LONGEST_NAME {
            return Err(NameFault::Length);
        }
        let is_plain = |character: char| character.is_ascii_alphanumeric() || character == '_';
        if !name.chars().all(is_plain) {
            return Err(NameFault::Syntax);
        }
        if taken.iter().any(|taken| taken.eq_ignore_ascii_case(&name)) {
            return Err(NameFault::Taken);
        }
        Ok(name)
    }

    /// The name that was stored. Older ones have more in them than would do now, which is made to fit.
    #[must_use]
    pub fn stored_name(stored: &str) -> String {
        let name = joined(stored);
        let name = name.split('=').next().unwrap_or_default();
        let name = name.trim_start_matches(['@', '~']);
        cut(name, LONGEST_NAME)
    }
}

/// A name in one piece: spaces are lines below the letters, and what no line of text has is left out.
fn joined(name: &str) -> String {
    let mut joined = String::with_capacity(name.len());
    let mut was_space = false;
    for character in name.chars() {
        match character {
            '\t' | '\r' | '\n' => {}
            ' ' | '\u{b}' | '\u{c}' => {
                if !was_space {
                    joined.push('_');
                }
                was_space = true;
            }
            _ => {
                joined.push(character);
                was_space = false;
            }
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::Maker;

    #[test]
    fn an_old_name_loses_all_that_it_cannot_begin_with() {
        let names = ["~@position_x", "@@", "two words=x", "points"].map(Maker::stored_name);
        assert_eq!(names, ["position_x", "", "two_words", "points"]);
    }
}
