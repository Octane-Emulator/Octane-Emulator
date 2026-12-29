//! What staff want changed, as clients write it down, and whether that can be.

use crate::gamedata::tree::{Fields, Tree};
use crate::soundboard::trim;

/// The most squares a piece takes either way.
const LARGEST: i32 = 64;
/// The highest it can be.
const HIGHEST: f64 = 99.99;

/// Something of a piece that can be changed in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    /// What clients call it.
    field: &'static str,
    /// What the table does.
    name: &'static str,
    takes: Takes,
}

/// What can be in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Takes {
    /// A text no longer than this, in UTF-16 units.
    Text(usize),
    /// A letter, or a few.
    Sort,
    /// What it behaves like.
    Behaviour,
    /// A number no larger than this.
    Number(i32),
    Height,
    Flag,
}

impl Column {
    /// What the table calls it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    const fn new(field: &'static str, name: &'static str, takes: Takes) -> Self {
        Self { field, name, takes }
    }
}

const COLUMNS: [Column; 23] = [
    Column::new("publicName", "public_name", Takes::Text(56)),
    Column::new("spriteId", "sprite_id", Takes::Number(i32::MAX)),
    Column::new("type", "type", Takes::Sort),
    Column::new("width", "width", Takes::Number(LARGEST)),
    Column::new("length", "length", Takes::Number(LARGEST)),
    Column::new("stackHeight", "stack_height", Takes::Height),
    Column::new("allowStack", "allow_stack", Takes::Flag),
    Column::new("allowWalk", "allow_walk", Takes::Flag),
    Column::new("allowSit", "allow_sit", Takes::Flag),
    Column::new("allowLay", "allow_lay", Takes::Flag),
    Column::new("allowGift", "allow_gift", Takes::Flag),
    Column::new("allowTrade", "allow_trade", Takes::Flag),
    Column::new("allowRecycle", "allow_recycle", Takes::Flag),
    Column::new(
        "allowMarketplaceSell",
        "allow_marketplace_sell",
        Takes::Flag,
    ),
    Column::new("allowInventoryStack", "allow_inventory_stack", Takes::Flag),
    Column::new("interactionType", "interaction_type", Takes::Behaviour),
    Column::new(
        "interactionModesCount",
        "interaction_modes_count",
        Takes::Number(100),
    ),
    Column::new("vendingIds", "vending_ids", Takes::Text(255)),
    Column::new("customparams", "customparams", Takes::Text(256)),
    Column::new("effectIdMale", "effect_id_male", Takes::Number(i32::MAX)),
    Column::new(
        "effectIdFemale",
        "effect_id_female",
        Takes::Number(i32::MAX),
    ),
    Column::new("clothingOnWalk", "clothing_on_walk", Takes::Text(255)),
    Column::new("multiheight", "multiheight", Takes::Text(50)),
];

/// What is to be in a column.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A number.
    Number(i32),
    /// How high something is.
    Height(f64),
    /// A text.
    Text(String),
}

/// A column, and what is to be in it.
pub type Change = (Column, Value);

/// What makes no sense, which clients are told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Odd {
    /// This is wrong with it.
    Told(String),
    /// Nobody is told anything.
    Unheard,
}

impl From<String> for Odd {
    fn from(why: String) -> Self {
        Self::Told(why)
    }
}

impl From<&str> for Odd {
    fn from(why: &str) -> Self {
        Self::Told(why.to_owned())
    }
}

/// A text that has fields in it.
fn fields_of(text: &str) -> Result<Fields, Odd> {
    match Tree::read(text) {
        Ok(Tree::Fields(fields)) => Ok(fields),
        _ => Err("Invalid JSON data".into()),
    }
}

/// Reads what is to be changed in the database. `behaviours` are those there are.
///
/// # Errors
///
/// [`Odd`] when it cannot be.
pub fn changes(text: &str, behaviours: &[&str]) -> Result<Vec<Change>, Odd> {
    let fields = fields_of(text)?;
    if fields.iter().next().is_none() {
        return Err("No fields to update".into());
    }
    let mut changes = Vec::new();
    for (field, value) in fields.iter() {
        let Some(&column) = COLUMNS.iter().find(|column| column.field == field) else {
            continue;
        };
        let read = Some(value).filter(|value| value.is_plain());
        let read = read.and_then(|value| fitting(column.takes, value));
        let mut read = read.ok_or_else(|| format!("Invalid value for {field}"))?;
        if let (Takes::Behaviour, Value::Text(name)) = (column.takes, &mut read) {
            let plain = trim(name).to_lowercase();
            if !plain.is_empty() && !behaviours.contains(&plain.as_str()) {
                let why =
                    format!("Unknown interaction type: {name} (no class is registered for it)");
                return Err(why.into());
            }
            *name = plain;
        }
        changes.push((column, read));
    }
    if changes.is_empty() {
        return Err("No valid fields to update".into());
    }
    Ok(changes)
}

fn fitting(takes: Takes, value: &Tree) -> Option<Value> {
    let text = |longest: usize| match value {
        Tree::Text(text) => (text.encode_utf16().count() <= longest).then(|| text.clone()),
        _ => None,
    };
    match takes {
        Takes::Text(longest) => text(longest).map(Value::Text),
        Takes::Behaviour => text(500).map(Value::Text),
        Takes::Sort => {
            let is_sort = |sort: &String| {
                !sort.is_empty() && sort.bytes().all(|letter| letter.is_ascii_lowercase())
            };
            text(3).filter(is_sort).map(Value::Text)
        }
        Takes::Number(most) => {
            let number = value.whole().filter(|number| (0..=most).contains(number));
            number.map(Value::Number)
        }
        Takes::Height => {
            let height = value
                .number()
                .filter(|height| (0.0..=HIGHEST).contains(height));
            height.map(Value::Height)
        }
        Takes::Flag => {
            let is = match value {
                Tree::Flag(is) => *is,
                Tree::Number(_) => match value.whole()? {
                    0 => false,
                    1 => true,
                    _ => return None,
                },
                Tree::Text(text) => match text.as_str() {
                    "0" => false,
                    "1" => true,
                    _ => return None,
                },
                _ => return None,
            };
            Some(Value::Text(u8::from(is).to_string()))
        }
    }
}

/// What is to be changed of a piece in the client's files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// Another name.
    pub name: Option<String>,
    /// Another description.
    pub description: Option<String>,
    /// Sizes and the like, each as it is written there.
    pub structure: Vec<(String, String)>,
}

impl Draft {
    /// Reads it, for the piece with this number.
    ///
    /// # Errors
    ///
    /// [`Odd`] when it makes no sense.
    pub fn read(piece: i32, text: &str) -> Result<Self, Odd> {
        let fields = fields_of(text)?;
        if piece <= 0 {
            return Err("Invalid item ID".into());
        }
        let text = |name| match fields.get(name).map(Tree::text) {
            Some(None) => Err(Odd::Unheard),
            Some(text) => Ok(text),
            None => Ok(None),
        };
        let draft = Self {
            name: text("name")?,
            description: text("description")?,
            structure: fields.get("structure").map_or(Ok(Vec::new()), structure)?,
        };
        if !draft.has_texts() && draft.structure.is_empty() {
            return Err("No name, description or structure provided".into());
        }
        Ok(draft)
    }

    /// Whether it is to be called otherwise, or something else said of it.
    #[must_use]
    pub const fn has_texts(&self) -> bool {
        self.name.is_some() || self.description.is_some()
    }
}

fn structure(value: &Tree) -> Result<Vec<(String, String)>, Odd> {
    let Tree::Fields(fields) = value else {
        return Err("structure must be an object".into());
    };
    let written = |(name, value): (&str, &Tree)| {
        let number = || value.number().filter(|_| matches!(value, Tree::Number(_)));
        let text = match (name, value) {
            ("xdim" | "ydim", _) => number()
                .filter(|size| size.fract() == 0.0 && (1.0..=f64::from(LARGEST)).contains(size))
                .map(|size| format!("{size:.0}")),
            ("height", _) => number()
                .filter(|height| (0.0..=HIGHEST).contains(height))
                .map(|height| {
                    if height.fract() == 0.0 {
                        format!("{:.0}", height.abs())
                    } else {
                        format!("{:?}", (height * 100.0).round() / 100.0)
                    }
                }),
            ("canstandon" | "cansiton" | "canlayon", Tree::Flag(is)) => Some(is.to_string()),
            _ => None,
        };
        let text = text.ok_or_else(|| format!("Invalid structure value for {name}"))?;
        Ok((name.to_owned(), text))
    };
    fields.iter().map(written).collect()
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "these are tests")]
mod tests {
    use super::*;

    fn why<T: std::fmt::Debug>(answer: Result<T, Odd>) -> String {
        match answer {
            Err(Odd::Told(why)) => why,
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn what_fits_is_changed_and_what_does_not_is_said() {
        let read = |text: &str| changes(text, &["gate"]);
        let some = read(
            r#"{"x":1,"width":"3","stackHeight":"1.5d","allowSit":true,"interactionType":" GATE "}"#,
        );
        let some = some.unwrap();
        let some: Vec<_> = some
            .iter()
            .map(|(column, value)| (column.name(), value))
            .collect();
        let text = |text: &str| Value::Text(text.to_owned());
        assert_eq!(
            some,
            [
                ("width", &Value::Number(3)),
                ("stack_height", &Value::Height(1.5)),
                ("allow_sit", &text("1")),
                ("interaction_type", &text("gate")),
            ]
        );
        assert_eq!(why(read("{}")), "No fields to update");
        assert_eq!(why(read("[]")), "Invalid JSON data");
        assert_eq!(
            why(read(r#"{"itemName":"x"}"#)),
            "No valid fields to update"
        );
        assert_eq!(why(read(r#"{"width":65}"#)), "Invalid value for width");
        assert_eq!(why(read(r#"{"type":"S"}"#)), "Invalid value for type");
        assert_eq!(why(read(r#"{"allowSit":2}"#)), "Invalid value for allowSit");
        assert_eq!(
            why(read(r#"{"interactionType":"Door"}"#)),
            "Unknown interaction type: Door (no class is registered for it)"
        );
    }

    #[test]
    fn sizes_are_written_as_the_files_have_them() {
        let read = |text: &str| Draft::read(1, text);
        let draft = read(r#"{"structure":{"xdim":2.0,"height":1.256,"canlayon":false}}"#).unwrap();
        let some: Vec<_> = draft
            .structure
            .iter()
            .map(|(_, value)| value.as_str())
            .collect();
        assert_eq!(some, ["2", "1.26", "false"]);
        assert_eq!(
            why(read(r#"{"structure":{"ydim":0}}"#)),
            "Invalid structure value for ydim"
        );
        assert_eq!(
            why(read(r#"{"structure":null}"#)),
            "structure must be an object"
        );
        assert_eq!(
            why(read("{}")),
            "No name, description or structure provided"
        );
        assert_eq!(read(r#"{"name":null}"#), Err(Odd::Unheard));
        assert_eq!(why(Draft::read(0, "{}")), "Invalid item ID");
        assert_eq!(why(Draft::read(0, "x")), "Invalid JSON data");
    }
}
