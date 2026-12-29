//! What boxes are written down as that make variables, or do something with them.
//!
//! These have so many fields of their own that each has a text of its own as well.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    Address, Age, Cells, ChangeCells, Check, CompareCells, Deed, Description, Extra, FurniSource,
    Having, Holder, Layout, Maker, Moments, Operand, Operation, Order, Origins, Picks, Quantifier,
    Rank, Ranking, Selector, Setup, Sought, Subject, TableWatch, Trigger, Unit, UserSource,
    Variable, VariableWatch,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Source, name, numbers, quantifier, wording};

/// The greatest number a variable is compared with, below zero as well.
const GREATEST: i32 = 1_000_000_000;

/// How many boxes a trigger can wait for at once.
const WATCHED: usize = 20;

/// The text of a box that makes a variable.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MakerText {
    variable_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    has_value: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    availability: Option<i32>,
    /// How the variable is laid out, if it is a whole table of numbers.
    #[serde(skip_serializing_if = "Option::is_none")]
    definition: Option<Description>,
}

/// The text of a box that gives a variable.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GivingText {
    #[serde(skip_serializing_if = "Option::is_none")]
    internal_variable_key: Option<String>,
    from_variable: bool,
    reference_variable_id: i32,
    reference_target: Option<i32>,
    same_holder: bool,
    variable_item_id: i32,
    target_type: i32,
    override_existing: bool,
    initial_value: i32,
    user_source: i32,
    furni_source: i32,
    delay: i32,
    selected_furni_ids: Vec<i32>,
}

/// The text of a box that takes one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TakingText {
    #[serde(skip_serializing_if = "Option::is_none")]
    internal_variable_key: Option<String>,
    variable_item_id: i32,
    target_type: i32,
    user_source: i32,
    furni_source: i32,
    delay: i32,
    selected_furni_ids: Vec<i32>,
}

/// The text of a box that changes the number of one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ChangeText {
    destination_target_type: i32,
    destination_variable_item_id: i32,
    operation: i32,
    reference_mode: i32,
    reference_constant_value: i32,
    reference_target_type: i32,
    reference_variable_item_id: i32,
    destination_user_source: i32,
    destination_furni_source: i32,
    reference_user_source: i32,
    reference_furni_source: i32,
    delay: i32,
    destination_variable_token: Option<String>,
    reference_variable_token: Option<String>,
    destination_selected_furni_ids: Vec<i32>,
    reference_selected_furni_ids: Vec<i32>,
    reference_same_holder: bool,
    /// Where the numbers are, if either variable is a table.
    #[serde(skip_serializing_if = "Option::is_none")]
    array_data: Option<ChangeCells>,
}

/// The text of a condition on whether something has one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HavingText {
    item_ids: Vec<i32>,
    target_type: i32,
    variable_token: Option<String>,
    variable_item_id: i32,
    user_source: i32,
    furni_source: i32,
    quantifier: i32,
    array_existence_mode: i32,
    array_address: Address,
}

/// The text of a condition on the number of one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ComparisonText {
    target_type: i32,
    variable_item_id: i32,
    comparison: i32,
    reference_mode: i32,
    reference_constant_value: i32,
    reference_target_type: i32,
    reference_variable_item_id: i32,
    user_source: i32,
    furni_source: i32,
    reference_user_source: i32,
    reference_furni_source: i32,
    quantifier: i32,
    variable_token: Option<String>,
    reference_variable_token: Option<String>,
    selected_item_ids: Vec<i32>,
    reference_selected_item_ids: Vec<i32>,
    same_holder: bool,
    array_data: CompareCells,
}

/// The text of a condition on how long something has had one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct AgeText {
    item_ids: Vec<i32>,
    target_type: i32,
    variable_token: Option<String>,
    variable_item_id: i32,
    compare_value: i32,
    comparison: i32,
    duration_amount: i32,
    duration_unit: i32,
    user_source: i32,
    furni_source: i32,
    quantifier: i32,
    from_variable: bool,
    duration_variable_id: i32,
    duration_target: Option<i32>,
}

/// The text of a selector that finds what has one.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the text has as many fields that are true or false"
)]
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SelectorText {
    select_by_value: bool,
    comparison: i32,
    reference_mode: i32,
    reference_constant_value: i32,
    reference_target_type: i32,
    reference_user_source: i32,
    reference_furni_source: i32,
    filter_existing: bool,
    same_holder: bool,
    invert: bool,
    variable_token: Option<String>,
    variable_item_id: i32,
    reference_variable_token: Option<String>,
    reference_variable_item_id: i32,
    selected_item_ids: Vec<i32>,
    delay: i32,
}

/// The text of an extra that leaves only the first of what was found, in the order of one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RankingText {
    sort_by: i32,
    amount_mode: i32,
    amount_constant_value: i32,
    reference_target_type: i32,
    reference_user_source: i32,
    reference_furni_source: i32,
    variable_token: Option<String>,
    variable_item_id: i32,
    reference_variable_token: Option<String>,
    reference_variable_item_id: i32,
    selected_item_ids: Vec<i32>,
}

/// The text of a trigger that waits for one to change.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "it is what the text has, and all but this file knows them as one set"
)]
struct WatchText {
    variable_token: Option<String>,
    variable_item_id: i32,
    target_type: i32,
    created_enabled: bool,
    value_changed_enabled: bool,
    increased_enabled: bool,
    decreased_enabled: bool,
    unchanged_enabled: bool,
    deleted_enabled: bool,
    origin_mask: Option<i32>,
    /// What has to become of it, if it is a table.
    #[serde(skip_serializing_if = "Option::is_none")]
    array_options: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    array_field_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    picked_box_ids: Option<Vec<i32>>,
}

/// The variable a field names, or else the box with a number.
pub(super) fn token(token: Option<&str>, id: i32) -> Option<Variable> {
    match token {
        Some(token) => Variable::stored(token),
        None => numbered(id),
    }
}

/// The variable of the box with a number, if there can be one.
fn numbered(id: i32) -> Option<Variable> {
    (id > 0).then(|| Variable::Made(ItemId::new(id)))
}

/// The number of the box that makes a variable, or zero.
pub(super) fn made(variable: Option<&Variable>) -> i32 {
    match variable {
        Some(Variable::Made(id)) => id.get(),
        _ => 0,
    }
}

/// The same of what a box is about.
fn number(subject: &Subject) -> i32 {
    made(subject.variable.as_ref())
}

/// The name of a variable that is there by itself, if it is one.
fn built_in(subject: &Subject) -> Option<String> {
    match &subject.variable {
        Some(Variable::BuiltIn(name)) => Some(name.clone()),
        _ => None,
    }
}

pub(super) fn furni_source(number: i32) -> FurniSource {
    let source = FurniSource::of(number);
    let source = source.filter(|&source| source != FurniSource::SecondPicks);
    source.unwrap_or_default()
}

fn second_furni_source(number: i32) -> FurniSource {
    let source = FurniSource::of(number);
    let source = source.filter(|&source| source != FurniSource::Picked);
    source.unwrap_or_default()
}

pub(super) fn users(number: i32) -> UserSource {
    UserSource::of(number).unwrap_or_default()
}

pub(super) const fn number_of(quantifier: Quantifier) -> i32 {
    match quantifier {
        Quantifier::All => 0,
        Quantifier::Any => 1,
    }
}

/// The fields of a text, of which one that is there and empty is as good as not there.
pub(super) fn fields_of<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    let mut fields: Map<String, Value> = serde_json::from_str(text)?;
    fields.retain(|_, value| !value.is_null());
    T::deserialize(Value::Object(fields))
}

impl Source<'_> {
    /// The fields of a text that has any. Those that are of the wrong sort are none at all, and one that is
    /// there and empty is as good as not there.
    pub(super) fn own_fields<T: DeserializeOwned + Default>(&self) -> Option<T> {
        self.text.as_ref()?;
        Some(self.sound_fields().unwrap_or_default())
    }

    /// The same for a box where what is left out means something else than what nobody has set. One without any, or with some
    /// of the wrong sort, is as if nobody had.
    pub(super) fn fields_or<T: DeserializeOwned>(&self, fresh: T) -> T {
        self.sound_fields().unwrap_or(fresh)
    }

    /// The same, but nothing either if any of them is of the wrong sort.
    pub(super) fn sound_fields<T: DeserializeOwned>(&self) -> Option<T> {
        self.text.as_ref()?;
        let fields = fields_of(self.all).inspect_err(|error| {
            tracing::warn!(%error, "a wired box cannot be read");
        });
        fields.ok()
    }

    /// The box whose number is all there is of an old text.
    fn old_box(&self) -> Option<Variable> {
        self.old.trim().parse().ok().and_then(numbered)
    }

    /// Nothing if it makes a table that cannot be laid out, so that its text stays as it is until somebody sets it.
    pub(super) fn maker(&self, of: Holder) -> Option<Maker> {
        let text = self.own_fields().unwrap_or_else(|| MakerText {
            variable_name: self.old.to_owned(),
            ..MakerText::default()
        });
        let table = text.definition.as_ref().map(|definition| {
            Layout::described(definition, Layout::MOST_ROWS).inspect_err(|fault| {
                tracing::warn!(?fault, "a wired box makes a table nobody can lay out");
            })
        });
        let table = table.transpose().ok()?.flatten();
        let maker = Maker::new(
            of,
            Maker::stored_name(&text.variable_name),
            text.has_value.unwrap_or_default(),
            text.availability.unwrap_or_default(),
        );
        Some(maker.laid_out(table))
    }

    pub(super) fn give(&self) -> Deed {
        let text: GivingText = self.own_fields().unwrap_or_default();
        let source = furni_source(text.furni_source);
        let what = Self::handed_over(
            text.internal_variable_key.as_deref(),
            Subject {
                variable: numbered(text.variable_item_id).or_else(|| self.old_box()),
                holder: Holder::of(text.target_type),
                furni: Picks {
                    source,
                    items: self.present(text.selected_furni_ids),
                },
                users: users(text.user_source),
                cell: None,
            },
            true,
        );
        let reference = numbered(text.reference_variable_id);
        let is_variable = text.from_variable && reference.is_some();
        Deed::Give {
            number: Operand {
                is_variable,
                number: text.initial_value,
                in_table: 0,
                what: Subject {
                    variable: reference,
                    holder: text.reference_target.map_or(Holder::Room, Holder::counted),
                    ..what.clone()
                },
                is_own: is_variable && text.same_holder,
            },
            what,
            replaces: text.override_existing,
        }
    }

    pub(super) fn take(&self) -> Deed {
        let text: TakingText = self.own_fields().unwrap_or_default();
        let what = Subject {
            variable: numbered(text.variable_item_id).or_else(|| self.old_box()),
            holder: Holder::of(text.target_type),
            furni: Picks {
                source: furni_source(text.furni_source),
                items: self.present(text.selected_furni_ids),
            },
            users: users(text.user_source),
            cell: None,
        };
        Deed::Take(Self::handed_over(
            text.internal_variable_key.as_deref(),
            what,
            false,
        ))
    }

    /// The same about a variable that is there by itself, if one is named that can be given or taken.
    fn handed_over(key: Option<&str>, what: Subject, is_given: bool) -> Subject {
        let named = key.and_then(|key| Variable::stored(&format!("internal:{key}")));
        let named = Subject {
            variable: named,
            ..what.clone()
        };
        let named = named.handed_over(is_given);
        if named.variable.is_some() {
            named
        } else {
            what
        }
    }

    pub(super) fn change(&self) -> Deed {
        let text: ChangeText = self.own_fields().unwrap_or_default();
        // Once a piece is not there, nothing after it is looked for.
        let mut picks = [
            text.destination_selected_furni_ids,
            text.reference_selected_furni_ids,
        ]
        .map(|ids| (ids.len(), self.present(ids)));
        if picks.iter().any(|(count, present)| present.len() < *count) {
            picks = Default::default();
        }
        let [(_, first), (_, second)] = picks;
        let is_variable = text.reference_mode == 1;
        let has_cells = text.array_data.is_some();
        let cells = Cells::from(text.array_data.unwrap_or_default());
        let in_table = cells.number.unwrap_or(text.reference_constant_value.into());
        let what = Subject {
            cell: has_cells.then_some(cells.first),
            variable: token(
                text.destination_variable_token.as_deref(),
                text.destination_variable_item_id,
            ),
            holder: Holder::of(text.destination_target_type),
            furni: Picks {
                source: furni_source(text.destination_furni_source),
                items: first,
            },
            users: users(text.destination_user_source),
        };
        let by = Subject {
            cell: has_cells.then_some(cells.second),
            variable: token(
                text.reference_variable_token.as_deref(),
                text.reference_variable_item_id,
            ),
            holder: Holder::of(text.reference_target_type),
            furni: Picks {
                source: second_furni_source(text.reference_furni_source),
                items: second,
            },
            users: users(text.reference_user_source),
        };
        let is_alike =
            what.holder == by.holder && matches!(what.holder, Holder::User | Holder::Furni);
        Deed::Change {
            what,
            operation: Operation::of(text.operation),
            by: Operand {
                is_variable,
                number: text.reference_constant_value,
                in_table,
                what: by,
                is_own: text.reference_same_holder && is_variable && is_alike,
            },
        }
    }

    pub(super) fn has(&self) -> Check {
        let text = self.own_fields().unwrap_or_else(|| HavingText {
            variable_token: Some(self.old.to_owned()),
            ..HavingText::default()
        });
        Check::Has {
            what: Subject {
                variable: token(text.variable_token.as_deref(), text.variable_item_id),
                holder: Holder::of(text.target_type),
                furni: Picks {
                    source: furni_source(text.furni_source),
                    items: self.present(text.item_ids),
                },
                users: users(text.user_source),
                cell: Some(text.array_address),
            },
            by_row: text.array_existence_mode == 1,
            quantifier: quantifier(text.quantifier == 1),
        }
    }

    pub(super) fn compares(&self) -> Check {
        let text = self.own_fields().unwrap_or_else(|| ComparisonText {
            comparison: Order::Same.number(),
            ..ComparisonText::default()
        });
        let is_variable = text.reference_mode == 1;
        let cells = Cells::from(text.array_data);
        Check::Compares {
            what: Subject {
                variable: token(text.variable_token.as_deref(), text.variable_item_id),
                holder: Holder::of(text.target_type),
                furni: Picks {
                    source: furni_source(text.furni_source),
                    items: self.present(text.selected_item_ids),
                },
                users: users(text.user_source),
                cell: Some(cells.first),
            },
            order: Order::of(text.comparison),
            with: Operand {
                is_variable,
                number: text.reference_constant_value.clamp(-GREATEST, GREATEST),
                in_table: cells.number.unwrap_or(text.reference_constant_value.into()),
                what: Subject {
                    variable: token(
                        text.reference_variable_token.as_deref(),
                        text.reference_variable_item_id,
                    ),
                    holder: Holder::of(text.reference_target_type),
                    furni: Picks {
                        source: second_furni_source(text.reference_furni_source),
                        items: self.present(text.reference_selected_item_ids),
                    },
                    users: users(text.reference_user_source),
                    cell: Some(cells.second),
                },
                is_own: is_variable && text.same_holder,
            },
            quantifier: quantifier(text.quantifier == 1),
        }
    }

    pub(super) fn aged(&self) -> Check {
        let text = self.own_fields().unwrap_or_else(|| AgeText {
            variable_token: Some(self.old.to_owned()),
            duration_unit: Unit::Seconds.number(),
            ..AgeText::default()
        });
        let what = Subject {
            variable: token(text.variable_token.as_deref(), text.variable_item_id),
            holder: Holder::of(text.target_type),
            furni: Picks {
                source: furni_source(text.furni_source),
                items: self.present(text.item_ids),
            },
            users: users(text.user_source),
            cell: None,
        };
        let time = numbered(text.duration_variable_id);
        Check::Aged(Age {
            is_older: text.comparison == 2,
            is_since_change: text.compare_value == 1,
            time: Operand {
                is_variable: text.from_variable && time.is_some(),
                number: Age::time(text.duration_amount),
                in_table: 0,
                what: Subject {
                    variable: time,
                    holder: text.duration_target.map_or(Holder::Room, Holder::counted),
                    ..what.clone()
                },
                is_own: false,
            },
            unit: Unit::of(text.duration_unit),
            quantifier: quantifier(text.quantifier == 1),
            what,
        })
    }

    pub(super) fn having(&self, of: Holder) -> Selector {
        let text = self.own_fields().unwrap_or_else(|| SelectorText {
            comparison: Order::Same.number(),
            ..SelectorText::default()
        });
        let is_variable = text.reference_mode == 1;
        Selector {
            narrows: text.filter_existing,
            inverts: text.invert,
            seeks: Sought::Having(Having {
                of,
                variable: token(text.variable_token.as_deref(), text.variable_item_id),
                by_number: text.select_by_value,
                order: Order::of(text.comparison),
                with: Operand {
                    is_variable,
                    number: text.reference_constant_value,
                    in_table: 0,
                    what: Subject {
                        variable: token(
                            text.reference_variable_token.as_deref(),
                            text.reference_variable_item_id,
                        ),
                        holder: Holder::of(text.reference_target_type),
                        furni: Picks {
                            source: second_furni_source(text.reference_furni_source),
                            items: self.present(text.selected_item_ids),
                        },
                        users: users(text.reference_user_source),
                        cell: None,
                    },
                    is_own: is_variable && text.same_holder,
                },
            }),
        }
    }

    pub(super) fn ranking(&self, of: Holder) -> Ranking {
        let Some(text) = self.own_fields::<RankingText>() else {
            return Ranking::new(of);
        };
        Ranking {
            of,
            variable: token(text.variable_token.as_deref(), text.variable_item_id),
            rank: Rank::of(text.sort_by),
            amount: Operand {
                is_variable: text.amount_mode == 1,
                number: Ranking::amount(text.amount_constant_value),
                in_table: 0,
                what: Subject {
                    variable: token(
                        text.reference_variable_token.as_deref(),
                        text.reference_variable_item_id,
                    ),
                    holder: Holder::of(text.reference_target_type),
                    furni: Picks {
                        source: second_furni_source(text.reference_furni_source),
                        items: self.present(text.selected_item_ids),
                    },
                    users: users(text.reference_user_source),
                    cell: None,
                },
                is_own: false,
            },
        }
    }

    pub(super) fn varied(&self) -> VariableWatch {
        let Some(text) = self.own_fields::<WatchText>() else {
            return VariableWatch {
                variable: Variable::stored(self.old),
                moments: Moments::ALL,
                ..VariableWatch::default()
            };
        };
        // Whether these are still there is only looked at when they are set.
        let mut items = Vec::new();
        for id in text.picked_box_ids.unwrap_or_default() {
            let item = ItemId::new(id);
            if id > 0 && items.len() < WATCHED && !items.contains(&item) {
                items.push(item);
            }
        }
        let watch = VariableWatch {
            variable: token(text.variable_token.as_deref(), text.variable_item_id),
            holder: Holder::of(text.target_type),
            moments: Moments::of(&[
                (Moments::GOT, text.created_enabled),
                (Moments::SET, text.value_changed_enabled),
                (Moments::LOST, text.deleted_enabled),
                (Moments::RAISED, text.increased_enabled),
                (Moments::LOWERED, text.decreased_enabled),
                (Moments::SAME, text.unchanged_enabled),
            ]),
            origins: text.origin_mask.map_or(Origins::ANY, Origins::of),
            is_by_picks: text.mode == Some(1),
            items,
            table: match (text.array_options, text.array_field_id) {
                (None, None) => None,
                (options, column) => Some(TableWatch::new(
                    options.unwrap_or_default(),
                    column.unwrap_or_default(),
                )),
            },
        };
        watch.settled()
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<String> {
    let text = match setup {
        Setup::Maker(maker) => serde_json::to_string(&MakerText::of(maker)),
        Setup::Trigger(Trigger::Varied(watch)) => serde_json::to_string(&WatchText::of(watch)),
        Setup::Effect(effect) => {
            let delay = effect.delay.number();
            match &effect.deed {
                Deed::Give {
                    what,
                    number,
                    replaces,
                } => serde_json::to_string(&GivingText::of(what, number, *replaces, delay)),
                Deed::Take(what) => serde_json::to_string(&TakingText::of(what, delay)),
                Deed::Change {
                    what,
                    operation,
                    by,
                } => serde_json::to_string(&ChangeText::of(what, *operation, by, delay)),
                _ => return None,
            }
        }
        Setup::Condition(condition) => match &condition.check {
            Check::Has {
                what,
                by_row,
                quantifier,
            } => serde_json::to_string(&HavingText::of(what, *by_row, *quantifier)),
            Check::Compares {
                what,
                order,
                with,
                quantifier,
            } => serde_json::to_string(&ComparisonText::of(what, *order, with, *quantifier)),
            Check::Aged(age) => serde_json::to_string(&AgeText::of(age)),
            _ => return None,
        },
        Setup::Selector(selector) => match &selector.seeks {
            Sought::Having(having) => serde_json::to_string(&SelectorText::of(selector, having)),
            _ => return None,
        },
        Setup::Extra(Extra::Rank(ranking)) => serde_json::to_string(&RankingText::of(ranking)),
        Setup::Extra(extra) => wording::write(extra)?,
        Setup::Reference(_)
        | Setup::Echo(_)
        | Setup::Pointer(_)
        | Setup::Pursuit(_)
        | Setup::Trigger(_) => {
            return None;
        }
    };
    Some(text.unwrap_or_default())
}

impl MakerText {
    fn of(maker: &Maker) -> Self {
        Self {
            variable_name: maker.name.clone(),
            has_value: (maker.of != Holder::Room).then_some(maker.is_in_numbers()),
            availability: (maker.of != Holder::Context).then_some(maker.availability()),
            definition: definition(maker),
        }
    }
}

/// How a variable is laid out, if it is a table.
pub(super) fn definition(maker: &Maker) -> Option<Description> {
    let table = maker.table.as_ref()?;
    Some(Description::of(&maker.name, table))
}

impl GivingText {
    fn of(what: &Subject, amount: &Operand, replaces: bool, delay: i32) -> Self {
        Self {
            internal_variable_key: built_in(what),
            from_variable: amount.is_variable,
            reference_variable_id: number(&amount.what),
            reference_target: Some(amount.what.holder.on_the_wire()),
            same_holder: amount.is_own,
            variable_item_id: number(what),
            target_type: what.holder.number(),
            override_existing: replaces,
            initial_value: amount.number,
            user_source: what.users.number(),
            furni_source: what.furni.source.number(),
            delay,
            selected_furni_ids: numbers(&what.furni.items),
        }
    }
}

impl TakingText {
    fn of(what: &Subject, delay: i32) -> Self {
        Self {
            internal_variable_key: built_in(what),
            variable_item_id: number(what),
            target_type: what.holder.number(),
            user_source: what.users.number(),
            furni_source: what.furni.source.number(),
            delay,
            selected_furni_ids: numbers(&what.furni.items),
        }
    }
}

impl ChangeText {
    fn of(what: &Subject, operation: Operation, by: &Operand, delay: i32) -> Self {
        Self {
            destination_target_type: what.holder.number(),
            destination_variable_item_id: number(what),
            operation: operation.number(),
            reference_mode: by.is_variable.into(),
            reference_constant_value: by.number,
            reference_target_type: by.what.holder.number(),
            reference_variable_item_id: number(&by.what),
            destination_user_source: what.users.number(),
            destination_furni_source: what.furni.source.number(),
            reference_user_source: by.what.users.number(),
            reference_furni_source: by.what.furni.source.number(),
            delay,
            destination_variable_token: Some(name(what.variable.as_ref())),
            reference_variable_token: Some(name(by.what.variable.as_ref())),
            destination_selected_furni_ids: numbers(&what.furni.items),
            reference_selected_furni_ids: numbers(&by.what.furni.items),
            reference_same_holder: by.is_own,
            array_data: what
                .cell
                .is_some()
                .then(|| ChangeCells::from(Cells::of(what, by))),
        }
    }
}

impl HavingText {
    fn of(what: &Subject, by_row: bool, quantifier: Quantifier) -> Self {
        Self {
            item_ids: numbers(&what.furni.items),
            target_type: what.holder.number(),
            variable_token: Some(name(what.variable.as_ref())),
            variable_item_id: number(what),
            user_source: what.users.number(),
            furni_source: what.furni.source.number(),
            quantifier: number_of(quantifier),
            array_existence_mode: by_row.into(),
            array_address: what.cell.clone().unwrap_or_default(),
        }
    }
}

impl ComparisonText {
    fn of(what: &Subject, order: Order, with: &Operand, quantifier: Quantifier) -> Self {
        Self {
            target_type: what.holder.number(),
            variable_item_id: number(what),
            comparison: order.number(),
            reference_mode: with.is_variable.into(),
            reference_constant_value: with.number,
            reference_target_type: with.what.holder.number(),
            reference_variable_item_id: number(&with.what),
            user_source: what.users.number(),
            furni_source: what.furni.source.number(),
            reference_user_source: with.what.users.number(),
            reference_furni_source: with.what.furni.source.number(),
            quantifier: number_of(quantifier),
            variable_token: Some(name(what.variable.as_ref())),
            reference_variable_token: Some(name(with.what.variable.as_ref())),
            selected_item_ids: numbers(&what.furni.items),
            reference_selected_item_ids: numbers(&with.what.furni.items),
            same_holder: with.is_own,
            array_data: CompareCells::from(Cells::of(what, with)),
        }
    }
}

impl AgeText {
    fn of(age: &Age) -> Self {
        let what = &age.what;
        Self {
            item_ids: numbers(&what.furni.items),
            target_type: what.holder.number(),
            variable_token: Some(name(what.variable.as_ref())),
            variable_item_id: number(what),
            compare_value: age.is_since_change.into(),
            comparison: if age.is_older { 2 } else { 0 },
            duration_amount: age.time.number,
            duration_unit: age.unit.number(),
            user_source: what.users.number(),
            furni_source: what.furni.source.number(),
            quantifier: number_of(age.quantifier),
            from_variable: age.time.is_variable,
            duration_variable_id: number(&age.time.what),
            duration_target: Some(age.time.what.holder.on_the_wire()),
        }
    }
}

impl SelectorText {
    fn of(selector: &Selector, having: &Having) -> Self {
        let with = &having.with;
        Self {
            select_by_value: having.by_number,
            comparison: having.order.number(),
            reference_mode: with.is_variable.into(),
            reference_constant_value: with.number,
            reference_target_type: with.what.holder.number(),
            reference_user_source: with.what.users.number(),
            reference_furni_source: with.what.furni.source.number(),
            filter_existing: selector.narrows,
            same_holder: with.is_own,
            invert: selector.inverts,
            variable_token: Some(name(having.variable.as_ref())),
            variable_item_id: made(having.variable.as_ref()),
            reference_variable_token: Some(name(with.what.variable.as_ref())),
            reference_variable_item_id: number(&with.what),
            selected_item_ids: numbers(&with.what.furni.items),
            delay: 0,
        }
    }
}

impl RankingText {
    fn of(ranking: &Ranking) -> Self {
        let amount = &ranking.amount;
        Self {
            sort_by: ranking.rank.number(),
            amount_mode: amount.is_variable.into(),
            amount_constant_value: amount.number,
            reference_target_type: amount.what.holder.number(),
            reference_user_source: amount.what.users.number(),
            reference_furni_source: amount.what.furni.source.number(),
            variable_token: Some(name(ranking.variable.as_ref())),
            variable_item_id: made(ranking.variable.as_ref()),
            reference_variable_token: Some(name(amount.what.variable.as_ref())),
            reference_variable_item_id: number(&amount.what),
            selected_item_ids: numbers(&amount.what.furni.items),
        }
    }
}

impl WatchText {
    fn of(watch: &VariableWatch) -> Self {
        let has = |moment: Moments| watch.moments.has(moment);
        Self {
            variable_token: Some(name(watch.variable.as_ref())),
            variable_item_id: made(watch.variable.as_ref()),
            target_type: watch.holder.number(),
            created_enabled: has(Moments::GOT),
            value_changed_enabled: has(Moments::SET),
            increased_enabled: has(Moments::RAISED),
            decreased_enabled: has(Moments::LOWERED),
            unchanged_enabled: has(Moments::SAME),
            deleted_enabled: has(Moments::LOST),
            origin_mask: Some(watch.origins.number()),
            array_options: watch.table.map(TableWatch::options),
            array_field_id: watch.table.map(TableWatch::column),
            mode: watch.is_by_picks.then_some(1),
            picked_box_ids: (!watch.items.is_empty()).then(|| numbers(&watch.items)),
        }
    }
}
