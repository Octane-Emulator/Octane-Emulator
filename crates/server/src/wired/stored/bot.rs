//! What boxes are written down as that have bots or pets do something, or that wait for a bot.

use polaris_game::furniture::wired::{
    Act, ActKind, BoxKind, Cast, CastSource, Cue, Deed, EffectKind, FurniSource, Message, Picks,
    Setup, Speech, Trigger, TriggerKind, UserSource,
};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::{Source, numbers};

/// What the text has for the width of a bubble that is for the client to say.
const ANY_WIDTH: i32 = -1;

/// The text of a trigger that waits for a bot to be on furniture.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ArrivalText {
    bot_name: String,
    furni_source: i32,
    bot_source: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of one that waits for a bot to get to somebody.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MeetingText {
    bot_name: String,
    bot_source: i32,
}

/// The text of an effect that has bots go to furniture. Before it could be said where the bots come from, it was by their
/// name.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GoingText {
    #[serde(rename = "bot_name")]
    name: String,
    #[serde(deserialize_with = "those_there")]
    items: Vec<i32>,
    delay: i32,
    furni_source: i32,
    bot_source: Option<i32>,
}

/// The text of one that has them say something to everybody.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SpeechText {
    #[serde(rename = "bot_name")]
    name: String,
    mode: i32,
    message: String,
    delay: i32,
    /// Whom they say it to, if it is not everybody.
    #[serde(skip_serializing_if = "Option::is_none")]
    user_source: Option<i32>,
    bot_source: Option<i32>,
    bubble_width_override: Option<i32>,
    hide_bot_name: bool,
}

/// The text of one that has them bring something.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct BringingText {
    #[serde(rename = "bot_name")]
    name: String,
    #[serde(rename = "item_id")]
    item: i32,
    delay: i32,
    user_source: i32,
    bot_source: i32,
}

/// The text of one that has them go after people.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FollowingText {
    #[serde(rename = "bot_name")]
    name: String,
    mode: i32,
    delay: i32,
    user_source: i32,
    bot_source: Option<i32>,
}

/// The text of one that has them put on other clothes.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DressText {
    #[serde(rename = "bot_name")]
    name: String,
    look: String,
    delay: i32,
    bot_source: Option<i32>,
}

/// The text of one that has them dance.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct DanceText {
    delay: i32,
    bot_name: String,
    dance_type: i32,
}

/// The text of one that sends pets to furniture. It has a place for whatever a box of the newer sort could have.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RoamingText {
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    item_ids2: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    int_params: Vec<i32>,
    text: String,
    #[serde(deserialize_with = "those_there")]
    furni_sources: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    user_sources: Vec<i32>,
    variable_id: String,
    quantifier: i32,
    delay: i32,
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Trigger(TriggerKind::BotArrives | TriggerKind::BotMeets)
            | BoxKind::Effect(EffectKind::Cue(_))
    )
}

/// The parts of an old text, but for what is empty at its end.
fn parts(old: &str) -> Vec<&str> {
    old.trim_end_matches('\t').split('\t').collect()
}

/// How long an old text says that an effect waits, if there is as much of it as there has to be.
pub(super) fn old_delay(kind: ActKind, old: &str) -> &str {
    let parts = parts(old);
    let is_whole = match kind {
        ActKind::Teleport | ActKind::Walk => parts.len() >= 2,
        ActKind::Speak | ActKind::Address => parts.len() == 4,
        ActKind::Bring | ActKind::Follow => parts.len() == 3,
        ActKind::Dress => parts.len() >= 3,
        ActKind::Dance | ActKind::Roam => false,
    };
    let delay = parts.first().filter(|_| is_whole);
    delay.copied().unwrap_or_default()
}

fn cast(name: &str, source: Option<i32>) -> Cast {
    Cast {
        source: source.map_or(CastSource::Named, CastSource::of_bots),
        name: name.replace('\t', ""),
    }
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

fn figure(look: &str) -> Act {
    let look = if Act::is_figure(look) { look } else { "" };
    Act::Dress(look.to_owned())
}

impl Source<'_> {
    /// Furniture that is said to come from somewhere. If any was picked it is that, whatever set the trigger off.
    fn picked(&self, ids: Vec<i32>, source: i32) -> Picks {
        let items = self.present(ids);
        let source = match FurniSource::of(source) {
            Some(FurniSource::SecondPicks) | None => FurniSource::Trigger,
            Some(source) => source,
        };
        let source = match source {
            FurniSource::Trigger if !items.is_empty() => FurniSource::Picked,
            source => source,
        };
        Picks { source, items }
    }

    pub(super) fn arrival(&self) -> Trigger {
        let text = self.own_fields::<ArrivalText>().unwrap_or_else(|| {
            // `Robbie:5;6`, or just the name.
            let parts: Vec<&str> = self.old.trim_end_matches(':').split(':').collect();
            let (name, ids) = match *parts {
                [name] => (name, ""),
                [name, ids] => (name, ids),
                _ => ("", ""),
            };
            let ids = ids.split(';').filter_map(|id| id.parse().ok());
            ArrivalText {
                bot_name: name.to_owned(),
                item_ids: ids.collect(),
                ..ArrivalText::default()
            }
        });
        // Nothing comes along with a signal to a trigger.
        let signal = FurniSource::Signal.number();
        let source = Some(text.furni_source).filter(|&source| source != signal);
        let picks = self.picked(text.item_ids, source.unwrap_or_default());
        Trigger::BotArrives {
            bots: Cast {
                source: CastSource::of_awaited(text.bot_source),
                name: text.bot_name,
            },
            picks,
        }
    }

    pub(super) fn meeting(&self) -> Trigger {
        let text = self.own_fields::<MeetingText>();
        let text = text.unwrap_or_else(|| MeetingText {
            bot_name: self.old.to_owned(),
            ..MeetingText::default()
        });
        Trigger::BotMeets(Cast {
            source: CastSource::of_awaited(text.bot_source),
            name: text.bot_name,
        })
    }

    pub(super) fn cue(&self, kind: ActKind) -> Cue {
        match kind {
            ActKind::Teleport => self.going(Act::Teleport),
            ActKind::Walk => self.going(Act::Walk),
            ActKind::Speak | ActKind::Address => self.saying(kind),
            ActKind::Bring => self.bringing(),
            ActKind::Follow => self.following(),
            ActKind::Dress => self.dressing(),
            ActKind::Dance => {
                let text: DanceText = self.own_fields().unwrap_or_default();
                Cue {
                    cast: cast(&text.bot_name, None),
                    act: Act::Dance(Act::dance(text.dance_type)),
                }
            }
            ActKind::Roam => self.roaming(),
        }
    }

    fn going(&self, act: impl FnOnce(Picks) -> Act) -> Cue {
        let text = self.own_fields().unwrap_or_else(|| {
            // `4\tRobbie;5;6`
            let parts = parts(self.old);
            let mut words = parts.get(1).copied().unwrap_or_default().split(';');
            let name = words.next().unwrap_or_default();
            let items: Vec<&str> = words.collect();
            // A name with nothing behind it is none.
            let has_items = items.iter().any(|id| !id.is_empty());
            GoingText {
                name: if has_items {
                    name.to_owned()
                } else {
                    String::new()
                },
                items: items
                    .iter()
                    .filter_map(|id| id.trim().parse().ok())
                    .collect(),
                ..GoingText::default()
            }
        });
        Cue {
            cast: cast(&text.name, text.bot_source),
            act: act(self.picked(text.items, text.furni_source)),
        }
    }

    fn saying(&self, kind: ActKind) -> Cue {
        let text = self.own_fields().unwrap_or_else(|| {
            // `4\t1\tRobbie\thello`
            match *parts(self.old) {
                [_, mode, name, message] => SpeechText {
                    name: name.to_owned(),
                    mode: mode.trim().parse().unwrap_or_default(),
                    message: message.to_owned(),
                    ..SpeechText::default()
                },
                _ => SpeechText::default(),
            }
        });
        let speech = Speech {
            text: text.message,
            is_other_way: text.mode == 1,
            width: text.bubble_width_override.and_then(Message::width_of),
            is_anonymous: text.hide_bot_name,
        };
        Cue {
            cast: cast(&text.name, text.bot_source),
            act: match kind {
                ActKind::Address => {
                    Act::Address(speech, users(text.user_source.unwrap_or_default()))
                }
                _ => Act::Speak(speech),
            },
        }
    }

    fn bringing(&self) -> Cue {
        let text = self.own_fields().unwrap_or_else(|| {
            // `4\t2\tRobbie`
            let named = CastSource::Named.number();
            match *parts(self.old) {
                [_, item, name] => BringingText {
                    name: name.to_owned(),
                    item: item.trim().parse().unwrap_or_default(),
                    bot_source: named,
                    ..BringingText::default()
                },
                _ => BringingText {
                    bot_source: named,
                    ..BringingText::default()
                },
            }
        });
        let mut bots = cast(&text.name, Some(text.bot_source));
        // Before it could be said where they come from it was by their name.
        if bots.source == CastSource::Among(UserSource::Trigger) && !bots.name.is_empty() {
            bots.source = CastSource::Named;
        }
        Cue {
            cast: bots,
            act: Act::Bring {
                item: text.item.max(0),
                users: users(text.user_source),
            },
        }
    }

    fn following(&self) -> Cue {
        let text = self.own_fields().unwrap_or_else(|| {
            // `4\t1\tRobbie`
            match *parts(self.old) {
                [_, mode, name] => FollowingText {
                    name: name.to_owned(),
                    mode: mode.trim().parse().unwrap_or_default(),
                    ..FollowingText::default()
                },
                _ => FollowingText::default(),
            }
        });
        Cue {
            cast: cast(&text.name, text.bot_source),
            act: Act::Follow {
                users: users(text.user_source),
                is_on: text.mode == 1,
            },
        }
    }

    fn dressing(&self) -> Cue {
        let text = self.own_fields().unwrap_or_else(|| {
            // `4\tRobbie\thd-180-1`
            match *parts(self.old) {
                [_, name, look, ..] => DressText {
                    name: name.to_owned(),
                    look: look.to_owned(),
                    ..DressText::default()
                },
                _ => DressText::default(),
            }
        });
        Cue {
            cast: cast(&text.name, text.bot_source),
            act: figure(&text.look),
        }
    }

    fn roaming(&self) -> Cue {
        let text: RoamingText = self.own_fields().unwrap_or_default();
        let furni = text.furni_sources.first();
        let pets = text.user_sources.first();
        Cue {
            cast: Cast {
                source: pets.map_or(CastSource::Named, |&source| CastSource::of_pets(source)),
                name: text.text,
            },
            act: Act::Roam(Picks {
                source: furni.map_or(FurniSource::Picked, |&source| {
                    FurniSource::of(source).unwrap_or_default()
                }),
                items: self.present(text.item_ids),
            }),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Trigger(Trigger::BotArrives { bots, picks }) => {
            serde_json::to_string(&ArrivalText {
                bot_name: bots.name.clone(),
                furni_source: picks.source.number(),
                bot_source: bots.source.number(),
                item_ids: numbers(&picks.items),
            })
        }
        Setup::Trigger(Trigger::BotMeets(bots)) => serde_json::to_string(&MeetingText {
            bot_name: bots.name.clone(),
            bot_source: bots.source.number(),
        }),
        Setup::Effect(effect) => match &effect.deed {
            Deed::Cue(cue) => write_cue(cue, effect.delay.number()),
            _ => return None,
        },
        _ => return None,
    })
}

fn write_cue(cue: &Cue, delay: i32) -> serde_json::Result<String> {
    let Cue { cast, act } = cue;
    let name = cast.name.clone();
    let bot_source = cast.source.number();
    let speech = |speech: &Speech, to: Option<UserSource>| {
        serde_json::to_string(&SpeechText {
            name: cast.name.clone(),
            mode: speech.is_other_way.into(),
            message: speech.text.clone(),
            delay,
            user_source: to.map(UserSource::number),
            bot_source: Some(bot_source),
            bubble_width_override: Some(speech.width.map_or(ANY_WIDTH, i32::from)),
            hide_bot_name: speech.is_anonymous,
        })
    };
    match act {
        Act::Teleport(picks) | Act::Walk(picks) => serde_json::to_string(&GoingText {
            name,
            items: numbers(&picks.items),
            delay,
            furni_source: picks.source.number(),
            bot_source: Some(bot_source),
        }),
        Act::Speak(line) => speech(line, None),
        Act::Address(line, to) => speech(line, Some(*to)),
        Act::Bring { item, users } => serde_json::to_string(&BringingText {
            name,
            item: *item,
            delay,
            user_source: users.number(),
            bot_source,
        }),
        Act::Follow { users, is_on } => serde_json::to_string(&FollowingText {
            name,
            mode: (*is_on).into(),
            delay,
            user_source: users.number(),
            bot_source: Some(bot_source),
        }),
        Act::Dress(look) => serde_json::to_string(&DressText {
            name,
            look: look.clone(),
            delay,
            bot_source: Some(bot_source),
        }),
        Act::Dance(dance) => serde_json::to_string(&DanceText {
            delay,
            bot_name: name,
            dance_type: *dance,
        }),
        Act::Roam(picks) => serde_json::to_string(&RoamingText {
            item_ids: numbers(&picks.items),
            text: name,
            furni_sources: vec![picks.source.number()],
            user_sources: vec![cast.source.number_for_pets()],
            delay,
            ..RoamingText::default()
        }),
    }
}
