//! What boxes are written down as that give people something of the hotel's, or that ask what they have.

use polaris_game::furniture::wired::{
    Boon, BoonKind, BoxKind, Check, CheckKind, Deed, EffectKind, Fund, FurniSource, Gift, Picks,
    Prize, Quantifier, Raffle, Setup, Stock, UserSource, Wealth,
};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::{Source, numbers};

/// The text of an effect that gives a badge, or takes one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct BadgeText {
    #[serde(skip_serializing_if = "Option::is_none")]
    badge: Option<String>,
    delay: i32,
    user_source: i32,
}

/// The text of one that gives so much of something.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct AmountText {
    amount: i32,
    delay: i32,
    user_source: i32,
}

/// The same where it is of what the rare thing at the front of the hotel is for.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RareText {
    delay: i32,
    amount: i32,
    user_source: i32,
}

/// The text of one that gives so much of any currency.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PointsText {
    points_type: i32,
    amount: i32,
    delay: i32,
    user_source: i32,
}

/// The text of one with prizes.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct RaffleText {
    limit: i32,
    given: i32,
    reward_time: i32,
    unique_rewards: bool,
    limit_interval: i32,
    rewards: Option<Vec<PrizeText>>,
    delay: i32,
    #[serde(rename = "userSource")]
    user_source: i32,
}

/// One of those.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct PrizeText {
    id: i32,
    badge: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<String>,
    probability: i32,
}

/// The text of a condition about a badge.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PinnedText {
    badge: Option<String>,
    user_source: i32,
    quantifier: Option<i32>,
}

/// The text of one about how much people have. The amount has another name where it is diamonds, and before it could be
/// said how it has to compare there had to be as much at least.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FundText {
    team_type: i32,
    operator: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<i32>,
    user_source: i32,
    quantifier: i32,
}

/// The text of one about furniture they have.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StockText {
    #[serde(default)]
    furni_source: i32,
    #[serde(default)]
    quantifier: i32,
    #[serde(default, deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// One that cannot be read is about any of it. In one that can be, what is left out stands for all.
impl Default for StockText {
    fn default() -> Self {
        Self {
            furni_source: 0,
            quantifier: 1,
            item_ids: Vec::new(),
        }
    }
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Grant(_) | EffectKind::Raffle)
            | BoxKind::Condition {
                what: CheckKind::Badge { .. } | CheckKind::Fund(_) | CheckKind::Stock,
                ..
            }
    )
}

/// How long an old text says that an effect waits: `4\tADM` for one thing, and the sixth of what stands between `:` for
/// prizes.
pub(super) fn old_delay(kind: EffectKind, old: &str) -> &str {
    let delay = match kind {
        EffectKind::Raffle => old.split(':').nth(5),
        EffectKind::Grant(
            BoonKind::Badge
            | BoonKind::BadgeLost
            | BoonKind::Respect
            | BoonKind::Fame
            | BoonKind::Rare,
        ) => old_gift(old).map(|(delay, _)| delay),
        _ => None,
    };
    delay.unwrap_or_default()
}

fn old_gift(old: &str) -> Option<(&str, &str)> {
    let (delay, what) = old.trim_end_matches('\t').split_once('\t')?;
    Some((delay, what.split('\t').next().unwrap_or_default()))
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

impl Source<'_> {
    pub(super) fn gift(&self, kind: BoonKind) -> Gift {
        let old = old_gift(self.old).map(|(_, what)| what);
        match kind {
            BoonKind::Badge | BoonKind::BadgeLost => {
                let text = self.own_fields().unwrap_or_else(|| BadgeText {
                    badge: old.map(str::to_owned),
                    ..BadgeText::default()
                });
                let code = text.badge.unwrap_or_default();
                Gift {
                    what: if kind == BoonKind::Badge {
                        Boon::Badge(code)
                    } else {
                        Boon::BadgeLost(code)
                    },
                    users: users(text.user_source),
                }
            }
            BoonKind::Points => {
                let text: PointsText = self.own_fields().unwrap_or_default();
                Gift {
                    what: Boon::Points {
                        of: text.points_type,
                        amount: text.amount,
                    },
                    users: users(text.user_source),
                }
            }
            _ => {
                let old = old.filter(|_| {
                    matches!(kind, BoonKind::Respect | BoonKind::Fame | BoonKind::Rare)
                });
                let text = self.own_fields().unwrap_or_else(|| AmountText {
                    amount: old.and_then(|old| old.parse().ok()).unwrap_or_default(),
                    ..AmountText::default()
                });
                Gift {
                    what: Boon::much(kind, text.amount),
                    users: users(text.user_source),
                }
            }
        }
    }

    pub(super) fn raffle(&self) -> Raffle {
        let text = self
            .own_fields::<RaffleText>()
            .unwrap_or_else(|| self.old_raffle().unwrap_or_default());
        let prizes = text.rewards.unwrap_or_default().into_iter();
        let prizes = prizes.map(|prize| Prize {
            number: prize.id,
            is_badge: prize.badge,
            what: prize.data.unwrap_or_default(),
            odds: Prize::odds(prize.probability),
        });
        Raffle {
            prizes: prizes.collect(),
            users: users(text.user_source),
            spacing: text.reward_time,
            every: text.limit_interval,
            is_each_once: text.unique_rewards,
            limit: text.limit,
            won: text.given,
        }
    }

    /// `5:2:1:1:3:4:1,0,ADM,50;2,1,credits#10,50`: the limit, how much has been won, how often anybody may, whether each
    /// prize is for everybody once, after how many of those they may again, how long the effect waits, and the prizes.
    fn old_raffle(&self) -> Option<RaffleText> {
        let mut parts = self.old.trim_end_matches(':').split(':');
        let mut number = || parts.next()?.parse::<i32>().ok();
        let (limit, given, reward_time) = (number()?, number()?, number()?);
        let is_each_once = number()? == 1;
        let (limit_interval, _) = (number()?, number()?);
        let prizes = parts.next().unwrap_or_default().split(';');
        let prizes = prizes.filter_map(|prize| {
            let parts: Vec<&str> = prize.split(',').collect();
            let [id, sort, what, odds, ..] = *parts else {
                return None;
            };
            Some(PrizeText {
                id: id.trim().parse().ok()?,
                badge: sort == "0",
                data: Some(what.to_owned()),
                probability: odds.trim().parse().ok()?,
            })
        });
        Some(RaffleText {
            limit,
            given,
            reward_time,
            unique_rewards: is_each_once,
            limit_interval,
            rewards: Some(prizes.collect()),
            ..RaffleText::default()
        })
    }

    pub(super) fn has_badge(&self, is_worn: bool) -> Check {
        let text = self.own_fields().unwrap_or_else(|| PinnedText {
            badge: Some(self.old.to_owned()),
            ..PinnedText::default()
        });
        Check::Wealth {
            has: Wealth::Badge {
                code: Wealth::code(&text.badge.unwrap_or_default()),
                is_worn,
            },
            users: users(text.user_source),
            quantifier: super::quantifier(text.quantifier.unwrap_or(1) == 1),
        }
    }

    pub(super) fn has_fund(&self, of: Fund) -> Check {
        let text: FundText = self.own_fields().unwrap_or_default();
        let amount = match of {
            Fund::Diamonds => text.amount,
            _ => text.score,
        };
        Check::Wealth {
            has: Wealth::Fund {
                of,
                order: Wealth::order(text.operator.unwrap_or(-1)),
                amount: Wealth::amount(amount.unwrap_or_default()),
                team: Wealth::team(text.team_type),
            },
            users: users(text.user_source),
            quantifier: super::quantifier(text.quantifier == 1),
        }
    }

    pub(super) fn has_stock(&self) -> Check {
        let text: StockText = self.own_fields().unwrap_or_default();
        let source = match FurniSource::of(text.furni_source) {
            Some(FurniSource::SecondPicks) | None => FurniSource::Trigger,
            Some(source) => source,
        };
        Check::Stock(Stock {
            picks: Picks {
                source,
                items: self.present(text.item_ids),
            },
            quantifier: super::quantifier(text.quantifier == 1),
        })
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Effect(effect) => {
            let delay = effect.delay.number();
            match &effect.deed {
                Deed::Grant(gift) => write_gift(gift, delay),
                Deed::Raffle(raffle) => write_raffle(raffle, delay),
                _ => return None,
            }
        }
        Setup::Condition(condition) => match &condition.check {
            Check::Wealth {
                has,
                users,
                quantifier,
            } => write_wealth(has, *users, any(*quantifier)),
            Check::Stock(stock) => serde_json::to_string(&StockText {
                furni_source: stock.picks.source.number(),
                quantifier: any(stock.quantifier),
                item_ids: numbers(&stock.picks.items),
            }),
            _ => return None,
        },
        _ => return None,
    })
}

fn any(quantifier: Quantifier) -> i32 {
    (quantifier == Quantifier::Any).into()
}

fn write_gift(gift: &Gift, delay: i32) -> serde_json::Result<String> {
    let user_source = gift.users.number();
    match &gift.what {
        Boon::Badge(code) | Boon::BadgeLost(code) => serde_json::to_string(&BadgeText {
            badge: Some(code.clone()),
            delay,
            user_source,
        }),
        &Boon::Points { of, amount } => serde_json::to_string(&PointsText {
            points_type: of,
            amount,
            delay,
            user_source,
        }),
        &Boon::Rare(amount) => serde_json::to_string(&RareText {
            delay,
            amount,
            user_source,
        }),
        &(Boon::Credits(amount)
        | Boon::Duckets(amount)
        | Boon::Diamonds(amount)
        | Boon::Respect(amount)
        | Boon::Score(amount)
        | Boon::Fame(amount)) => serde_json::to_string(&AmountText {
            amount,
            delay,
            user_source,
        }),
    }
}

fn write_raffle(raffle: &Raffle, delay: i32) -> serde_json::Result<String> {
    let prizes = raffle.prizes.iter().map(|prize| PrizeText {
        id: prize.number,
        badge: prize.is_badge,
        data: Some(prize.what.clone()),
        probability: prize.odds.into(),
    });
    serde_json::to_string(&RaffleText {
        limit: raffle.limit,
        given: raffle.won,
        reward_time: raffle.spacing,
        unique_rewards: raffle.is_each_once,
        limit_interval: raffle.every,
        rewards: Some(prizes.collect()),
        delay,
        user_source: raffle.users.number(),
    })
}

fn write_wealth(has: &Wealth, users: UserSource, quantifier: i32) -> serde_json::Result<String> {
    match has {
        Wealth::Badge { code, .. } => serde_json::to_string(&PinnedText {
            badge: Some(code.clone()),
            user_source: users.number(),
            quantifier: Some(quantifier),
        }),
        Wealth::Fund {
            of,
            order,
            amount,
            team,
        } => {
            let amount = Some(*amount);
            let is_diamonds = *of == Fund::Diamonds;
            serde_json::to_string(&FundText {
                team_type: (*team).into(),
                operator: Some(order.on_the_wire()),
                score: amount.filter(|_| !is_diamonds),
                amount: amount.filter(|_| is_diamonds),
                user_source: users.number(),
                quantifier,
            })
        }
    }
}
