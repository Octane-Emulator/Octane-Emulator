//! What boxes are written down as that give people something out of chests, or that go by what is in them.

use polaris_game::ItemId;
use polaris_game::furniture::chest::Keeps;
use polaris_game::furniture::wired::{
    BoxKind, Check, CheckKind, Deed, EffectKind, Extra, ExtraKind, FurniSource, Holder, Models,
    Operand, Payment, Payout, Picks, Quantifier, Setup, Stocktaking, Stored, Subject, Variable,
    Wealth,
};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::variable::{made, token, users};
use super::{Source, name, numbers, quantifier};

/// How much an effect gives, what people are told with it, and what it goes by. It is the same for both, and comes behind
/// what is not.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RewardText {
    reward_mode: i32,
    amount_from_variable: bool,
    amount_target: Option<i32>,
    amount_variable_id: i32,
    show_popup_by_default: bool,
    popup_text: String,
}

impl Default for RewardText {
    fn default() -> Self {
        Self {
            reward_mode: 0,
            amount_from_variable: false,
            amount_target: Some(Holder::Room.on_the_wire()),
            amount_variable_id: 0,
            show_popup_by_default: false,
            popup_text: String::new(),
        }
    }
}

/// The text of an effect that gives something out of chests.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PayoutText {
    #[serde(skip_serializing_if = "Option::is_none")]
    earnings_category: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    iteration_type: Option<i32>,
    amount: i32,
    user_source: i32,
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    chest_ids: Vec<i32>,
    #[serde(
        deserialize_with = "those_there",
        skip_serializing_if = "Vec::is_empty"
    )]
    reference_picks: Vec<i32>,
    furni_source: Option<i32>,
    furni_source2: Option<i32>,
    user_source2: Option<i32>,
    #[serde(flatten)]
    reward: RewardText,
}

impl Default for PayoutText {
    fn default() -> Self {
        Self {
            earnings_category: None,
            iteration_type: None,
            amount: 0,
            user_source: 0,
            delay: 0,
            chest_ids: Vec::new(),
            reference_picks: Vec::new(),
            furni_source: Some(FurniSource::Picked.number()),
            furni_source2: Some(FurniSource::Selector.number()),
            user_source2: Some(200),
            reward: RewardText::default(),
        }
    }
}

/// The text of a condition on how much there is in chests.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct StoredText {
    amount: i32,
    comparison: i32,
    #[serde(deserialize_with = "those_there")]
    chest_ids: Vec<i32>,
    amount_mode: i32,
    amount_target: i32,
    amount_variable_token: Option<String>,
    value_target: Option<i32>,
    furni_source: Option<i32>,
    quantifier: i32,
    #[serde(skip_serializing_if = "is_nothing")]
    reference_furni_source: i32,
    #[serde(skip_serializing_if = "is_nothing")]
    reference_user_source: i32,
    #[serde(
        deserialize_with = "those_there",
        skip_serializing_if = "Vec::is_empty"
    )]
    reference_picks: Vec<i32>,
}

/// The text of one on how much there is of some sorts of furniture.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SortsText {
    base_item_id: i32,
    amount: i32,
    comparison: i32,
    #[serde(deserialize_with = "those_there")]
    chest_ids: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    type_item_ids: Vec<i32>,
    furni_source: Option<i32>,
    furni_source2: Option<i32>,
    #[serde(skip_serializing_if = "is_nothing")]
    reference_furni_source: i32,
    #[serde(skip_serializing_if = "is_nothing")]
    reference_user_source: i32,
    amount_mode: i32,
    value_target: Option<i32>,
    amount_variable_token: Option<String>,
    quantifier: i32,
}

/// The text of an extra that counts them.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct StocktakingText {
    mode: i32,
    variable_item_id: i32,
    furni_source: Option<i32>,
    furni_source2: Option<i32>,
    #[serde(deserialize_with = "those_there")]
    type_item_ids: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    chest_ids: Vec<i32>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "this is how serde asks whether a field is left out"
)]
const fn is_nothing(number: &i32) -> bool {
    *number == 0
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Pay(_))
            | BoxKind::Condition {
                what: CheckKind::Stored { .. },
                ..
            }
            | BoxKind::Extra(ExtraKind::Stocktaking)
    )
}

/// Where furniture comes from, by a number that may not be there or may be none there is.
pub(super) fn source(number: Option<i32>, usual: FurniSource) -> FurniSource {
    number.and_then(FurniSource::of).unwrap_or(usual)
}

impl Source<'_> {
    fn those_from(&self, source: FurniSource, items: Vec<i32>) -> Picks {
        Picks {
            source,
            items: self.present(items),
        }
    }

    pub(super) fn payout(&self, keeps: Keeps) -> Payout {
        let is_set = self.text.is_some();
        let text: PayoutText = self.own_fields().unwrap_or_default();
        let reward = text.reward;
        let (number, least) = match keeps {
            Keeps::Coins => (text.earnings_category.unwrap_or_default(), 0),
            // Those of the oldest rooms gave the oldest first.
            Keeps::Furniture => (text.iteration_type.unwrap_or(i32::from(is_set)), 1),
        };
        let variable = token(None, reward.amount_variable_id);
        Payout {
            chests: self.those_from(
                source(text.furni_source, FurniSource::Picked),
                text.chest_ids,
            ),
            what: Payment::of(keeps, number),
            is_everything: reward.reward_mode == 1,
            amount: Operand {
                is_variable: reward.amount_from_variable && variable.is_some(),
                number: if is_set { text.amount.max(least) } else { 1 },
                what: Subject {
                    variable,
                    holder: reward.amount_target.map_or(Holder::Room, Holder::rewarded),
                    furni: self.those_from(
                        source(text.furni_source2, FurniSource::Selector),
                        text.reference_picks,
                    ),
                    users: users(text.user_source2.unwrap_or(200)),
                    cell: None,
                },
                ..Operand::default()
            },
            users: users(text.user_source),
            text: Payout::text(&reward.popup_text),
            is_shown: reward.show_popup_by_default,
        }
    }

    pub(super) fn stored(&self, is_by_sort: bool) -> Check {
        Check::Stored(Box::new(if is_by_sort {
            self.stored_sorts()
        } else {
            self.stored_things()
        }))
    }

    fn stored_things(&self) -> Stored {
        let text: StoredText = self.own_fields().unwrap_or_else(|| StoredText {
            amount: 1,
            comparison: -1,
            value_target: Some(Holder::Room.on_the_wire()),
            ..StoredText::default()
        });
        let holder = match text.value_target {
            Some(target) => Holder::counted(target),
            None if text.amount_target == 0 => Holder::User,
            None => Holder::Room,
        };
        // It has no second lot of chests.
        let chests = match source(text.furni_source, FurniSource::Picked) {
            FurniSource::SecondPicks => FurniSource::Picked,
            source => source,
        };
        Stored {
            chests: self.those_from(chests, text.chest_ids),
            sorts: None,
            order: Wealth::order(text.comparison),
            amount: Operand {
                is_variable: text.amount_mode == 1,
                number: text.amount.max(0),
                what: Subject {
                    variable: token(text.amount_variable_token.as_deref(), 0),
                    holder,
                    furni: self.those_from(
                        source(Some(text.reference_furni_source), FurniSource::Trigger),
                        text.reference_picks,
                    ),
                    users: users(text.reference_user_source),
                    cell: None,
                },
                ..Operand::default()
            },
            quantifier: quantifier(text.quantifier == 1),
        }
    }

    fn stored_sorts(&self) -> Stored {
        let text: SortsText = self.own_fields().unwrap_or_else(|| SortsText {
            amount: 1,
            comparison: -1,
            value_target: Some(Holder::Room.on_the_wire()),
            ..SortsText::default()
        });
        // Those of the oldest rooms did not ask for nothing, or for what a variable is.
        let is_old = text.value_target.is_none();
        Stored {
            chests: self.those_from(
                source(text.furni_source2, FurniSource::SecondPicks),
                text.chest_ids,
            ),
            sorts: Some(Models {
                picks: self.those_from(
                    source(text.furni_source, FurniSource::Picked),
                    text.type_item_ids,
                ),
                article: text.base_item_id.max(0),
            }),
            order: Wealth::order(text.comparison),
            amount: Operand {
                is_variable: !is_old && text.amount_mode == 1,
                number: text.amount.max(is_old.into()),
                what: Subject {
                    variable: token(text.amount_variable_token.as_deref(), 0).filter(|_| !is_old),
                    holder: text.value_target.map_or(Holder::Room, Holder::counted),
                    furni: self.those_from(
                        source(Some(text.reference_furni_source), FurniSource::Trigger),
                        Vec::new(),
                    ),
                    users: users(text.reference_user_source),
                    cell: None,
                },
                ..Operand::default()
            },
            quantifier: quantifier(text.quantifier == 1),
        }
    }

    pub(super) fn stocktaking(&self) -> Stocktaking {
        let text: StocktakingText = self.own_fields().unwrap_or_default();
        Stocktaking {
            sorts: self.those_from(
                source(text.furni_source, FurniSource::Picked),
                text.type_item_ids,
            ),
            chests: self.those_from(
                source(text.furni_source2, FurniSource::SecondPicks),
                text.chest_ids,
            ),
            is_shown_only: text.mode == 1,
            variable: (text.variable_item_id > 0).then(|| ItemId::new(text.variable_item_id)),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Effect(effect) => match &effect.deed {
            Deed::Pay(payout) => write_payout(payout, effect.delay.number()),
            _ => return None,
        },
        Setup::Condition(condition) => match &condition.check {
            Check::Stored(stored) => write_stored(stored),
            _ => return None,
        },
        Setup::Extra(Extra::Stocktaking(stocktaking)) => serde_json::to_string(&StocktakingText {
            mode: stocktaking.is_shown_only.into(),
            variable_item_id: stocktaking.variable.map_or(0, ItemId::get),
            furni_source: Some(stocktaking.sorts.source.number()),
            furni_source2: Some(stocktaking.chests.source.number()),
            type_item_ids: numbers(&stocktaking.sorts.items),
            chest_ids: numbers(&stocktaking.chests.items),
        }),
        _ => return None,
    })
}

fn write_payout(payout: &Payout, delay: i32) -> serde_json::Result<String> {
    let number = Some(payout.what.number());
    let is_coins = payout.what.keeps() == Keeps::Coins;
    let by = &payout.amount;
    serde_json::to_string(&PayoutText {
        earnings_category: number.filter(|_| is_coins),
        iteration_type: number.filter(|_| !is_coins),
        amount: by.number,
        user_source: payout.users.number(),
        delay,
        chest_ids: numbers(&payout.chests.items),
        reference_picks: numbers(&by.what.furni.items),
        furni_source: Some(payout.chests.source.number()),
        furni_source2: Some(by.what.furni.source.number()),
        user_source2: Some(by.what.users.number()),
        reward: RewardText {
            reward_mode: payout.is_everything.into(),
            amount_from_variable: by.is_variable,
            amount_target: Some(by.what.holder.on_the_wire()),
            amount_variable_id: made(by.what.variable.as_ref()),
            show_popup_by_default: payout.is_shown,
            popup_text: payout.text.clone(),
        },
    })
}

fn write_stored(stored: &Stored) -> serde_json::Result<String> {
    let by = &stored.amount;
    let what = &by.what;
    let variable: Option<&Variable> = what.variable.as_ref();
    let quantifier = i32::from(stored.quantifier == Quantifier::Any);
    match &stored.sorts {
        None => serde_json::to_string(&StoredText {
            amount: by.number,
            comparison: stored.order.on_the_wire(),
            chest_ids: numbers(&stored.chests.items),
            amount_mode: by.is_variable.into(),
            // Older hotels knew only people and the room.
            amount_target: if what.holder == Holder::User { 0 } else { 3 },
            amount_variable_token: Some(name(variable)),
            value_target: Some(what.holder.on_the_wire()),
            furni_source: Some(stored.chests.source.number()),
            quantifier,
            reference_furni_source: what.furni.source.number(),
            reference_user_source: what.users.number(),
            reference_picks: numbers(&what.furni.items),
        }),
        Some(sorts) => serde_json::to_string(&SortsText {
            base_item_id: sorts.article,
            amount: by.number,
            comparison: stored.order.on_the_wire(),
            chest_ids: numbers(&stored.chests.items),
            type_item_ids: numbers(&sorts.picks.items),
            furni_source: Some(sorts.picks.source.number()),
            furni_source2: Some(stored.chests.source.number()),
            reference_furni_source: what.furni.source.number(),
            reference_user_source: what.users.number(),
            amount_mode: by.is_variable.into(),
            value_target: Some(what.holder.on_the_wire()),
            amount_variable_token: Some(name(variable)),
            quantifier,
        }),
    }
}
