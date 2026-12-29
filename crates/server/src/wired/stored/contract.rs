//! What contracts are written down as, and the boxes that have people deal by them or wait for that.

use polaris_game::ItemId;
use polaris_game::furniture::wired::contract::{
    Clause, Contract, ContractKind, Dealing, Element, Good, Layout, Repeats, Rescission, Times,
};
use polaris_game::furniture::wired::{
    BoxKind, Deed, Earnings, EffectKind, Extra, ExtraKind, FurniSource, Holder, Operand, Picks,
    Setup, Subject, Trigger, TriggerKind, UserSource, Variable,
};
use serde::{Deserialize, Serialize};

use super::chest::source;
use super::link::those_there;
use super::variable::{made, token, users};
use super::{Source, numbers};

/// The number for whoever gives what they like.
const DONATION: i32 = 0;

/// Everything that is said by numbers as elsewhere: what furniture is, and what somebody gets.
const FURNITURE: i32 = 1;
const RECEIVED: i32 = 1;

/// Something that somebody gives or gets.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ClauseText {
    direction: i32,
    currency_type: i32,
    amount: i32,
    kind: i32,
    wall_item: bool,
    base_item_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster_id: Option<String>,
}

type ClauseTexts = Vec<Option<ClauseText>>;

/// The text of a contract. What it says is there twice: as it was in the oldest rooms, with one way to pay, and in full.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ContractText {
    #[serde(skip_serializing_if = "Option::is_none")]
    terms: Option<ClauseTexts>,
    chest_ids: Option<Vec<Option<i32>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    give_rules: Option<Vec<Option<ClauseTexts>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    get_rule: Option<ClauseTexts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_mode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    receive_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layout_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reward_category: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    show_dialog: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reward_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_contract: Option<BespokeText>,
}

/// What a bespoke contract says.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct BespokeText {
    payment: Option<ElementText>,
    reward: Option<ElementText>,
    payment_source: Option<i32>,
    reward_source: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_reference_furni: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reward_reference_furni: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payment_reference_user: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reward_reference_user: Option<i32>,
    #[serde(deserialize_with = "those_there")]
    payment_furni: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    reward_furni: Vec<i32>,
}

/// One side of it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ElementText {
    enabled: bool,
    #[serde(rename = "type")]
    kind: i32,
    from_variable: bool,
    amount: Option<i32>,
    target: Option<i32>,
    variable_id: i32,
}

/// The text of an effect that has people deal.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DealingText {
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    contract_ids: Vec<i32>,
    chest_ids: Option<Vec<Option<i32>>>,
    mode: Option<i32>,
    multiplier: Option<i32>,
    multiplier_from_variable: bool,
    multiplier_target: Option<i32>,
    multiplier_variable_id: i32,
    timeout_enabled: bool,
    timeout_seconds: Option<i32>,
    furni_source: Option<i32>,
    furni_source2: Option<i32>,
    furni_source3: Option<i32>,
    user_source: Option<i32>,
    user_source2: Option<i32>,
}

/// The text of one that has somebody stop.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RescissionText {
    delay: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_criteria: Option<i32>,
    #[serde(deserialize_with = "those_there")]
    contract_ids: Vec<i32>,
    furni_source: Option<i32>,
}

/// The text of a trigger that waits for what comes of a deal.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DealtText {
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// Whether what a box is written down as has fields that are something else in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Deal | EffectKind::Rescind)
            | BoxKind::Trigger(TriggerKind::Dealt | TriggerKind::Undealt)
            | BoxKind::Extra(ExtraKind::Contract(_))
    )
}

fn clauses(texts: ClauseTexts) -> impl Iterator<Item = (bool, Clause)> {
    let texts = texts.into_iter().flatten().filter(|text| text.amount > 0);
    texts.map(|text| {
        let clause = Clause {
            what: if text.kind == FURNITURE {
                Good::Furniture {
                    is_wall: text.wall_item,
                    article: text.base_item_id,
                    poster: text.poster_id.unwrap_or_default(),
                }
            } else {
                Good::Money(text.currency_type)
            },
            amount: text.amount,
        };
        (text.direction == RECEIVED, clause)
    })
}

fn all(texts: ClauseTexts) -> Vec<Clause> {
    clauses(texts).map(|(_, clause)| clause).collect()
}

impl Source<'_> {
    fn those_known(&self, items: Option<Vec<Option<i32>>>) -> Vec<ItemId> {
        self.present(items.into_iter().flatten().flatten())
    }

    pub(super) fn contract(&self, kind: ContractKind) -> Contract {
        let mut contract = Contract::fresh(kind);
        let Some(text) = self.own_fields::<ContractText>() else {
            return contract;
        };
        contract.chests = self.those_known(text.chest_ids);
        contract.bespoke = match text.custom_contract {
            Some(bespoke) if kind == ContractKind::Bespoke => Some(Box::new(self.bespoke(bespoke))),
            _ => None,
        };
        if text.give_rules.is_some() || text.get_rule.is_some() {
            let prices = text.give_rules.into_iter().flatten().flatten();
            contract.prices = prices.map(all).collect();
            contract.returns = text.get_rule.map(all).unwrap_or_default();
        } else if let Some(terms) = text.terms {
            let (got, given): (Vec<_>, Vec<_>) = clauses(terms).partition(|(is_got, _)| *is_got);
            let only = |clauses: Vec<(bool, Clause)>| {
                let clauses = clauses.into_iter().map(|(_, clause)| clause);
                clauses.collect::<Vec<Clause>>()
            };
            (contract.prices, contract.returns) = (vec![only(given)], only(got));
        }
        if contract.prices.is_empty() {
            contract.prices.push(Vec::new());
        }
        contract.is_donation = text.payment_mode == Some(DONATION);
        contract.request = Contract::request(&text.receive_text.unwrap_or_default());
        let layout = text.layout_type.as_deref().and_then(Layout::of);
        contract.layout = layout.unwrap_or_default();
        contract.earnings = Earnings::of(text.reward_category.unwrap_or_default());
        contract.is_shown = text.show_dialog.unwrap_or_default();
        contract.praise = Contract::praise(&text.reward_text.unwrap_or_default());
        contract
    }

    fn bespoke(&self, text: BespokeText) -> [Element; 2] {
        let side = |element: Option<ElementText>,
                    (models, usual): (Option<i32>, FurniSource),
                    (furni, people): (Option<i32>, Option<i32>),
                    items: Vec<i32>| {
            let is_reward = usual == FurniSource::SecondPicks;
            let fresh = Element::fresh(is_reward);
            let element = element.unwrap_or_default();
            let variable = token(None, element.variable_id).filter(|_| element.from_variable);
            Element {
                is_on: element.enabled,
                is_furniture: element.kind == FURNITURE,
                amount: Operand {
                    is_variable: variable.is_some(),
                    number: Element::number(element.amount.unwrap_or(1)),
                    what: Subject {
                        variable,
                        holder: element.target.map_or(Holder::Room, Holder::rewarded),
                        furni: Picks {
                            source: source(furni, FurniSource::Selector),
                            items: Vec::new(),
                        },
                        users: people.map_or(UserSource::Selector, users),
                        cell: None,
                    },
                    ..fresh.amount
                },
                models: Picks {
                    source: source(models, usual),
                    items: self.present(items),
                },
            }
        };
        [
            side(
                text.payment,
                (text.payment_source, FurniSource::Picked),
                (text.payment_reference_furni, text.payment_reference_user),
                text.payment_furni,
            ),
            side(
                text.reward,
                (text.reward_source, FurniSource::SecondPicks),
                (text.reward_reference_furni, text.reward_reference_user),
                text.reward_furni,
            ),
        ]
    }

    pub(super) fn dealing(&self) -> Dealing {
        let fresh = Dealing::default();
        let Some(text) = self.own_fields::<DealingText>() else {
            return fresh;
        };
        let mut contracts = self.present(text.contract_ids);
        // In the oldest rooms chests and contracts were picked together.
        let chests = if text.chest_ids.is_some() {
            self.those_known(text.chest_ids)
        } else {
            let is_chest = |id: &ItemId| {
                let item = self.arrangement.item(*id);
                item.is_some_and(|item| item.chest.is_some())
            };
            let (chests, others) = contracts.into_iter().partition(is_chest);
            contracts = others;
            chests
        };
        let (is_timed, seconds) = match text.timeout_seconds {
            Some(seconds) => (text.timeout_enabled, Dealing::seconds(Some(seconds))),
            None => Dealing::once(),
        };
        let variable =
            token(None, text.multiplier_variable_id).filter(|_| text.multiplier_from_variable);
        Dealing {
            chests: Picks {
                source: source(text.furni_source, FurniSource::Picked),
                items: chests,
            },
            contracts: Picks {
                source: source(text.furni_source2, FurniSource::SecondPicks),
                items: contracts,
            },
            repeats: Repeats::of(text.mode.unwrap_or_default()),
            times: Operand {
                is_variable: variable.is_some(),
                number: Times::number_of(text.multiplier.unwrap_or(1)),
                what: Subject {
                    variable,
                    holder: text
                        .multiplier_target
                        .map_or(Holder::Room, Holder::rewarded),
                    furni: Picks {
                        source: source(text.furni_source3, FurniSource::Selector),
                        items: Vec::new(),
                    },
                    users: text.user_source2.map_or(UserSource::Selector, users),
                    cell: None,
                },
                ..fresh.times
            },
            is_timed,
            seconds,
            users: users(text.user_source.unwrap_or_default()),
        }
    }

    pub(super) fn rescission(&self) -> Rescission {
        let Some(text) = self.own_fields::<RescissionText>() else {
            return Rescission::default();
        };
        let Some(matching) = text.match_criteria else {
            return Rescission {
                is_old: true,
                ..Rescission::default()
            };
        };
        Rescission {
            contracts: Picks {
                source: source(text.furni_source, FurniSource::Picked),
                items: self.present(text.contract_ids),
            },
            is_any: matching == 1,
            is_old: false,
        }
    }

    pub(super) fn dealt(&self, has_failed: bool) -> Trigger {
        let text: DealtText = self.own_fields().unwrap_or_default();
        let mut by = Vec::new();
        for id in text.item_ids.into_iter().filter(|id| *id > 0) {
            let id = ItemId::new(id);
            if !by.contains(&id) {
                by.push(id);
            }
        }
        Trigger::Dealt { by, has_failed }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Effect(effect) => match &effect.deed {
            Deed::Deal(dealing) => write_dealing(dealing, effect.delay.number()),
            Deed::Rescind(rescission) => serde_json::to_string(&RescissionText {
                delay: effect.delay.number(),
                match_criteria: (!rescission.is_old).then(|| rescission.is_any.into()),
                contract_ids: numbers(&rescission.contracts.items),
                furni_source: Some(rescission.contracts.source.number()),
            }),
            _ => return None,
        },
        Setup::Trigger(Trigger::Dealt { by, .. }) if by.is_empty() => Ok(String::new()),
        Setup::Trigger(Trigger::Dealt { by, .. }) => serde_json::to_string(&DealtText {
            item_ids: numbers(by),
        }),
        Setup::Extra(Extra::Contract(contract)) => write_contract(contract),
        _ => return None,
    })
}

fn write_clauses(clauses: &[Clause], is_got: bool) -> ClauseTexts {
    let texts = clauses.iter().map(|clause| {
        let text = ClauseText {
            direction: is_got.into(),
            amount: clause.amount,
            ..ClauseText::default()
        };
        Some(match &clause.what {
            Good::Money(currency) => ClauseText {
                currency_type: *currency,
                ..text
            },
            Good::Furniture {
                is_wall,
                article,
                poster,
            } => ClauseText {
                kind: FURNITURE,
                wall_item: *is_wall,
                base_item_id: *article,
                poster_id: Some(poster.clone()),
                ..text
            },
        })
    });
    texts.collect()
}

fn write_contract(contract: &Contract) -> serde_json::Result<String> {
    let chests = numbers(&contract.chests).into_iter().map(Some).collect();
    if let Some(sides) = &contract.bespoke {
        return serde_json::to_string(&ContractText {
            chest_ids: Some(chests),
            custom_contract: Some(write_bespoke(sides)),
            ..ContractText::default()
        });
    }
    let mut terms: ClauseTexts = Vec::new();
    for price in &contract.prices {
        terms.extend(write_clauses(price, false));
    }
    terms.extend(write_clauses(&contract.returns, true));
    let prices = contract.prices.iter();
    let said = |text: &String| Some(text.clone()).filter(|text| !text.is_empty());
    serde_json::to_string(&ContractText {
        terms: Some(terms),
        chest_ids: Some(chests),
        give_rules: Some(
            prices
                .map(|price| Some(write_clauses(price, false)))
                .collect(),
        ),
        get_rule: Some(write_clauses(&contract.returns, true)),
        payment_mode: contract.is_donation.then_some(DONATION),
        receive_text: said(&contract.request),
        layout_type: (contract.layout != Layout::Generic)
            .then(|| contract.layout.name().to_owned()),
        reward_category: (contract.earnings != Earnings::Games).then(|| contract.earnings.number()),
        show_dialog: contract.is_shown.then_some(true),
        reward_text: said(&contract.praise),
        custom_contract: None,
    })
}

fn write_bespoke([price, reward]: &[Element; 2]) -> BespokeText {
    let side = |side: &Element| {
        Some(ElementText {
            enabled: side.is_on,
            kind: side.is_furniture.into(),
            from_variable: side.amount.is_variable,
            amount: Some(side.amount.number),
            target: Some(side.amount.what.holder.on_the_wire()),
            variable_id: made(side.amount.what.variable.as_ref()),
        })
    };
    // What selectors find is usual, and is not said.
    let unusual = |number: i32| (number != FurniSource::Selector.number()).then_some(number);
    let furni = |side: &Element| unusual(side.amount.what.furni.source.number());
    let people = |side: &Element| unusual(side.amount.what.users.number());
    BespokeText {
        payment: side(price),
        reward: side(reward),
        payment_source: Some(price.models.source.number()),
        reward_source: Some(reward.models.source.number()),
        payment_reference_furni: furni(price),
        reward_reference_furni: furni(reward),
        payment_reference_user: people(price),
        reward_reference_user: people(reward),
        payment_furni: numbers(&price.models.items),
        reward_furni: numbers(&reward.models.items),
    }
}

fn write_dealing(dealing: &Dealing, delay: i32) -> serde_json::Result<String> {
    let by = &dealing.times;
    let variable: Option<&Variable> = by.what.variable.as_ref();
    let chests = numbers(&dealing.chests.items);
    serde_json::to_string(&DealingText {
        delay,
        contract_ids: numbers(&dealing.contracts.items),
        chest_ids: Some(chests.into_iter().map(Some).collect()),
        mode: Some(dealing.repeats.number()),
        multiplier: Some(by.number),
        multiplier_from_variable: by.is_variable,
        multiplier_target: Some(by.what.holder.on_the_wire()),
        multiplier_variable_id: made(variable),
        timeout_enabled: dealing.is_timed,
        timeout_seconds: Some(dealing.seconds),
        furni_source: Some(dealing.chests.source.number()),
        furni_source2: Some(dealing.contracts.source.number()),
        furni_source3: Some(by.what.furni.source.number()),
        user_source: Some(dealing.users.number()),
        user_source2: Some(by.what.users.number()),
    })
}
