//! What boxes that do something with tables are written down as, by clients and in the database alike.

use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{
    Address, Amount, Bookmark, Criterion, Handling, Layout, Owned, Share, State, Survey,
    TableLimits, Upkeep, Which,
};
use crate::furniture::ItemId;
use crate::furniture::wired::setup::Quantifier;
use crate::furniture::wired::variable::{Described, Holder, Order};

/// The numbers of a row by their columns, in the order they were written.
#[derive(Debug, Clone, Default)]
struct Inputs(Vec<(i32, Amount)>);

impl Serialize for Inputs {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (column, amount) in &self.0 {
            map.serialize_entry(column, amount)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Inputs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct InOrder;

        impl<'de> Visitor<'de> for InOrder {
            type Value = Inputs;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("the numbers of a row by their columns")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Inputs, A::Error> {
                let mut inputs = Vec::new();
                while let Some(input) = map.next_entry()? {
                    inputs.push(input);
                }
                Ok(Inputs(inputs))
            }
        }

        deserializer.deserialize_map(InOrder)
    }
}

/// A variable of the room as clients list it on the forms of these boxes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::furniture::wired) struct Listing {
    item_id: i32,
    name: String,
    variable_type: i32,
    value_shape: &'static str,
    array_format: &'static str,
    array_mode: &'static str,
    max_entries: u16,
    fields: Vec<ListedColumn>,
    permanent: bool,
    writable: bool,
    has_value: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedColumn {
    id: i32,
    name: String,
    order: i32,
    text_connected: bool,
}

impl Listing {
    fn of(variable: &Described<'_>) -> Self {
        let table = variable.table();
        let [value_shape, array_format, array_mode] = Layout::words(table);
        let columns = table.map_or(&[][..], |table| &table.columns);
        let columns = (0..).zip(columns).map(|(order, column)| ListedColumn {
            id: column.number,
            name: column.name.clone(),
            order,
            text_connected: variable.has_names_in(column.number),
        });
        Self {
            item_id: variable.id().get(),
            name: variable.name().to_owned(),
            variable_type: variable.holder().number_on_a_table(),
            value_shape,
            array_format,
            array_mode,
            max_entries: table.map_or(0, |table| table.most),
            fields: columns.collect(),
            permanent: variable.is_kept(),
            writable: !variable.is_read_only(),
            has_value: variable.has_number() || table.is_some(),
        }
    }

    /// All that boxes make, by what has them and by name. How far somebody is with a quest is none of these.
    pub(in crate::furniture::wired) fn all(variables: &[Described<'_>]) -> Vec<Self> {
        let made = variables.iter();
        let made = made.filter(|known| known.is_its_own() && !known.is_unnamed());
        let mut all: Vec<Self> = made.map(Self::of).collect();
        all.sort_by_cached_key(|own| {
            let name = own.name.to_uppercase().to_lowercase();
            (own.variable_type, name, own.item_id)
        });
        all
    }
}

/// How many tables such a box can be about at once, as it stands in the database. Nobody reads it there.
const USUAL_TABLES: usize = 50;

/// What is on a form beside what the box is set to.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    variable_definitions: Vec<Listing>,
    max_owners_per_execution: usize,
    metadata_version: i32,
}

impl Default for Notes {
    fn default() -> Self {
        Self::new(Vec::new(), USUAL_TABLES)
    }
}

impl Notes {
    const fn new(variable_definitions: Vec<Listing>, tables: usize) -> Self {
        Self {
            variable_definitions,
            max_owners_per_execution: tables,
            metadata_version: 1,
        }
    }
}

/// What an effect that does something with rows is written down as.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct UpkeepText {
    variable_type: i32,
    variable_item_id: i32,
    operation: i32,
    owner_source: i32,
    delay: i32,
    first_index: Address,
    second_index: Address,
    field_inputs: Inputs,
    item_ids: Vec<i32>,
    #[serde(flatten, skip_deserializing)]
    notes: Notes,
}

/// What a condition on tables is.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SurveyText {
    variable_type: i32,
    variable_item_id: i32,
    owner_source: i32,
    condition_mode: i32,
    search_scope: i32,
    criteria_mode: i32,
    result_mode: i32,
    state_check: i32,
    state_comparison: i32,
    quantifier: i32,
    index: Address,
    criteria: Vec<Criterion>,
    result_reference: Amount,
    state_reference: Amount,
    item_ids: Vec<i32>,
    #[serde(flatten, skip_deserializing)]
    notes: Notes,
}

/// What an extra that marks a row is.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct BookmarkText {
    variable_type: i32,
    variable_item_id: i32,
    context_variable_item_id: i32,
    owner_source: i32,
    capture_mode: i32,
    find_direction: i32,
    criteria_mode: i32,
    index: Address,
    criteria: Vec<Criterion>,
    item_ids: Vec<i32>,
    #[serde(flatten, skip_deserializing)]
    notes: Notes,
}

impl Default for UpkeepText {
    fn default() -> Self {
        Self::of(&Upkeep::default(), 0)
    }
}

impl Default for SurveyText {
    fn default() -> Self {
        Self::of(&Survey::default())
    }
}

impl Default for BookmarkText {
    fn default() -> Self {
        Self::of(&Bookmark::default())
    }
}

fn number(item: Option<ItemId>) -> i32 {
    item.map_or(0, ItemId::get)
}

fn numbered(number: i32) -> Option<ItemId> {
    (number > 0).then(|| ItemId::new(number))
}

fn numbers(items: &[ItemId]) -> Vec<i32> {
    items.iter().map(|item| item.get()).collect()
}

/// Some pieces, each once.
fn items(numbers: &[i32]) -> Vec<ItemId> {
    let mut items = Vec::new();
    for &number in numbers {
        let item = ItemId::new(number);
        if !items.contains(&item) {
            items.push(item);
        }
    }
    items
}

/// As many as there can be columns, each written as simply as can be.
fn criteria(written: Vec<Criterion>) -> Vec<Criterion> {
    let criteria = written.into_iter().take(Layout::MOST_COLUMNS);
    criteria.map(Criterion::settled).collect()
}

fn owned(of: i32, variable: i32, source: i32) -> Owned {
    Owned::new(Holder::on_a_table(of), numbered(variable), source)
}

impl UpkeepText {
    fn of(own: &Upkeep, delay: i32) -> Self {
        Self {
            variable_type: own.table.of.number_on_a_table(),
            variable_item_id: number(own.table.variable),
            operation: own.handling.number(),
            owner_source: own.table.source,
            delay,
            first_index: own.first.clone(),
            second_index: own.second.clone(),
            field_inputs: Inputs(own.numbers.clone()),
            item_ids: numbers(&own.items),
            notes: Notes::default(),
        }
    }
}

impl SurveyText {
    fn of(own: &Survey) -> Self {
        Self {
            variable_type: own.table.of.number_on_a_table(),
            variable_item_id: number(own.table.variable),
            owner_source: own.table.source,
            condition_mode: own.is_about_state.into(),
            search_scope: own.is_about_one.into(),
            criteria_mode: own.is_any_enough.into(),
            result_mode: own.share.number(),
            state_check: own.state.number(),
            state_comparison: own.order.number(),
            quantifier: (own.quantifier == Quantifier::Any).into(),
            index: own.place.clone(),
            criteria: own.criteria.clone(),
            result_reference: own.count.clone(),
            state_reference: own.with.clone(),
            item_ids: numbers(&own.items),
            notes: Notes::default(),
        }
    }
}

impl BookmarkText {
    fn of(own: &Bookmark) -> Self {
        Self {
            variable_type: own.table.of.number_on_a_table(),
            variable_item_id: number(own.table.variable),
            context_variable_item_id: number(own.name),
            owner_source: own.table.source,
            capture_mode: own.is_search.into(),
            find_direction: own.which.number(),
            criteria_mode: own.is_any_enough.into(),
            index: own.place.clone(),
            criteria: own.criteria.clone(),
            item_ids: numbers(&own.items),
            notes: Notes::default(),
        }
    }
}

/// How long the text of such a box can be, in bytes.
const LONGEST: usize = 32_768;

/// What a text says, if it is that of such a box.
fn read<T: for<'de> Deserialize<'de>>(text: &str) -> Option<T> {
    let is_one = text.starts_with('{') && text.len() <= LONGEST;
    serde_json::from_str(text).ok().filter(|_| is_one)
}

fn plain(text: &impl Serialize) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

impl Upkeep {
    /// What was written down of such an effect, and how long it waits, if it is one.
    #[must_use]
    pub fn read(text: &str) -> Option<(Self, i32)> {
        let text: UpkeepText = read(text)?;
        let own = Self {
            table: owned(text.variable_type, text.variable_item_id, text.owner_source),
            handling: Handling::of(text.operation).unwrap_or_default(),
            first: text.first_index.settled(),
            second: text.second_index.settled(),
            numbers: Self::settled(text.field_inputs.0),
            items: items(&text.item_ids),
        };
        Some((own, text.delay))
    }

    /// The numbers of a row as they are kept.
    fn settled(numbers: Vec<(i32, Amount)>) -> Vec<(i32, Amount)> {
        let numbers = numbers.into_iter().filter(|(column, _)| *column > 0);
        let numbers = numbers.take(Layout::MOST_COLUMNS);
        numbers
            .map(|(column, amount)| (column, amount.settled()))
            .collect()
    }

    /// Whether each of them says something.
    pub(in crate::furniture::wired) fn has_all_numbers(&self) -> bool {
        self.numbers.len() <= Layout::MOST_COLUMNS
            && self
                .numbers
                .iter()
                .all(|(column, amount)| *column > 0 && amount.says_something())
    }

    /// The same as somebody has typed it, whether it makes any sense or not.
    pub(in crate::furniture::wired) fn typed(text: &str) -> Option<Self> {
        let text: UpkeepText = read(text)?;
        Some(Self {
            table: Owned {
                variable: Some(ItemId::new(text.variable_item_id)),
                ..Owned::default()
            },
            first: text.first_index,
            second: text.second_index,
            numbers: text.field_inputs.0,
            ..Self::default()
        })
    }

    /// The same with everything written as simply as can be.
    pub(in crate::furniture::wired) fn simplified(self) -> Self {
        Self {
            first: self.first.settled(),
            second: self.second.settled(),
            numbers: Self::settled(self.numbers),
            ..self
        }
    }

    /// What it is written down as, if it waits for so long.
    #[must_use]
    pub fn text(&self, delay: i32) -> String {
        plain(&UpkeepText::of(self, delay))
    }

    /// The same for its form, with the variables there are.
    pub(in crate::furniture::wired) fn on_a_form(
        &self,
        delay: i32,
        known: &[Described<'_>],
        limits: TableLimits,
    ) -> String {
        written(&UpkeepText {
            notes: Notes::new(Listing::all(known), limits.tables),
            ..UpkeepText::of(self, delay)
        })
    }
}

impl Survey {
    /// What was written down of such a condition, if it is one.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let text: SurveyText = read(text)?;
        Some(Self {
            table: owned(text.variable_type, text.variable_item_id, text.owner_source),
            is_about_state: text.condition_mode == 1,
            is_about_one: text.search_scope == 1,
            place: text.index.settled(),
            criteria: criteria(text.criteria),
            is_any_enough: text.criteria_mode == 1,
            share: Share::of(text.result_mode),
            count: text.result_reference.settled(),
            state: State::of(text.state_check),
            order: Order::of(text.state_comparison),
            with: text.state_reference.settled(),
            quantifier: if text.quantifier == 1 {
                Quantifier::Any
            } else {
                Quantifier::All
            },
            items: items(&text.item_ids),
        })
    }

    /// The same as somebody has typed it, whether it makes any sense or not.
    pub(in crate::furniture::wired) fn typed(text: &str) -> Option<Self> {
        let text: SurveyText = read(text)?;
        Some(Self {
            table: Owned {
                variable: Some(ItemId::new(text.variable_item_id)),
                ..Owned::default()
            },
            place: text.index,
            criteria: text.criteria,
            count: text.result_reference,
            with: text.state_reference,
            ..Self::default()
        })
    }

    /// The same with everything written as simply as can be.
    pub(in crate::furniture::wired) fn simplified(self) -> Self {
        Self {
            place: self.place.settled(),
            criteria: criteria(self.criteria),
            count: self.count.settled(),
            with: self.with.settled(),
            ..self
        }
    }

    /// What it is written down as.
    #[must_use]
    pub fn text(&self) -> String {
        plain(&SurveyText::of(self))
    }

    /// The same for its form, with the variables there are.
    pub(in crate::furniture::wired) fn on_a_form(
        &self,
        known: &[Described<'_>],
        limits: TableLimits,
    ) -> String {
        written(&SurveyText {
            notes: Notes::new(Listing::all(known), limits.tables),
            ..SurveyText::of(self)
        })
    }
}

impl Bookmark {
    /// What was written down of such an extra, if it is one.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let text: BookmarkText = read(text)?;
        Some(Self {
            table: owned(text.variable_type, text.variable_item_id, text.owner_source),
            name: numbered(text.context_variable_item_id),
            is_search: text.capture_mode == 1,
            place: text.index.settled(),
            criteria: criteria(text.criteria),
            is_any_enough: text.criteria_mode == 1,
            which: Which::of(text.find_direction),
            items: items(&text.item_ids),
        })
    }

    /// The same as somebody has typed it, whether it makes any sense or not.
    pub(in crate::furniture::wired) fn typed(text: &str) -> Option<Self> {
        let text: BookmarkText = read(text)?;
        Some(Self {
            table: Owned {
                variable: Some(ItemId::new(text.variable_item_id)),
                ..Owned::default()
            },
            name: Some(ItemId::new(text.context_variable_item_id)),
            place: text.index,
            criteria: text.criteria,
            ..Self::default()
        })
    }

    /// The same with everything written as simply as can be.
    pub(in crate::furniture::wired) fn simplified(self) -> Self {
        Self {
            place: self.place.settled(),
            criteria: criteria(self.criteria),
            ..self
        }
    }

    /// What it is written down as.
    #[must_use]
    pub fn text(&self) -> String {
        plain(&BookmarkText::of(self))
    }

    /// The same for its form, with the variables there are.
    pub(in crate::furniture::wired) fn on_a_form(
        &self,
        known: &[Described<'_>],
        limits: TableLimits,
    ) -> String {
        written(&BookmarkText {
            notes: Notes::new(Listing::all(known), limits.tables),
            ..BookmarkText::of(self)
        })
    }
}

/// Something as the reference implementation writes it for clients, which leaves out signs that mean something to
/// browsers.
pub(in crate::furniture::wired) fn written(what: &impl Serialize) -> String {
    let text = plain(what);
    let mut written = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '<' => written.push_str(r"\u003c"),
            '>' => written.push_str(r"\u003e"),
            '&' => written.push_str(r"\u0026"),
            '=' => written.push_str(r"\u003d"),
            '\'' => written.push_str(r"\u0027"),
            '\u{2028}' => written.push_str(r"\u2028"),
            '\u{2029}' => written.push_str(r"\u2029"),
            _ => written.push(sign),
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use super::{Bookmark, Survey, Upkeep};

    #[test]
    fn what_is_written_down_is_read_again() {
        let text = r#"{"variableType":2,"variableItemId":9,"operation":1,"ownerSource":200,"delay":3,"firstIndex":{"mode":0,"value":2},"fieldInputs":{"4":{"mode":0,"value":"7"},"2":{"mode":1,"variableItemId":5}},"itemIds":[7,7,8]}"#;
        let read = Upkeep::read(text);
        let again = read.as_ref().map(|(own, delay)| own.text(*delay));
        assert_eq!(again.and_then(|again| Upkeep::read(&again)), read);
        let columns = read.map(|(own, _)| own.numbers.iter().map(|n| n.0).collect());
        assert_eq!(columns, Some(vec![4, 2]));

        let picks: Vec<String> = (1..=40).map(|item| item.to_string()).collect();
        let many = Upkeep::read(&format!(r#"{{"itemIds":[{}]}}"#, picks.join(",")));
        let count = many.map(|(own, _)| own.items.len());
        assert_eq!(count, Some(40), "a hotel may let one pick more than most");

        let survey = Survey::default();
        assert_eq!(Survey::read(&survey.text()), Some(survey));
        let mark = Bookmark::default();
        assert_eq!(Bookmark::read(&mark.text()), Some(mark));
        assert_eq!(Bookmark::read("[]"), None);
    }
}
