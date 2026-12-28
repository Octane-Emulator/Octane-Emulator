//! Taking what somebody says apart.
//!
//! The words a trigger waits for can have places in them such as `#(price)`, each of which an extra beside it
//! has a variable for. What is said there is the number of that variable then, for all that the stack does.

use super::letters::{cut, fold, on_one_line};
use super::setup::Matching;
use super::variable::Variable;
use crate::furniture::ItemId;

/// Has what is said in some place be a variable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Catcher {
    /// The name of the place.
    pub name: String,
    /// The box that makes the variable, which goes with what happens.
    pub variable: Option<ItemId>,
    /// Whether what is said is what a number is called, and not the number.
    pub in_words: bool,
}

impl Catcher {
    /// The longest name, in the client's units.
    const LONGEST_NAME: usize = 32;

    /// A name as it is kept. Nothing can be in it that ends it in what is said.
    #[must_use]
    pub fn name(typed: &str) -> String {
        let name = on_one_line(typed.trim());
        let wrapped = || {
            let inner = name.strip_prefix('#')?;
            let in_brackets = inner
                .strip_prefix('(')
                .and_then(|name| name.strip_suffix(')'));
            in_brackets.or_else(|| inner.strip_suffix('#'))
        };
        let inner = wrapped().unwrap_or(&name).replace('#', "");
        cut(inner.trim(), Self::LONGEST_NAME)
    }

    /// The variable, if one is chosen.
    pub(super) fn variable(&self) -> Option<Variable> {
        self.variable.map(Variable::Made)
    }

    /// The name of its place as it is compared, if it has any.
    pub(crate) fn place(&self) -> Option<String> {
        let name = self.name.trim().to_lowercase();
        (!name.is_empty()).then_some(name)
    }
}

/// The words of a trigger, taken apart where there are places in them.
#[derive(Debug, PartialEq, Eq)]
struct Template {
    /// What stands before the first place.
    first: Vec<char>,
    /// The places, and what comes after each.
    places: Vec<(String, Vec<char>)>,
}

impl Template {
    /// The most places there can be. If there are more, the words are taken as they are.
    const MOST_PLACES: usize = 8;

    /// There is nothing to say where one place ends if another follows it at once.
    fn of(words: &str) -> Option<Self> {
        let whole = || Self {
            first: words.chars().collect(),
            places: Vec::new(),
        };
        let mut template = Self {
            first: Vec::new(),
            places: Vec::new(),
        };
        let mut rest = words;
        while let Some((before, name, after)) = next_place(rest) {
            if before.is_empty() && !template.places.is_empty() {
                return None;
            }
            template.follow_with(before);
            template
                .places
                .push((name.trim().to_lowercase(), Vec::new()));
            if template.places.len() > Self::MOST_PLACES {
                return Some(whole());
            }
            rest = after;
        }
        template.follow_with(rest);
        Some(template)
    }

    fn follow_with(&mut self, words: &str) {
        let last = self.places.last_mut().map(|(_, after)| after);
        last.unwrap_or(&mut self.first).extend(words.chars());
    }

    /// What is said in each place, if that is these words from the beginning on, or to the end as well.
    ///
    /// All places but the last end where the words after them come for the first time, and the last goes on as
    /// far as it can.
    fn caught_at(&self, said: &[char], is_whole: bool) -> Option<Vec<String>> {
        let mut rest = after(said, &self.first)?;
        let Some(((_, end), others)) = self.places.split_last() else {
            return (!is_whole || rest.is_empty()).then(Vec::new);
        };
        let mut caught = Vec::new();
        for (_, words) in others {
            let found = spans(rest).find_map(|(one, further)| Some((one, after(further, words)?)));
            let (one, further) = found?;
            caught.push(one.iter().collect());
            rest = further;
        }
        let ends = |(one, further): (&[char], &[char])| {
            let further = after(further, end)?;
            (!is_whole || further.is_empty()).then(|| one.iter().collect())
        };
        caught.push(spans(rest).filter_map(ends).last()?);
        Some(caught)
    }

    /// The same if these words may be anywhere in what is said.
    fn caught(&self, said: &str, is_whole: bool) -> Option<Vec<String>> {
        let said: Vec<char> = said.chars().collect();
        if is_whole {
            return self.caught_at(&said, true);
        }
        let mut rest = Some(&*said);
        while let Some(from) = rest {
            if let Some(caught) = self.caught_at(from, false) {
                return Some(caught);
            }
            rest = from.split_first().map(|(_, rest)| rest);
        }
        None
    }
}

/// What there is of a line from the beginning on, the shortest first, and what comes after it. There is
/// always something of it.
fn spans(said: &[char]) -> impl Iterator<Item = (&[char], &[char])> {
    const ENDS: [char; 5] = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];
    let end = said.iter().position(|letter| ENDS.contains(letter));
    let end = end.unwrap_or(said.len());
    (1..=end).filter_map(|length| said.split_at_checked(length))
}

/// What comes after some words, if it begins with them.
fn after<'a>(said: &'a [char], words: &[char]) -> Option<&'a [char]> {
    let (begins, rest) = said.split_at_checked(words.len())?;
    let letters = begins.iter().zip(words);
    let is_same = letters
        .into_iter()
        .all(|(one, other)| fold(*one) == fold(*other));
    is_same.then_some(rest)
}

/// The next place in some words, `#(name)` or `#name#`: what comes before it, its name, and what comes after.
fn next_place(words: &str) -> Option<(&str, &str, &str)> {
    words.match_indices('#').find_map(|(at, _)| {
        let (before, rest) = words.split_at_checked(at)?;
        let rest = rest.strip_prefix('#')?;
        let in_brackets = || {
            let (name, after) = rest.strip_prefix('(')?.split_once(')')?;
            (!name.is_empty() && !name.contains(['(', '#'])).then_some((name, after))
        };
        let between = || rest.split_once('#').filter(|(name, _)| !name.is_empty());
        let (name, after) = in_brackets().or_else(between)?;
        Some((before, name, after))
    })
}

/// What is said in each of the places of some words, with the name of each, or nothing if it is not these
/// words. Of the places there is something for, `known` has the names, each once.
pub(crate) fn catch(
    words: &str,
    matching: Matching,
    said: &str,
    known: &[String],
) -> Option<Vec<(String, String)>> {
    let words = words.trim();
    let is_something = !said.trim().is_empty();
    if words.is_empty() {
        return match (matching, known) {
            (Matching::Anything, [only]) if is_something => {
                Some(vec![(only.clone(), said.to_owned())])
            }
            _ => None,
        };
    }
    let template = Template::of(words)?;
    let said = if template.places.is_empty() {
        said.trim()
    } else {
        said
    };
    let caught = template.caught(said, matching != Matching::Contains)?;
    let names = template.places.into_iter().map(|(name, _)| name);
    let mut all: Vec<(String, String)> = Vec::new();
    for (name, words) in names.zip(caught) {
        // A place there is nothing for is like words that nobody has said.
        if !known.contains(&name) {
            return None;
        }
        // Of several places of one name the last counts.
        match all.iter_mut().find(|(other, _)| *other == name) {
            Some((_, other)) => *other = words,
            None => all.push((name, words)),
        }
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::{Catcher, Matching, catch};

    fn caught(words: &str, matching: Matching, said: &str) -> Option<Vec<String>> {
        let known = ["a", "b"].map(str::to_owned);
        let caught = catch(words, matching, said, &known)?;
        Some(caught.into_iter().map(|(_, words)| words).collect())
    }

    #[test]
    fn what_is_said_in_a_place_is_caught() {
        let some = |words: &[&str]| Some(words.iter().map(|word| (*word).to_owned()).collect());
        let whole = Matching::Whole;
        assert_eq!(caught("buy #(a)", whole, "BUY 12"), some(&["12"]));
        assert_eq!(
            caught("buy #A# at #b#", whole, "buy x at y at z"),
            some(&["x", "y at z"])
        );
        assert_eq!(caught("buy #(a)", whole, "please buy 12"), None);
        let part = Matching::Contains;
        assert_eq!(
            caught("buy #(a)!", part, "please buy 1! 2! 3"),
            some(&["1! 2"])
        );
        assert_eq!(caught("#(a)-", part, "\n-x-"), some(&["-x"]));
    }

    #[test]
    fn places_that_follow_each_other_or_that_nothing_is_for_catch_nothing() {
        assert_eq!(caught("#(a)#(b)", Matching::Whole, "xy"), None);
        assert_eq!(caught("#(a) #(c)", Matching::Whole, "x y"), None);
    }

    #[test]
    fn nothing_but_one_place_is_all_that_is_said() {
        let known = ["a".to_owned()];
        let all = catch("", Matching::Anything, " ciao ", &known);
        assert_eq!(all, Some(vec![("a".to_owned(), " ciao ".to_owned())]));
        assert_eq!(caught("", Matching::Anything, "ciao"), None);
    }

    #[test]
    fn a_name_has_nothing_in_it_that_would_end_it() {
        let names = [
            "#(prezzo)",
            "# prezzo #",
            " #prezzo ",
            "pre#zzo",
            "prezzo\t",
        ];
        for name in names {
            assert_eq!(Catcher::name(name), "prezzo");
        }
        assert_eq!(Catcher::name("##"), "");
    }
}
