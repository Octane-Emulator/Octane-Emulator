//! What boxes are written down as that get people further with what the whole hotel counts, those about groups, and those
//! that have quests and tasks of the day be variables.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    Aim, BoonKind, BoxKind, Deed, EffectKind, Enrolling, EnrollingKind, Enrolment, Extra,
    ExtraKind, FurniSource, Holder, Operand, Picks, Progress, ProgressKind, Pursuit, Setup,
    Subject, UserSource, Variable,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Source, Text};

/// The text of an effect that gets people one step further with an achievement.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct AchieveText {
    achievement: String,
    delay: i32,
    user_source: i32,
}

/// The text of one that gets them so much further.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct AdvanceText {
    achievement: String,
    mode: i32,
    amount: Option<i32>,
    delay: i32,
    user_source: i32,
    value_is_variable: bool,
    value_variable_id: i32,
    value_target: i32,
    value_furni_source: i32,
    value_user_source: i32,
}

/// The text of one about a task of a track.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TrackText {
    track_id: String,
    task_id: String,
    add_to_existing: bool,
    amount: i32,
    delay: i32,
    user_source: i32,
    amount_from_variable: bool,
    amount_target: i32,
    amount_variable_id: i32,
}

/// The text of one that has a track begin anew.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ResetText {
    track_id: String,
    delay: i32,
    user_source: i32,
}

/// The text of one that gives points for the best people of the hotel, or for the rare thing at its front, as far as it has to be right.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FameText {
    amount: i32,
    delay: i32,
    user_source: i32,
}

/// The text of one about a group. It has room for all that a newer box can be set to, and these have little of it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct EnrollingText {
    item_ids: Vec<Value>,
    item_ids2: Vec<Value>,
    int_params: Vec<i32>,
    text: String,
    furni_sources: Vec<i32>,
    user_sources: Vec<i32>,
    variable_id: String,
    quantifier: i32,
    delay: i32,
}

/// The text of an extra that names achievements.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct NamesText {
    achievements: Vec<Value>,
}

/// The text of a box about quests.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct QuestText {
    target_value: i32,
    variable_name: String,
    quest_name: String,
}

/// The same about tasks of the day.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TaskText {
    target_value: i32,
    task_name: String,
    variable_name: String,
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(
            EffectKind::Progress(_)
                | EffectKind::Enrol(_)
                | EffectKind::Grant(BoonKind::Fame | BoonKind::Rare)
        ) | BoxKind::Extra(ExtraKind::Achievements)
            | BoxKind::Pursuit(_)
    )
}

/// Whether an old text, `4\tLogin`, cannot be made out at all.
pub(super) fn is_broken(kind: BoxKind, old: &str) -> bool {
    let is_one = matches!(
        kind,
        BoxKind::Effect(
            EffectKind::Progress(ProgressKind::Achieve)
                | EffectKind::Grant(BoonKind::Fame | BoonKind::Rare)
        )
    );
    is_one && old_parts(old).is_some_and(|(delay, _)| delay.parse::<i32>().is_err())
}

/// How long such a text says that the effect waits.
pub(super) fn old_delay(kind: ProgressKind, old: &str) -> &str {
    let delay = old_parts(old).map(|(delay, _)| delay);
    delay
        .filter(|_| kind == ProgressKind::Achieve)
        .unwrap_or_default()
}

fn old_parts(old: &str) -> Option<(&str, &str)> {
    let (delay, what) = old.trim_end_matches('\t').split_once('\t')?;
    Some((delay, what.split('\t').next().unwrap_or_default()))
}

/// The fields of a text, where one that is there and empty is as good as not there.
fn fields<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    let mut fields: Map<String, Value> = serde_json::from_str(text)?;
    fields.retain(|_, value| !value.is_null());
    T::deserialize(Value::Object(fields))
}

/// What such a text has in common with those of other boxes, if all of it can be read. A box is as if nobody had set it if
/// anything in its text is of the wrong sort.
pub(super) fn common(kind: BoxKind, text: &str) -> serde_json::Result<Text> {
    let delay = match kind {
        BoxKind::Effect(EffectKind::Progress(ProgressKind::Achieve)) => {
            fields::<AchieveText>(text)?.delay
        }
        BoxKind::Effect(EffectKind::Progress(ProgressKind::Advance)) => {
            fields::<AdvanceText>(text)?.delay
        }
        BoxKind::Effect(EffectKind::Progress(ProgressKind::Track)) => {
            fields::<TrackText>(text)?.delay
        }
        BoxKind::Effect(EffectKind::Progress(ProgressKind::Reset)) => {
            fields::<ResetText>(text)?.delay
        }
        BoxKind::Effect(EffectKind::Enrol(_)) => fields::<EnrollingText>(text)?.delay.max(0),
        BoxKind::Effect(_) => fields::<FameText>(text)?.delay,
        _ => 0,
    };
    Ok(Text {
        delay: Some(delay),
        ..Text::default()
    })
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

fn made(number: i32) -> Option<Variable> {
    (number > 0).then(|| Variable::Made(ItemId::new(number)))
}

impl Source<'_> {
    pub(super) fn progress(&self, kind: ProgressKind) -> Progress {
        match kind {
            ProgressKind::Achieve => {
                let old = old_parts(self.old).map(|(_, name)| name.to_owned());
                let text = self.own_fields().unwrap_or_else(|| AchieveText {
                    achievement: old.unwrap_or_default(),
                    ..AchieveText::default()
                });
                Progress::Achieve {
                    name: text.achievement,
                    users: users(text.user_source),
                }
            }
            ProgressKind::Advance => self.advance(),
            ProgressKind::Track => {
                // What nobody has set does its task once.
                let text: TrackText = self.own_fields().unwrap_or_default();
                let variable = made(text.amount_variable_id);
                Progress::Track {
                    track: Progress::id(&text.track_id).unwrap_or_default(),
                    task: Progress::id(&text.task_id).unwrap_or_default(),
                    is_added: text.add_to_existing,
                    amount: Operand {
                        is_variable: text.amount_from_variable && variable.is_some(),
                        number: Progress::times(text.amount),
                        what: Subject {
                            variable,
                            holder: Progress::holder(text.amount_target),
                            ..Subject::default()
                        },
                        ..Operand::default()
                    },
                    users: users(text.user_source),
                }
            }
            ProgressKind::Reset => {
                let text: ResetText = self.own_fields().unwrap_or_default();
                Progress::Reset {
                    track: Progress::stored_reset_id(&text.track_id),
                    users: users(text.user_source),
                }
            }
        }
    }

    fn advance(&self) -> Progress {
        let text = self.own_fields().unwrap_or_else(|| AdvanceText {
            mode: 1,
            ..AdvanceText::default()
        });
        let variable = made(text.value_variable_id);
        Progress::Advance {
            name: Progress::name(&text.achievement).unwrap_or_default(),
            is_raised: text.mode == 0,
            amount: Operand {
                is_variable: text.value_is_variable && variable.is_some(),
                number: text.amount.unwrap_or(1).max(0),
                what: Subject {
                    variable,
                    holder: Holder::counted(text.value_target),
                    furni: Picks {
                        source: FurniSource::of(text.value_furni_source).unwrap_or_default(),
                        items: Vec::new(),
                    },
                    users: users(text.value_user_source),
                    cell: None,
                },
                ..Operand::default()
            },
            users: users(text.user_source),
        }
    }

    pub(super) fn enrolling(&self, kind: EnrollingKind) -> Enrolling {
        let text: EnrollingText = self.own_fields().unwrap_or_default();
        let number = |index: usize| text.int_params.get(index).copied().unwrap_or_default();
        Enrolling {
            guild: number(0),
            users: users(text.user_sources.first().copied().unwrap_or_default()),
            what: match kind {
                EnrollingKind::Invite => Enrolment::Invited,
                EnrollingKind::Remove => Enrolment::Removed {
                    withdraws: number(1),
                },
            },
        }
    }

    /// The achievements an extra names. The emulator reads a number there as well as what it is written as.
    pub(super) fn achievements(&self) -> Vec<String> {
        let text: NamesText = self.own_fields().unwrap_or_default();
        let names = text.achievements.into_iter().filter_map(|name| match name {
            Value::String(name) => Some(name),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(is_so) => Some(is_so.to_string()),
            _ => None,
        });
        let names: Vec<String> = names.collect();
        Progress::listed(names.iter().map(String::as_str))
    }

    pub(super) fn pursuit(&self, of: Aim) -> Pursuit {
        let text = match of {
            Aim::Task => {
                let text: TaskText = self.own_fields().unwrap_or_default();
                QuestText {
                    target_value: text.target_value,
                    variable_name: text.variable_name,
                    quest_name: text.task_name,
                }
            }
            Aim::Quest | Aim::Chain => self.own_fields().unwrap_or_default(),
        };
        Pursuit::new(of, &text.variable_name, &text.quest_name, text.target_value)
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Effect(effect) => {
            let delay = effect.delay.number();
            match &effect.deed {
                Deed::Progress(progress) => write_progress(progress, delay),
                Deed::Enrol(enrolling) => write_enrolling(enrolling, delay),
                _ => return None,
            }
        }
        Setup::Extra(Extra::Achievements(names)) => serde_json::to_string(&NamesText {
            achievements: names.iter().cloned().map(Value::String).collect(),
        }),
        Setup::Pursuit(pursuit) => write_pursuit(pursuit),
        _ => return None,
    })
}

fn write_progress(progress: &Progress, delay: i32) -> serde_json::Result<String> {
    match progress {
        Progress::Achieve { name, users } => serde_json::to_string(&AchieveText {
            achievement: name.clone(),
            delay,
            user_source: users.number(),
        }),
        Progress::Advance {
            name,
            is_raised,
            amount,
            users,
        } => serde_json::to_string(&AdvanceText {
            achievement: name.clone(),
            mode: (!is_raised).into(),
            amount: Some(amount.number),
            delay,
            user_source: users.number(),
            value_is_variable: amount.is_variable,
            value_variable_id: amount.what.made().map_or(0, ItemId::get),
            value_target: amount.what.holder.on_the_wire(),
            value_furni_source: amount.what.furni.source.number(),
            value_user_source: amount.what.users.number(),
        }),
        Progress::Track {
            track,
            task,
            is_added,
            amount,
            users,
        } => serde_json::to_string(&TrackText {
            track_id: track.clone(),
            task_id: task.clone(),
            add_to_existing: *is_added,
            amount: amount.number,
            delay,
            user_source: users.number(),
            amount_from_variable: amount.is_variable,
            amount_target: amount.what.holder.on_the_wire(),
            amount_variable_id: amount.what.made().map_or(0, ItemId::get),
        }),
        Progress::Reset { track, users } => serde_json::to_string(&ResetText {
            track_id: track.clone(),
            delay,
            user_source: users.number(),
        }),
    }
}

fn write_enrolling(enrolling: &Enrolling, delay: i32) -> serde_json::Result<String> {
    let int_params = match enrolling.what {
        Enrolment::Invited => vec![enrolling.guild],
        Enrolment::Removed { withdraws } => vec![enrolling.guild, withdraws],
    };
    serde_json::to_string(&EnrollingText {
        int_params,
        user_sources: vec![enrolling.users.number()],
        delay,
        ..EnrollingText::default()
    })
}

fn write_pursuit(pursuit: &Pursuit) -> serde_json::Result<String> {
    let (target_value, variable_name) = (pursuit.target, pursuit.name.clone());
    match pursuit.of {
        Aim::Task => serde_json::to_string(&TaskText {
            target_value,
            task_name: pursuit.code.clone(),
            variable_name,
        }),
        Aim::Quest | Aim::Chain => serde_json::to_string(&QuestText {
            target_value,
            variable_name,
            quest_name: pursuit.code.clone(),
        }),
    }
}
