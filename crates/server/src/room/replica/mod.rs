//! A room that is made after another, with all that is in it.
//!
//! What the other earned, and whose it is, stays behind: its score, those with rights, its guild, its promotion and
//! its pets. So does what there are only so many of.

pub(crate) mod table;

/// A room that has been made after another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replica {
    /// Its number.
    pub room: i32,
    /// How many pieces of furniture are in it.
    pub pieces: usize,
    /// How many bots.
    pub bots: u64,
}

use std::collections::HashMap;

/// A room that newcomers can begin with, made after one there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// Its number among those.
    pub template: i32,
    /// How many pieces of furniture it has.
    pub pieces: u64,
    /// How many the room has that it does not.
    pub left_out: u64,
}

/// What a field of a wired box is called that has the number of a piece of furniture.
const PIECES: [&str; 10] = [
    "item",
    "furni",
    "chest",
    "contract",
    "variable",
    "picked",
    "selected",
    "secondary",
    "target",
    "audience",
];

/// What it is called when it has the number of something else after all.
const OTHERS: [&str; 7] = [
    "base",
    "hand",
    "sprite",
    "inventory",
    "cached",
    "group",
    "type_id",
];

/// What the field of one is called that says which user has set it, and has to be allowed what it does.
const AUTHOR: &str = "configuredbyuserid";

/// What goes before the number of the piece that a variable is kept by.
const VARIABLES: [&str; 6] = ["custom:", "user:", "furni:", "room:", "ctx:", ""];

/// What a field is called without the number that it has if it is the second of its sort.
fn unnumbered(field: &str) -> &str {
    field.trim_end_matches(|letter: char| letter.is_ascii_digit())
}

/// Whether a field of this name says which variables, rather than what they are called.
fn names_variables(field: &str) -> bool {
    let field = unnumbered(field);
    let ends = |ends: &[&str]| ends.iter().any(|end| field.ends_with(end));
    ends(&["token", "tokens"]) || (field.contains("variable") && ends(&["id", "ids", "variables"]))
}

/// Whether a field of this name has the numbers of furniture.
fn names_pieces(field: &str) -> bool {
    let field = unnumbered(field);
    (field.ends_with("id") || field.ends_with("ids"))
        && field != "typeid"
        && !OTHERS.iter().any(|other| field.contains(other))
        && PIECES.iter().any(|piece| field.contains(piece))
}

/// The variable that is kept by the copy, if this is one that is kept by a piece there is a copy of.
fn other_variable(token: &str, copies: &HashMap<i32, i32>) -> Option<String> {
    VARIABLES.iter().find_map(|before| {
        let number = token.strip_prefix(before)?;
        let is_number =
            (1..=10).contains(&number.len()) && number.bytes().all(|digit| digit.is_ascii_digit());
        let number = number.parse().ok().filter(|_| is_number)?;
        copies
            .get(&number)
            .filter(|_| number > 0)
            .map(|copy| format!("{before}{copy}"))
    })
}

/// The number of the copy, if this is that of a piece there is a copy of.
fn other_piece(number: &str, copies: &HashMap<i32, i32>) -> Option<String> {
    // It may have been written as one with a point.
    let number: f64 = number.parse().ok()?;
    let is_whole = number.fract() == 0.0 && number >= 1.0 && number <= f64::from(i32::MAX);
    let number: i32 = format!("{number:.0}").parse().ok().filter(|_| is_whole)?;
    copies.get(&number).map(i32::to_string)
}

/// Where in what is written a text ends that begins at the front, with both its marks.
fn end_of_text(rest: &str) -> usize {
    let mut is_escaped = false;
    for (at, sign) in rest.char_indices().skip(1) {
        match sign {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return at.saturating_add(1),
            _ => {}
        }
    }
    rest.len()
}

/// Has what a wired box remembers say the copies of the furniture it says, given which piece is a copy of which.
/// `None` when it says none of them.
///
/// Only the numbers change. A number that is that of a piece by chance, such as a delay, is told apart by the name of
/// its field. Whoever has set a box is whoever has the copies, or it would go on doing what only the other may.
pub(crate) fn repointed(data: &str, copies: &HashMap<i32, i32>, owner: i32) -> Option<String> {
    let is_json = data.trim_start().starts_with(['{', '[']);
    if !is_json || serde_json::from_str::<serde_json::Value>(data).is_err() {
        return None;
    }
    let mut written = String::with_capacity(data.len());
    let mut has_changed = false;
    // The name of the field that each object or list one is in goes by. What is in a list goes by that of the list.
    let mut fields: Vec<String> = vec![String::new()];
    let mut rest = data;
    while let Some(sign) = rest.chars().next() {
        let field = fields.last().map_or("", String::as_str);
        let (length, other) = match sign {
            '"' => {
                let length = end_of_text(rest);
                let (text, after) = rest.split_at_checked(length).unwrap_or((rest, ""));
                let said: String = serde_json::from_str(text).unwrap_or_default();
                if after.trim_start().starts_with(':') {
                    if let Some(field) = fields.last_mut() {
                        *field = said.to_lowercase();
                    }
                    (length, None)
                } else {
                    let other = other_variable(&said, copies).filter(|_| names_variables(field));
                    (length, other.map(|token| format!("\"{token}\"")))
                }
            }
            '-' | '0'..='9' => {
                let is_over = |sign: char| !matches!(sign, '0'..='9' | '.' | '-' | '+' | 'e' | 'E');
                let length = rest.find(is_over).unwrap_or(rest.len());
                let number = rest.get(..length).unwrap_or_default();
                let other = if field == AUTHOR {
                    Some(owner.to_string())
                } else {
                    other_piece(number, copies).filter(|_| names_pieces(field))
                };
                (length, other)
            }
            _ => {
                match sign {
                    '{' | '[' => fields.push(field.to_owned()),
                    '}' | ']' => drop(fields.pop()),
                    _ => {}
                }
                (sign.len_utf8(), None)
            }
        };
        let (this, after) = rest.split_at_checked(length).unwrap_or((rest, ""));
        has_changed |= other.is_some();
        written.push_str(other.as_deref().unwrap_or(this));
        rest = after;
    }
    has_changed.then_some(written)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::repointed;

    fn after(data: &str) -> Option<String> {
        repointed(data, &HashMap::from([(5, 105), (12, 112)]), 77)
    }

    #[test]
    fn a_box_works_on_the_copies() {
        let data = r#"{"delay":5,"itemIds":[5,6,12],"items":[{"id":5,"itemId":5.0}],"baseItemId":5,"typeId":12}"#;
        let other = r#"{"delay":5,"itemIds":[105,6,112],"items":[{"id":5,"itemId":105}],"baseItemId":5,"typeId":12}"#;
        assert_eq!(after(data).as_deref(), Some(other));
    }

    #[test]
    fn whoever_has_the_copy_has_set_the_box() {
        let data = r#"{"command":":sit","delay":5,"userSource":0,"configuredByUserId":5}"#;
        let other = r#"{"command":":sit","delay":5,"userSource":0,"configuredByUserId":77}"#;
        assert_eq!(after(data).as_deref(), Some(other));
    }

    #[test]
    fn a_variable_is_kept_by_the_copy() {
        let data = r#"{"variableToken":"custom:12","variableIds":["user:5","x:5","5","007"],"variableName":"12","note":"custom:5"}"#;
        let other = r#"{"variableToken":"custom:112","variableIds":["user:105","x:5","105","007"],"variableName":"12","note":"custom:5"}"#;
        assert_eq!(after(data).as_deref(), Some(other));
    }

    #[test]
    fn what_was_picked_second_is_among_the_copies_as_well() {
        let data = r#"{"itemIds2":[12],"intParams":[5],"variableId":"user:5","variableId2":"furni:12","keys":[5]}"#;
        let other = r#"{"itemIds2":[112],"intParams":[5],"variableId":"user:105","variableId2":"furni:112","keys":[5]}"#;
        assert_eq!(after(data).as_deref(), Some(other));
    }

    #[test]
    fn what_says_nothing_of_furniture_stays_as_it_is() {
        for data in [
            "",
            "5;12",
            "{\"itemId\":",
            r#"{"itemId":7}"#,
            r#"{"itemId":"5"}"#,
            r#"{"a \" itemId":[],"message":"\"itemId\":5"}"#,
            "[5,12]",
        ] {
            assert_eq!(after(data), None, "{data}");
        }
    }

    #[test]
    fn a_field_after_a_list_goes_by_its_own_name() {
        let data = r#"{"itemIds":[{"delay":5}],"delay":5,"x":{"targetId":5},"y":12}"#;
        let other = r#"{"itemIds":[{"delay":5}],"delay":5,"x":{"targetId":105},"y":12}"#;
        assert_eq!(after(data).as_deref(), Some(other));
    }
}
