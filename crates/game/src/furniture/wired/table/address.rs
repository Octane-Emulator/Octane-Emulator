//! Saying where in a table something is, and what a number is.
//!
//! These are written the same by clients and in the database, and are kept as they were written: what a box goes by can
//! be there again later.

use serde::{Deserialize, Serialize};

use super::{Layout, is_marked};
use crate::furniture::ItemId;
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::wired::variable::{Holder, Order, Subject, Variable};

/// It is always the same, or goes by a variable.
const FIXED: i32 = 0;
const VARIABLE: i32 = 1;

impl Holder {
    /// The holder with a number as boxes about tables know it. Any there is none for is the room.
    pub(in crate::furniture::wired) const fn on_a_table(number: i32) -> Self {
        match number {
            0 => Self::Furni,
            2 => Self::User,
            3 => Self::Context,
            _ => Self::Room,
        }
    }

    /// The number such boxes know it by, and by which the database knows whose a table is.
    #[must_use]
    pub const fn number_on_a_table(self) -> i32 {
        match self {
            Self::Furni => 0,
            Self::Room => 1,
            Self::User => 2,
            Self::Context => 3,
        }
    }

    /// The number for where whatever this sort of thing is comes from, or the usual one if it cannot come from there.
    pub(crate) fn source(self, number: i32) -> i32 {
        let from = match self {
            Self::Furni => match FurniSource::of(number) {
                Some(FurniSource::SecondPicks) => FurniSource::Picked.number(),
                Some(source) => source.number(),
                None => 0,
            },
            Self::User => match UserSource::of(number) {
                Some(UserSource::Reached) | None => 0,
                Some(source) => source.number(),
            },
            Self::Room | Self::Context => 0,
        };
        // Nothing here brings along somebody who was clicked, but the number stays.
        from
    }
}

/// A variable that is named where a number is wanted, and whose it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    #[serde(rename = "variableType")]
    of: i32,
    #[serde(rename = "variableItemId")]
    item: i32,
    #[serde(rename = "variableToken")]
    name: String,
    #[serde(rename = "variableSource")]
    source: i32,
    /// A row that an extra has marked, and what of it is meant.
    #[serde(rename = "capturePath")]
    mark: String,
}

impl Default for Named {
    fn default() -> Self {
        Self {
            of: Holder::Room.number_on_a_table(),
            item: 0,
            name: String::new(),
            source: 0,
            mark: String::new(),
        }
    }
}

impl Named {
    /// The variable a box makes that something of some sort has, from some source.
    #[must_use]
    pub fn made(of: Holder, item: ItemId, source: i32) -> Self {
        Self {
            of: of.number_on_a_table(),
            item: item.get(),
            source,
            ..Self::default()
        }
    }

    /// What is there by itself or marked, by its name.
    #[must_use]
    pub fn built_in(of: Holder, name: &str, source: i32) -> Self {
        Self {
            of: of.number_on_a_table(),
            name: format!("internal:{name}"),
            source,
            ..Self::default()
        }
    }

    /// What has it.
    pub(crate) const fn holder(&self) -> Holder {
        Holder::on_a_table(self.of)
    }

    /// The number of where that comes from.
    pub(crate) fn source(&self) -> i32 {
        self.holder().source(self.source)
    }

    /// What it is called, if it is there by itself.
    pub(crate) fn fact(&self) -> Option<String> {
        if !self.name.starts_with("internal:") {
            return None;
        }
        match Variable::stored(&self.name) {
            Some(Variable::BuiltIn(name)) => Some(name),
            _ => None,
        }
    }

    /// The marked row it goes by, and what of it.
    pub(crate) fn mark(&self) -> Option<&str> {
        let mark = trimmed(&self.mark);
        (!mark.is_empty()).then_some(mark)
    }

    /// The box that makes it.
    pub(crate) fn item(&self) -> Option<ItemId> {
        let item = if trimmed(&self.name).is_empty() {
            self.item
        } else {
            let number = self.name.strip_prefix("custom:");
            number.and_then(|number| number.parse().ok()).unwrap_or(0)
        };
        (item > 0).then(|| ItemId::new(item))
    }

    /// It and whatever has it, these being the pieces that were picked for the box.
    pub(crate) fn subject(&self, items: &[ItemId]) -> Subject {
        subject(self.holder(), self.item(), self.source(), items)
    }

    /// Whether whoever set the trigger off has it.
    const fn needs_somebody(&self) -> bool {
        matches!(self.holder(), Holder::User) && self.source == 0
    }

    /// The same written as simply as can be.
    fn settled(self) -> Self {
        let item = if trimmed(&self.name).is_empty() {
            self.item
        } else {
            self.item().map_or(0, ItemId::get)
        };
        Self {
            of: self.holder().number_on_a_table(),
            item,
            source: self.source(),
            name: trimmed(&self.name).to_owned(),
            mark: trimmed(&self.mark).to_owned(),
        }
    }

    /// Whether it says anything at all.
    fn says_something(&self) -> bool {
        self.mark().is_some() || self.item > 0 || !trimmed(&self.name).is_empty()
    }
}

/// A variable that a box makes, and what has it, by the number of where that comes from.
pub(super) fn subject(
    holder: Holder,
    variable: Option<ItemId>,
    source: i32,
    items: &[ItemId],
) -> Subject {
    Subject {
        variable: variable.map(Variable::Made),
        holder,
        furni: Picks {
            source: FurniSource::of(source).unwrap_or_default(),
            items: items.to_vec(),
        },
        users: UserSource::of(source).unwrap_or_default(),
        ..Subject::default()
    }
}

/// Where in a table a row is, and maybe a number in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Address {
    /// Whether it goes by a variable.
    mode: i32,
    /// The place of the row, if not.
    #[serde(rename = "value")]
    place: i64,
    /// The variable that is the place, if it does.
    #[serde(flatten)]
    named: Named,
    /// The column of the number.
    #[serde(rename = "fieldId")]
    pub(crate) column: i32,
}

impl Default for Address {
    fn default() -> Self {
        Self::at(0, super::Column::ONLY)
    }
}

impl Address {
    /// A number in some column of the row in some place.
    #[must_use]
    pub fn at(place: i64, column: i32) -> Self {
        Self {
            mode: FIXED,
            place,
            named: Named::default(),
            column,
        }
    }

    /// The same where a variable is the place.
    #[must_use]
    pub const fn by(named: Named, column: i32) -> Self {
        Self {
            mode: VARIABLE,
            place: 0,
            named,
            column,
        }
    }

    /// The place, or the variable that is the place, if it says either.
    pub(crate) const fn place(&self) -> Option<Result<i64, &Named>> {
        match self.mode {
            FIXED => Some(Ok(self.place)),
            VARIABLE => Some(Err(&self.named)),
            _ => None,
        }
    }

    /// Whether there can be such a row in a table, as far as one can tell from here.
    pub(in crate::furniture::wired) fn is_row_of(&self, table: &Layout) -> bool {
        match self.place() {
            Some(Ok(place)) => (0..i64::from(table.most)).contains(&place),
            Some(Err(_)) => true,
            None => false,
        }
    }

    /// The same of a number in one.
    pub(in crate::furniture::wired) fn is_cell_of(&self, table: &Layout) -> bool {
        self.is_row_of(table) && table.has(self.column)
    }

    /// The same written as simply as can be.
    pub(in crate::furniture::wired) fn settled(self) -> Self {
        Self {
            mode: if self.mode == VARIABLE {
                VARIABLE
            } else {
                FIXED
            },
            named: self.named.settled(),
            ..self
        }
    }

    pub(super) const fn needs_somebody(&self) -> bool {
        self.mode == VARIABLE && self.named.needs_somebody()
    }
}

/// A number that is always the same, what a variable is, or one in a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Amount {
    /// Whether it goes by a variable.
    mode: i32,
    /// The number, if not.
    #[serde(rename = "value")]
    number: String,
    /// The variable, if it does.
    #[serde(flatten)]
    named: Named,
    /// Where in that the number is, if it is a table.
    address: Address,
}

impl Default for Amount {
    fn default() -> Self {
        Self::fixed(0)
    }
}

impl Amount {
    /// Always this number.
    #[must_use]
    pub fn fixed(number: i64) -> Self {
        Self {
            mode: FIXED,
            number: number.to_string(),
            named: Named::default(),
            address: Address::default(),
        }
    }

    /// What a variable is, or where in it if it is a table.
    #[must_use]
    pub const fn of(named: Named, address: Address) -> Self {
        Self {
            mode: VARIABLE,
            number: String::new(),
            named,
            address,
        }
    }

    /// The number, or the variable and where in it that is, if it says either.
    pub(crate) fn number(&self) -> Option<Result<i64, (&Named, &Address)>> {
        match self.mode {
            FIXED => trimmed(&self.number).parse().ok().map(Ok),
            VARIABLE => Some(Err((&self.named, &self.address))),
            _ => None,
        }
    }

    /// Whether anything is written there that says something.
    pub(in crate::furniture::wired) fn says_something(&self) -> bool {
        self.mode == FIXED || (self.mode == VARIABLE && self.named.says_something())
    }

    /// The same written as simply as can be.
    pub(in crate::furniture::wired) fn settled(self) -> Self {
        Self {
            mode: if self.mode == VARIABLE {
                VARIABLE
            } else {
                FIXED
            },
            number: trimmed(&self.number).to_owned(),
            named: self.named.settled(),
            address: self.address.settled(),
        }
    }

    pub(super) const fn needs_somebody(&self) -> bool {
        self.mode == VARIABLE && self.named.needs_somebody()
    }
}

/// How the number in some column has to compare with another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Criterion {
    /// The column.
    #[serde(rename = "fieldId")]
    pub column: i32,
    /// How they compare, by its number.
    comparison: i32,
    /// The other number.
    #[serde(rename = "reference")]
    pub with: Amount,
}

impl Default for Criterion {
    fn default() -> Self {
        Self::new(super::Column::ONLY, Order::Same, Amount::default())
    }
}

impl Criterion {
    /// The number in this column compares like that with another.
    #[must_use]
    pub const fn new(column: i32, order: Order, with: Amount) -> Self {
        Self {
            column,
            comparison: order.number(),
            with,
        }
    }

    /// How they are to compare.
    pub(crate) const fn order(&self) -> Order {
        Order::of(self.comparison)
    }

    /// Whether it says all there is to say.
    pub(in crate::furniture::wired) fn says_something(&self) -> bool {
        (0..=5).contains(&self.comparison) && self.with.says_something()
    }

    /// The same written as simply as can be.
    pub(in crate::furniture::wired) fn settled(self) -> Self {
        Self {
            comparison: self.order().number(),
            with: self.with.settled(),
            ..self
        }
    }
}

/// Whether a box can go by this: something that is there by itself, a marked row, or a variable of a number. `makes` says
/// whether a box makes one of those.
impl Named {
    pub(in crate::furniture::wired) fn is_known(
        &self,
        makes: impl FnOnce(Holder, ItemId) -> bool,
    ) -> bool {
        let holder = self.holder();
        if self
            .fact()
            .is_some_and(|name| holder.can_be_asked_for(&name))
        {
            return true;
        }
        if let Some(mark) = self.mark() {
            return is_marked(mark);
        }
        self.item().is_some_and(|item| makes(holder, item))
    }
}

/// A text without what is empty around it, as the reference implementation goes by it.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|character| character <= ' ')
}

#[cfg(test)]
mod tests {
    use super::{Address, Amount, Holder, ItemId, Named};

    #[test]
    fn what_was_written_is_written_again() {
        let text = r#"{"mode":1,"value":"7","variableType":2,"variableItemId":5,"variableToken":"custom:9","variableSource":200,"capturePath":"","address":{"mode":0,"value":3,"variableType":1,"variableItemId":0,"variableToken":"","variableSource":0,"capturePath":"","fieldId":4}}"#;
        let amount: Option<Amount> = serde_json::from_str(text).ok();
        let again = amount
            .as_ref()
            .and_then(|own| serde_json::to_string(own).ok());
        assert_eq!(again.as_deref(), Some(text));
        let named = amount.map(|amount| amount.named);
        assert_eq!(named.as_ref().and_then(Named::item), Some(ItemId::new(9)));
        assert_eq!(named.map(|named| named.source()), Some(200));
    }

    #[test]
    fn a_name_goes_before_a_number() {
        let named = |name: &str| Named {
            name: name.to_owned(),
            ..Named::made(Holder::Room, ItemId::new(5), 0)
        };
        assert_eq!(named(" ").item(), Some(ItemId::new(5)));
        assert_eq!(named("custom:7").item(), Some(ItemId::new(7)));
        assert_eq!(named("7").item(), None);
        assert_eq!(named("internal:@users").item(), None);
        assert_eq!(named("internal: @x ").fact().as_deref(), Some("@x"));
    }

    #[test]
    fn furniture_that_was_picked_comes_from_one_source() {
        assert_eq!(Holder::Furni.source(101), 100);
        assert_eq!(Holder::Furni.source(77), 0);
        assert_eq!(Holder::User.source(10), 0);
        assert_eq!(Holder::User.source(11), 11);
        assert_eq!(Holder::Room.source(200), 0);
    }

    #[test]
    fn a_number_that_is_none_is_nothing() {
        let amount = |number: &str| Amount {
            number: number.to_owned(),
            ..Amount::default()
        };
        assert_eq!(amount(" 5 ").number(), Some(Ok(5)));
        assert_eq!(amount("5.0").number(), None);
        assert_eq!(Address::default().place(), Some(Ok(0)));
    }
}
