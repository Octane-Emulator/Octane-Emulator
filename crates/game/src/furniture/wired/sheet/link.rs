//! What is on the forms of boxes that send something through Links, or have something come out of them.

use super::Sheet;
use crate::furniture::ItemId;
use crate::furniture::wired::link::{Frame, Intake, Letter, MOST_ROWS, Speaker};
use crate::furniture::wired::variable::Variable;

/// The numbers of the sources and of the variables of rows that are not there.
const NOTHING: i32 = 0;
const NO_VARIABLE: &str = "";

impl Sheet {
    pub(super) fn of_links(links: &[ItemId]) -> Self {
        Self {
            picks: links.to_vec(),
            ..Self::default()
        }
    }

    pub(super) fn of_letter(letter: &Letter) -> Self {
        Self {
            text: letter.text.clone(),
            ..Self::with(&letter.links)
        }
        .and(&[letter.is_typed.into()])
    }

    pub(super) fn of_frame(frame: &Frame) -> Self {
        let rows = &frame.rows;
        let numbers = rows.iter().flat_map(|row| {
            [
                row.worth.number(),
                row.number,
                row.what.holder.on_the_wire(),
            ]
        });
        let furni = rows.iter().map(|row| row.what.furni.source.number());
        let users = rows.iter().map(|row| row.what.users.number());
        let variables = rows.iter().map(|row| {
            let variable = row.what.variable.as_ref();
            variable.map_or_else(|| NO_VARIABLE.to_owned(), Variable::to_string)
        });
        let links = [frame.links.source.number()].into_iter();
        Self {
            picks: frame.links.items.clone(),
            second_picks: frame.furni.clone(),
            text: typed(rows.iter().map(|row| (&*row.key, row.worth.text()))),
            numbers: counted(rows.len(), numbers, 3),
            furni_sources: links.chain(filled_up(furni, NOTHING)).collect(),
            user_sources: filled_up(users, NOTHING).collect(),
            variables: filled_up(variables, NO_VARIABLE.to_owned()).collect(),
            ..Self::default()
        }
    }

    pub(super) fn of_intake(intake: &Intake) -> Self {
        let rows = &intake.rows;
        let variables = rows.iter().map(|row| {
            let variable = row.variable;
            variable.map_or_else(|| NO_VARIABLE.to_owned(), |id| id.get().to_string())
        });
        Self {
            text: typed(rows.iter().map(|row| (&*row.key, &*row.place))),
            numbers: counted(rows.len(), rows.iter().map(|row| row.is_variable.into()), 1),
            variables: filled_up(variables, NO_VARIABLE.to_owned()).collect(),
            ..Self::of_links(&intake.links)
        }
    }

    pub(super) fn of_speaker(speaker: &Speaker) -> Self {
        Self::of_links(&speaker.links).and(&[speaker.messages.into(), speaker.frames.into()])
    }
}

/// What is typed on the form for some rows: a key and something else for each.
fn typed<'a>(rows: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let rows: Vec<(&str, &str)> = rows.collect();
    let text = serde_json::to_string(&rows).unwrap_or_default();
    // These two ends of lines are written out for clients that would otherwise stop there.
    text.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// How many rows there are, and then so many numbers for each there can be.
fn counted(rows: usize, numbers: impl Iterator<Item = i32>, in_a_row: usize) -> Vec<i32> {
    let count = i32::try_from(rows).unwrap_or(i32::MAX);
    let numbers = numbers.chain(std::iter::repeat(NOTHING));
    let numbers = numbers.take(MOST_ROWS * in_a_row);
    std::iter::once(count).chain(numbers).collect()
}

/// Something for each row there is, and this for each there is not.
fn filled_up<T: Clone>(rows: impl Iterator<Item = T>, otherwise: T) -> impl Iterator<Item = T> {
    rows.chain(std::iter::repeat(otherwise)).take(MOST_ROWS)
}
