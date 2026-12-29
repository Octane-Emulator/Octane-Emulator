//! What the numbers of a variable are called.
//!
//! An extra that lies with the box that makes a variable has a line for each number that has a name, such as
//! `3=gold`, and maybe one for all others. Messages can then have the name in them, and what somebody says
//! can be turned back into the number.

use std::collections::BTreeMap;

use crate::furniture::wired::letters;
use crate::furniture::wired::table::{Column, Layout};

/// What stands before the name of all numbers that have none of their own.
const OTHERS: &str = "_";

/// The space that clients do not break a line at, or make one of several of.
pub(in crate::furniture::wired) const HARD_SPACE: &str = "\u{a0}";

/// What the numbers of a variable are called, as one box says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Captions {
    /// The lines, as somebody has typed them.
    text: String,
    /// The numbers and their names, in the order of the lines. A number that has several has the last, in the
    /// place of the first.
    names: Vec<(i64, String)>,
    /// What all others are called, if they are called anything.
    others: Option<String>,
    /// The column of a table it is about, or zero.
    column: i32,
}

impl Captions {
    /// How long the lines can be, in bytes.
    pub const LONGEST: usize = 1_000;

    /// The names in some lines, which are about a column of a table or, if there is none, about the variable.
    #[must_use]
    pub fn new(text: &str, column: i32) -> Self {
        let text = text.replace('\r', "");
        let mut names: Vec<(i64, String)> = Vec::new();
        let mut others = None;
        for line in text.split('\n') {
            let Some((number, name)) = line.split_once('=') else {
                continue;
            };
            if number.trim_matches(is_blank) == OTHERS {
                others = Some(name.trim_matches(is_blank).to_owned());
            }
            let Some(number) = number_in(number) else {
                continue;
            };
            match names.iter_mut().find(|(other, _)| *other == number) {
                Some((_, other)) => name.clone_into(other),
                None => names.push((number, name.to_owned())),
            }
        }
        Self {
            text,
            names,
            others,
            column: column.max(0),
        }
    }

    /// The same with only the lines that say something, one for each number, and in the order of those.
    pub(in crate::furniture::wired) fn tidy(&self) -> String {
        let names: BTreeMap<i64, &str> = self
            .names
            .iter()
            .map(|(number, name)| (*number, name.as_str()))
            .collect();
        let names = names
            .into_iter()
            .map(|(number, name)| format!("{number}={name}"));
        let others = self.others.iter().map(|name| format!("{OTHERS}={name}"));
        names.chain(others).collect::<Vec<_>>().join("\n")
    }

    /// The lines.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The column of a table it is about, or zero.
    #[must_use]
    pub const fn column(&self) -> i32 {
        self.column
    }

    /// What it calls a number, if that is not just the number.
    fn name_of(&self, number: i64) -> Option<String> {
        let mut names = self.names.iter();
        let (_, name) = names.find(|&&(other, _)| other == number)?;
        Some(hardened(name)).filter(|name| *name != number.to_string())
    }

    /// The number it calls something. Of several that are called that it is the last.
    fn number_of(&self, name: &str) -> Option<i32> {
        let mut names = self.names.iter().rev();
        let is_it = |other: &str| letters::is_same(&softened(other), name);
        let (number, _) = names.find(|(_, other)| is_it(other))?;
        i32::try_from(*number).ok()
    }
}

/// What all boxes together that lie with a variable say its numbers are called, the lowest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Naming<'a>(Vec<&'a Captions>);

impl<'a> Naming<'a> {
    /// Of these boxes, as far as they are about the variable itself.
    pub(in crate::furniture::wired) fn of(
        captions: impl IntoIterator<Item = &'a Captions>,
    ) -> Self {
        let own = captions.into_iter();
        Self(own.filter(|captions| captions.column == 0).collect())
    }

    /// None at all.
    pub(crate) const NONE: Self = Self(Vec::new());

    /// Of these boxes, as far as they are about a column of a table. If it has only one, what is said of the variable
    /// itself is as good.
    pub(super) fn in_column(
        captions: impl IntoIterator<Item = &'a Captions>,
        table: &Layout,
        column: i32,
    ) -> Self {
        let is_only = !table.has_columns && column == Column::ONLY;
        let is_about = |own: &&Captions| own.column == column || (is_only && own.column == 0);
        Self(captions.into_iter().filter(is_about).collect())
    }

    /// Whether there is any such box, be there nothing on it.
    pub(crate) const fn is_there(&self) -> bool {
        !self.0.is_empty()
    }

    /// What is written for a number.
    pub(crate) fn name_of(&self, number: i64) -> String {
        let mut boxes = self.0.iter();
        let name = boxes.find_map(|captions| captions.name_of(number));
        let name = name.or_else(|| self.name_of_others());
        name.unwrap_or_else(|| number.to_string())
    }

    /// The name of a number, or that of all others, if it has either.
    pub(crate) fn label(&self, number: i32) -> Option<String> {
        let own = self.names().into_iter().find(|&(other, _)| other == number);
        let own = own.map(|(_, name)| name.to_owned());
        own.or_else(|| self.name_of_others())
    }

    /// The number that is called something.
    pub(crate) fn number_of(&self, name: &str) -> Option<i32> {
        let name = softened(name);
        self.0.iter().find_map(|captions| captions.number_of(&name))
    }

    /// What numbers are called that have no name of their own.
    pub(super) fn name_of_others(&self) -> Option<String> {
        let mut others = self
            .0
            .iter()
            .filter_map(|captions| captions.others.as_ref());
        others.next().map(|name| hardened(name))
    }

    /// The names of all numbers that clients can have, each once.
    pub(super) fn names(&self) -> Vec<(i32, &'a str)> {
        let mut all: Vec<(i32, &str)> = Vec::new();
        for (number, name) in self.0.iter().flat_map(|captions| &captions.names) {
            if let Ok(number) = i32::try_from(*number)
                && all.iter().all(|&(other, _)| other != number)
            {
                all.push((number, name));
            }
        }
        all
    }
}

/// The number at the beginning of a line, which has nothing else before the name.
fn number_in(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|_| is_number)
}

const fn is_blank(character: char) -> bool {
    character <= ' '
}

fn hardened(name: &str) -> String {
    name.replace(' ', HARD_SPACE)
}

fn softened(name: &str) -> String {
    name.replace(HARD_SPACE, " ")
}

#[cfg(test)]
mod tests {
    use super::{Captions, Naming};

    #[test]
    fn only_lines_with_a_number_and_a_name_say_anything() {
        let captions = Captions::new("2=due\nciao\n 3=tre\n+4=x\n1=\n2=two\r\n _ = a = b ", 0);
        assert_eq!(captions.tidy(), "1=\n2=two\n_=a = b");
    }

    #[test]
    fn the_first_box_that_has_a_name_says_it() {
        let first = Captions::new("1=uno\n2=2", 0);
        let second = Captions::new("1=one\n2=two words\n_=many", 0);
        let naming = Naming::of([&first, &second]);
        assert_eq!(naming.name_of(1), "uno");
        assert_eq!(naming.name_of(2), "two\u{a0}words");
        assert_eq!(naming.name_of(9), "many");
        assert_eq!(naming.number_of("ONE"), Some(1));
        assert_eq!(naming.number_of("two\u{a0}WORDS"), Some(2));
        assert_eq!(naming.number_of("many"), None);
    }

    #[test]
    fn a_box_about_a_column_says_nothing_about_the_variable() {
        let captions = Captions::new("1=uno", 2);
        assert!(!Naming::of([&captions]).is_there());
    }
}
