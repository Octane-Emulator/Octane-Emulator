//! What boxes about games are written down as: teams, points and clocks.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    BoxKind, Check, CheckKind, Choice, ClockCheck, ClockOrder, ClockReading, ClockShift,
    Comparison, Contest, Deed, EffectKind, Enlisting, FurniSource, GameCheck, GameCheckKind,
    HighScoreCheck, Picks, Play, PlayKind, Quantifier, Reward, Setup, Side, Sport, Standing,
    Trigger, TriggerKind, UserSource, Wealth,
};
use polaris_game::furniture::{Clock, Nature};
use serde::{Deserialize, Serialize};

use super::link::{common, those_there};
use super::{Source, Text, numbers};

/// The text of a trigger that waits for a score.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ScoredText {
    score: i32,
    team_type: i32,
}

/// The text of one that waits for a time on a clock.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TickedText {
    minutes: i32,
    half_second_steps: i32,
    furni_source: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of an effect that puts people in a team.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct EnlistingText {
    #[serde(skip_serializing_if = "Option::is_none")]
    team: Option<String>,
    team_type: i32,
    delay: i32,
    user_source: i32,
    join_mode: i32,
}

/// The text of one that takes them out of it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DischargeText {
    delay: i32,
    user_source: i32,
}

/// The text of one that gives people points.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RewardText {
    score: i32,
    operation: i32,
    delay: i32,
    user_source: i32,
    times_per_game: i32,
}

/// The text of one that gives a team some.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TeamRewardText {
    score: i32,
    operation: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    team: Option<String>,
    delay: i32,
    times_per_game: i32,
}

/// The text of one that has clocks do something.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct OrderText {
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    action: i32,
    furni_source: i32,
}

/// The text of one that has another time on them.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShiftText {
    #[serde(default)]
    delay: i32,
    #[serde(default, deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    #[serde(default)]
    operator: i32,
    #[serde(default)]
    furni_source: i32,
    #[serde(default)]
    minutes: i32,
    #[serde(default)]
    half_second_steps: i32,
}

/// One that cannot be read sets a clock to nothing. In one that can be, what is left out is zero.
impl Default for ShiftText {
    fn default() -> Self {
        Self {
            delay: 0,
            item_ids: Vec::new(),
            operator: ClockShift::To.number(),
            furni_source: 0,
            minutes: 0,
            half_second_steps: 0,
        }
    }
}

/// The text of a condition about being in a team.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PlaysText {
    team_color: Option<String>,
    user_source: i32,
    quantifier: Option<i32>,
}

/// The text of one about the score of a team.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScoreText {
    #[serde(default)]
    team_type: i32,
    #[serde(default)]
    comparison: i32,
    #[serde(default)]
    score: i32,
    #[serde(default)]
    user_source: i32,
    #[serde(default)]
    quantifier: i32,
}

/// The text of one about its place.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaceText {
    #[serde(default)]
    team_type: i32,
    #[serde(default)]
    placement: i32,
    #[serde(default)]
    user_source: i32,
    #[serde(default)]
    quantifier: i32,
}

/// The text of one about the time on clocks.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClocksText {
    #[serde(default)]
    comparison: i32,
    #[serde(default)]
    minutes: i32,
    #[serde(default)]
    half_second_steps: i32,
    #[serde(default)]
    furni_source: i32,
    #[serde(default)]
    quantifier: i32,
    #[serde(default, deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of an effect that gives people points on boards for the best scores.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RaisingText {
    amount: i32,
    delay: i32,
    user_source: i32,
}

/// The text of one that only waits.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct WaitingText {
    delay: i32,
}

/// The text of a condition about what people have scored on such boards.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HighScoreText {
    points: i32,
    comparison: i32,
    user_source: i32,
    quantifier: i32,
    #[serde(deserialize_with = "those_there")]
    board_ids: Vec<i32>,
}

/// One that cannot be read asks whether the red team has no points. In one that can be, what is left out is zero.
impl Default for ScoreText {
    fn default() -> Self {
        Self {
            team_type: 1,
            comparison: 1,
            score: 0,
            user_source: 0,
            quantifier: 0,
        }
    }
}

/// The same for whether it is first.
impl Default for PlaceText {
    fn default() -> Self {
        Self {
            team_type: 1,
            placement: 1,
            user_source: 0,
            quantifier: 0,
        }
    }
}

/// And for whether clocks have nothing on them.
impl Default for ClocksText {
    fn default() -> Self {
        Self {
            comparison: 1,
            minutes: 0,
            half_second_steps: 0,
            furni_source: 0,
            quantifier: 0,
            item_ids: Vec::new(),
        }
    }
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Trigger(
            TriggerKind::Began
                | TriggerKind::Over
                | TriggerKind::Won
                | TriggerKind::Lost
                | TriggerKind::Scored
                | TriggerKind::Ticked
        ) | BoxKind::Effect(EffectKind::Play(_))
            | BoxKind::Condition {
                what: CheckKind::Game(_),
                ..
            }
    )
}

/// What such a text has in common with those of other boxes. Most of these boxes take one that cannot be made out for one
/// that nobody has set, and a few cannot be made out themselves then.
pub(super) fn fields(kind: BoxKind, text: &str) -> serde_json::Result<Text> {
    let is_strict = matches!(
        kind,
        BoxKind::Trigger(TriggerKind::Ticked)
            | BoxKind::Effect(EffectKind::Play(
                PlayKind::Enlist
                    | PlayKind::Reward { .. }
                    | PlayKind::RewardTeam
                    | PlayKind::OrderClock
            ))
            | BoxKind::Condition {
                what: CheckKind::Game(GameCheckKind::HighScore),
                ..
            }
    );
    let common = common(text);
    if is_strict {
        common
    } else {
        Ok(common.unwrap_or_default())
    }
}

/// Whether an old text cannot be made out at all: `4\t1` for a team, `5;0;4` for points, `5;0;1;4` for those of a team.
pub(super) fn is_broken(kind: BoxKind, old: &str) -> bool {
    let is_number = |part: &&str| part.parse::<i32>().is_ok();
    match kind {
        BoxKind::Effect(EffectKind::Play(PlayKind::Enlist)) => !old
            .trim_end_matches('\t')
            .split('\t')
            .take(2)
            .all(|part| is_number(&part)),
        BoxKind::Effect(EffectKind::Play(
            kind @ (PlayKind::Reward { .. } | PlayKind::RewardTeam),
        )) => old_reward(kind, old).is_some_and(|parts| !parts.iter().all(is_number)),
        _ => false,
    }
}

/// The parts of an old text about points that count: how many, the team if it is about one, and how long the effect waits.
fn old_reward(kind: PlayKind, old: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = old.trim_end_matches(';').split(';').collect();
    match *parts {
        [points, _, delay] if kind != PlayKind::RewardTeam => Some(vec![points, delay]),
        [points, _, team, delay] if kind == PlayKind::RewardTeam => Some(vec![points, team, delay]),
        _ => None,
    }
}

/// How long an old text says that an effect waits.
pub(super) fn old_delay(kind: PlayKind, old: &str) -> &str {
    match kind {
        PlayKind::Enlist => old.split('\t').next().unwrap_or_default(),
        PlayKind::Discharge { .. } | PlayKind::WipeHighScores => old,
        PlayKind::Reward { .. } | PlayKind::RewardTeam => old_reward(kind, old)
            .and_then(|parts| parts.last().copied())
            .unwrap_or_default(),
        _ => "",
    }
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

fn furni(source: i32) -> FurniSource {
    let source = FurniSource::of(source).filter(|&source| source != FurniSource::SecondPicks);
    source.unwrap_or_default()
}

fn any(quantifier: Quantifier) -> i32 {
    (quantifier == Quantifier::Any).into()
}

/// The team of a name, or the red one if there is none of that.
fn side(name: Option<&str>) -> Side {
    name.and_then(Side::named).unwrap_or(Side::RED)
}

impl Source<'_> {
    pub(super) fn game_trigger(&self, kind: TriggerKind) -> Trigger {
        match kind {
            TriggerKind::Began | TriggerKind::Over => Trigger::Round {
                is_over: kind == TriggerKind::Over,
            },
            TriggerKind::Won | TriggerKind::Lost => Trigger::Result {
                has_won: kind == TriggerKind::Won,
            },
            TriggerKind::Scored => {
                let text = self.own_fields().unwrap_or_else(|| ScoredText {
                    score: self.old.parse().unwrap_or_default(),
                    team_type: 0,
                });
                Trigger::Scored {
                    score: text.score.clamp(0, Contest::MOST),
                    side: Side::played(text.team_type).unwrap_or(Side::NONE),
                }
            }
            _ => {
                let text: TickedText = self.own_fields().unwrap_or_default();
                let items = self.counters(text.item_ids);
                let source = match furni(text.furni_source) {
                    source @ (FurniSource::Picked | FurniSource::Selector) => source,
                    _ if items.is_empty() => FurniSource::Trigger,
                    _ => FurniSource::Picked,
                };
                Trigger::Ticked {
                    picks: Picks { source, items },
                    time: ClockReading::new(text.minutes, text.half_second_steps),
                }
            }
        }
    }

    /// Those of some furniture that are clocks that count up.
    fn counters(&self, ids: Vec<i32>) -> Vec<ItemId> {
        let mut clocks = self.present(ids);
        clocks.retain(|&id| {
            let clock = self.arrangement.item(id);
            clock.is_some_and(|item| item.definition.kind.nature == Nature::Clock(Clock::Up))
        });
        clocks
    }

    pub(super) fn game_play(&self, kind: PlayKind) -> Play {
        match kind {
            PlayKind::Enlist => Play::Enlist(self.enlisting()),
            PlayKind::Discharge { is_for_all } => {
                let text: DischargeText = self.own_fields().unwrap_or_default();
                Play::Discharge {
                    users: users(text.user_source),
                    is_for_all,
                }
            }
            PlayKind::Reward { says_who } => {
                let text = self.own_fields().unwrap_or_else(|| RewardText {
                    score: self.old_number_of(kind, 0),
                    ..RewardText::default()
                });
                Play::Reward {
                    reward: Reward {
                        points: text.score,
                        is_taken: text.operation == 1,
                        times: Reward::times(text.times_per_game),
                    },
                    users: users(text.user_source),
                    says_who,
                }
            }
            PlayKind::RaiseHighScores => {
                let text: RaisingText = self.own_fields().unwrap_or_default();
                Play::RaiseHighScores {
                    points: text.amount,
                    users: users(text.user_source),
                }
            }
            PlayKind::WipeHighScores => Play::WipeHighScores,
            PlayKind::RewardTeam => {
                let text: Option<TeamRewardText> = self.own_fields();
                let is_old = text.is_none();
                let text = text.unwrap_or_else(|| TeamRewardText {
                    score: self.old_number_of(kind, 0),
                    ..TeamRewardText::default()
                });
                let old = old_reward(kind, self.old).filter(|_| is_old);
                Play::RewardTeam {
                    reward: Reward {
                        points: text.score,
                        is_taken: text.operation == 1,
                        times: Reward::times(text.times_per_game),
                    },
                    side: match old {
                        Some(_) => Side::of(self.old_number_of(kind, 1)).unwrap_or(Side::NONE),
                        None => side(text.team.as_deref()),
                    },
                }
            }
            PlayKind::OrderClock => {
                let text: OrderText = self.own_fields().unwrap_or_default();
                Play::OrderClock {
                    picks: Picks {
                        source: furni(text.furni_source),
                        items: self.present(text.item_ids),
                    },
                    order: ClockOrder::of(text.action),
                }
            }
            PlayKind::ShiftClock => {
                let text: ShiftText = self.own_fields().unwrap_or_default();
                Play::ShiftClock {
                    picks: Picks {
                        source: furni(text.furni_source),
                        items: self.present(text.item_ids),
                    },
                    shift: ClockShift::of(text.operator),
                    by: ClockReading::new(text.minutes, text.half_second_steps),
                }
            }
        }
    }

    /// One of the numbers of an old text about points.
    fn old_number_of(&self, kind: PlayKind, index: usize) -> i32 {
        let parts = old_reward(kind, self.old).unwrap_or_default();
        let number = parts.get(index).and_then(|part| part.parse().ok());
        number.unwrap_or_default()
    }

    fn enlisting(&self) -> Enlisting {
        let Some(text) = self.own_fields::<EnlistingText>() else {
            let number = self.old.split('\t').nth(1);
            let number = number.and_then(|number| number.parse().ok());
            return Enlisting {
                side: number.map_or(Side::RED, |number| Side::of(number).unwrap_or(Side::NONE)),
                ..Enlisting::default()
            };
        };
        Enlisting {
            side: side(text.team.as_deref()),
            sport: Sport::of(text.team_type),
            choice: Choice::of(text.join_mode),
            users: users(text.user_source),
        }
    }

    pub(super) fn game_check(&self, kind: GameCheckKind) -> GameCheck {
        match kind {
            GameCheckKind::Plays { says_who } => self.plays(says_who),
            GameCheckKind::Score => {
                let text: ScoreText = self.own_fields().unwrap_or_default();
                GameCheck::Contest(Contest {
                    side: Contest::side(text.team_type),
                    is: Standing::Score {
                        comparison: Comparison::of(text.comparison),
                        points: text.score.clamp(0, Contest::MOST),
                    },
                    users: users(text.user_source),
                    quantifier: super::quantifier(text.quantifier == 1),
                })
            }
            GameCheckKind::Place => {
                let text: PlaceText = self.own_fields().unwrap_or_default();
                GameCheck::Contest(Contest {
                    side: Contest::side(text.team_type),
                    is: Standing::Place(Contest::place(text.placement)),
                    users: users(text.user_source),
                    quantifier: super::quantifier(text.quantifier == 1),
                })
            }
            GameCheckKind::Clocks => {
                let text: ClocksText = self.own_fields().unwrap_or_default();
                GameCheck::Clocks(ClockCheck {
                    picks: Picks {
                        source: furni(text.furni_source),
                        items: self.counters(text.item_ids),
                    },
                    comparison: Comparison::of(text.comparison),
                    with: ClockReading::new(text.minutes, text.half_second_steps),
                    quantifier: super::quantifier(text.quantifier == 1),
                })
            }
            GameCheckKind::BanzaiRuns => GameCheck::BanzaiRuns,
            GameCheckKind::HighScore => {
                let Some(text) = self.own_fields::<HighScoreText>() else {
                    return GameCheck::HighScore(HighScoreCheck::default());
                };
                GameCheck::HighScore(HighScoreCheck {
                    boards: text.board_ids.into_iter().map(ItemId::new).collect(),
                    order: Wealth::order(text.comparison),
                    points: text.points.max(0),
                    users: users(text.user_source),
                    quantifier: super::quantifier(text.quantifier == 1),
                })
            }
        }
    }

    /// Before it could be said of how many of them it is to be so, it was enough if it was of one. One that cannot be made
    /// out is about all of them.
    fn plays(&self, says_who: bool) -> GameCheck {
        let is_sound = |text: &str| serde_json::from_str::<PlaysText>(text).is_ok();
        let (side, users, is_any) = if self.text.is_none() {
            match self.old.parse() {
                Ok(number) => (Side::of(number).unwrap_or(Side::RED), 0, true),
                Err(_) => (Side::RED, 0, false),
            }
        } else if is_sound(self.all) {
            let text: PlaysText = self.own_fields().unwrap_or_default();
            let is_any = text.quantifier.unwrap_or(1) == 1;
            (side(text.team_color.as_deref()), text.user_source, is_any)
        } else {
            (Side::RED, 0, false)
        };
        GameCheck::Plays {
            side,
            users: self::users(users),
            quantifier: super::quantifier(is_any),
            says_who,
        }
    }
}

/// The text of such a box, or nothing if it is another. Some have nothing to write down.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    match setup {
        Setup::Trigger(trigger) => write_trigger(trigger),
        Setup::Effect(effect) => match &effect.deed {
            Deed::Play(play) => Some(write_play(play, effect.delay.number())),
            _ => None,
        },
        Setup::Condition(condition) => match &condition.check {
            Check::Game(check) => Some(write_check(check)),
            _ => None,
        },
        _ => None,
    }
}

fn write_trigger(trigger: &Trigger) -> Option<serde_json::Result<String>> {
    Some(match trigger {
        Trigger::Round { .. } | Trigger::Result { .. } => Ok(String::new()),
        Trigger::Scored { score, side } => serde_json::to_string(&ScoredText {
            score: *score,
            team_type: side.number(),
        }),
        Trigger::Ticked { picks, time } => serde_json::to_string(&TickedText {
            minutes: time.minutes.into(),
            half_second_steps: time.halves.into(),
            furni_source: picks.source.number(),
            item_ids: numbers(&picks.items),
        }),
        _ => return None,
    })
}

fn write_play(play: &Play, delay: i32) -> serde_json::Result<String> {
    let named = |side: Side| Some(side.name().to_owned());
    match play {
        Play::Enlist(enlisting) => serde_json::to_string(&EnlistingText {
            team: named(enlisting.side),
            team_type: enlisting.sport.number(),
            delay,
            user_source: enlisting.users.number(),
            join_mode: enlisting.choice.number(),
        }),
        Play::Discharge { users, .. } => serde_json::to_string(&DischargeText {
            delay,
            user_source: users.number(),
        }),
        Play::Reward { reward, users, .. } => serde_json::to_string(&RewardText {
            score: reward.points,
            operation: reward.is_taken.into(),
            delay,
            user_source: users.number(),
            times_per_game: reward.times.into(),
        }),
        Play::RewardTeam { reward, side } => serde_json::to_string(&TeamRewardText {
            score: reward.points,
            operation: reward.is_taken.into(),
            team: named(*side),
            delay,
            times_per_game: reward.times.into(),
        }),
        Play::OrderClock { picks, order } => serde_json::to_string(&OrderText {
            delay,
            item_ids: numbers(&picks.items),
            action: order.number(),
            furni_source: picks.source.number(),
        }),
        Play::ShiftClock { picks, shift, by } => serde_json::to_string(&ShiftText {
            delay,
            item_ids: numbers(&picks.items),
            operator: shift.number(),
            furni_source: picks.source.number(),
            minutes: by.minutes.into(),
            half_second_steps: by.halves.into(),
        }),
        Play::RaiseHighScores { points, users } => serde_json::to_string(&RaisingText {
            amount: *points,
            delay,
            user_source: users.number(),
        }),
        Play::WipeHighScores => serde_json::to_string(&WaitingText { delay }),
    }
}

fn write_check(check: &GameCheck) -> serde_json::Result<String> {
    match check {
        GameCheck::Plays {
            side,
            users,
            quantifier,
            ..
        } => serde_json::to_string(&PlaysText {
            team_color: Some(side.name().to_owned()),
            user_source: users.number(),
            quantifier: Some(any(*quantifier)),
        }),
        GameCheck::Contest(contest) => {
            let team_type = contest.side.number();
            let user_source = contest.users.number();
            let quantifier = any(contest.quantifier);
            match contest.is {
                Standing::Score { comparison, points } => serde_json::to_string(&ScoreText {
                    team_type,
                    comparison: comparison.number(),
                    score: points,
                    user_source,
                    quantifier,
                }),
                Standing::Place(place) => serde_json::to_string(&PlaceText {
                    team_type,
                    placement: place.into(),
                    user_source,
                    quantifier,
                }),
            }
        }
        GameCheck::BanzaiRuns => Ok(String::new()),
        GameCheck::HighScore(check) => serde_json::to_string(&HighScoreText {
            points: check.points,
            comparison: check.order.on_the_wire(),
            user_source: check.users.number(),
            quantifier: any(check.quantifier),
            board_ids: numbers(&check.boards),
        }),
        GameCheck::Clocks(check) => serde_json::to_string(&ClocksText {
            comparison: check.comparison.number(),
            minutes: check.with.minutes.into(),
            half_second_steps: check.with.halves.into(),
            furni_source: check.picks.source.number(),
            quantifier: any(check.quantifier),
            item_ids: numbers(&check.picks.items),
        }),
    }
}
