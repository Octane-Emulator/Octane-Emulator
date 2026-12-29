//! What boxes are written down as that put furniture in a room, take it out or have people get it.

use polaris_game::furniture::wired::{
    BoxKind, Deed, DoubleHeight, Doubling, EffectKind, Endowing, FurniSource, Holder, Making,
    Model, Operand, Picks, Setup, Subject, Supply, SupplyKind, UserSource, Variable,
};
use polaris_game::{Direction, ItemId};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::{Source, numbers};

/// The text of one that puts doubles in a room.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DoublingText {
    snapshot: Vec<Option<ModelText>>,
    target_is_user: bool,
    location: i32,
    altitude: i32,
    offset_x: i32,
    offset_y: i32,
    offset_altitude: i32,
    spawn_with_variable: bool,
    value_is_variable: bool,
    value: i32,
    value_target: i32,
    spawn_variable_id: i32,
    value_variable_id: i32,
    target_furni_source: i32,
    value_furni_source: i32,
    target_user_source: i32,
    value_user_source: i32,
    delay: i32,
}

/// Something there are to be doubles of.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ModelText {
    item_id: i32,
    base_item_id: i32,
    x: i32,
    y: i32,
    z: f64,
    rotation: i32,
    #[serde(rename = "extradata", skip_serializing_if = "Option::is_none")]
    state: Option<String>,
}

/// The text of one that takes furniture out.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LeavingText {
    #[serde(deserialize_with = "those_there")]
    items: Vec<i32>,
    /// Whether it was to be no more, for one that takes out what belongs to somebody.
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<i32>,
    furni_source: i32,
    delay: i32,
}

/// The text of one that makes furniture.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MakingText {
    base_item_id: i32,
    quantity: i32,
    placement_mode: i32,
    stored_x: i32,
    stored_y: i32,
    rotation: i32,
    delay: i32,
}

/// The text of one that has people get it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct EndowingText {
    base_item_id: i32,
    quantity: i32,
    give_or_take: i32,
    user_source: i32,
    delay: i32,
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(kind, BoxKind::Effect(EffectKind::Supply(_)))
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

fn furni(source: i32) -> FurniSource {
    FurniSource::of(source).unwrap_or_default()
}

fn maker(id: i32) -> Option<ItemId> {
    (id > 0).then(|| ItemId::new(id))
}

impl From<ModelText> for Model {
    fn from(text: ModelText) -> Self {
        Self {
            id: ItemId::new(text.item_id),
            article: text.base_item_id,
            square: (text.x, text.y),
            z: text.z,
            rotation: text.rotation,
            state: text.state,
        }
    }
}

impl From<&Model> for ModelText {
    fn from(model: &Model) -> Self {
        let (x, y) = model.square;
        Self {
            item_id: model.id.get(),
            base_item_id: model.article,
            x,
            y,
            z: model.z,
            rotation: model.rotation,
            state: model.state.clone(),
        }
    }
}

impl Source<'_> {
    pub(super) fn supply(&self, kind: SupplyKind) -> Supply {
        match kind {
            SupplyKind::Double => Supply::Double(self.doubling()),
            SupplyKind::Dissolve => {
                let text: LeavingText = self.own_fields().unwrap_or_default();
                let source = match furni(text.furni_source) {
                    FurniSource::SecondPicks => FurniSource::Trigger,
                    source => source,
                };
                let items = if source == FurniSource::Picked {
                    self.present(text.items)
                } else {
                    Vec::new()
                };
                Supply::Dissolve(Picks { source, items })
            }
            SupplyKind::Make => {
                let text: MakingText = self.own_fields().unwrap_or_default();
                Supply::Make(Making {
                    article: text.base_item_id,
                    amount: Making::amount(text.quantity),
                    is_elsewhere: text.placement_mode == 1,
                    square: Making::square(text.stored_x, text.stored_y),
                    facing: Direction::from_rotation(text.rotation),
                })
            }
            SupplyKind::Return => {
                let text = self.own_fields().unwrap_or_else(|| LeavingText {
                    furni_source: FurniSource::Picked.number(),
                    ..LeavingText::default()
                });
                Supply::Return {
                    picks: Picks {
                        source: furni(text.furni_source),
                        items: self.present(text.items),
                    },
                    is_for_good: text.mode == Some(1),
                }
            }
            SupplyKind::Endow => {
                let text: EndowingText = self.own_fields().unwrap_or_default();
                Supply::Endow(Endowing {
                    article: text.base_item_id,
                    amount: Endowing::amount(text.quantity),
                    is_taken: text.give_or_take == 1,
                    users: users(text.user_source),
                })
            }
        }
    }

    fn doubling(&self) -> Doubling {
        let text: DoublingText = self.own_fields().unwrap_or_default();
        let models = text.snapshot.into_iter().flatten().map(Model::from);
        Doubling {
            models: models.take(Doubling::MOST).collect(),
            is_elsewhere: text.location == 1,
            height: DoubleHeight::of(text.altitude),
            columns: Doubling::offset(text.offset_x),
            rows: Doubling::offset(text.offset_y),
            rise: Doubling::raised(text.offset_altitude),
            is_at_person: text.target_is_user,
            users: users(text.target_user_source),
            beside: furni(text.target_furni_source),
            has_variable: text.spawn_with_variable,
            variable: maker(text.spawn_variable_id),
            number: Operand {
                is_variable: text.value_is_variable,
                number: text.value,
                what: Subject {
                    variable: maker(text.value_variable_id).map(Variable::Made),
                    holder: Holder::counted(text.value_target),
                    furni: Picks {
                        source: furni(text.value_furni_source),
                        items: Vec::new(),
                    },
                    users: users(text.value_user_source),
                    cell: None,
                },
                ..Operand::default()
            },
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let Deed::Supply(supply) = &effect.deed else {
        return None;
    };
    let delay = effect.delay.number();
    Some(match &**supply {
        Supply::Double(doubling) => write_doubling(doubling, delay),
        Supply::Dissolve(picks) => serde_json::to_string(&LeavingText {
            items: numbers(&picks.items),
            mode: None,
            furni_source: picks.source.number(),
            delay,
        }),
        Supply::Return { picks, is_for_good } => serde_json::to_string(&LeavingText {
            items: numbers(&picks.items),
            mode: Some((*is_for_good).into()),
            furni_source: picks.source.number(),
            delay,
        }),
        Supply::Make(making) => serde_json::to_string(&MakingText {
            base_item_id: making.article,
            quantity: making.amount.into(),
            placement_mode: making.is_elsewhere.into(),
            stored_x: making.square.0,
            stored_y: making.square.1,
            rotation: making.facing.rotation().into(),
            delay,
        }),
        Supply::Endow(endowing) => serde_json::to_string(&EndowingText {
            base_item_id: endowing.article,
            quantity: endowing.amount.into(),
            give_or_take: endowing.is_taken.into(),
            user_source: endowing.users.number(),
            delay,
        }),
    })
}

fn write_doubling(doubling: &Doubling, delay: i32) -> serde_json::Result<String> {
    let number = &doubling.number;
    let id = |id: Option<ItemId>| id.map(ItemId::get).unwrap_or_default();
    serde_json::to_string(&DoublingText {
        snapshot: doubling
            .models
            .iter()
            .map(|model| Some(ModelText::from(model)))
            .collect(),
        target_is_user: doubling.is_at_person,
        location: doubling.is_elsewhere.into(),
        altitude: doubling.height.number(),
        offset_x: doubling.columns.into(),
        offset_y: doubling.rows.into(),
        offset_altitude: doubling.rise.into(),
        spawn_with_variable: doubling.has_variable,
        value_is_variable: number.is_variable,
        value: number.number,
        value_target: number.what.holder.on_the_wire(),
        spawn_variable_id: id(doubling.variable),
        value_variable_id: id(number.what.made()),
        target_furni_source: doubling.beside.number(),
        value_furni_source: number.what.furni.source.number(),
        target_user_source: doubling.users.number(),
        value_user_source: number.what.users.number(),
        delay,
    })
}
