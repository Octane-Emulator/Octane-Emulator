//! What effects are written down as that change how furniture and people look, and those that adjust something about the
//! room.

use polaris_game::furniture::wired::{
    Appearance, BoxKind, Deed, EffectKind, FurniSource, Glow, Look, LookKind, Onlookers, Picks,
    Setup, Tuning, TuningKind, UserSource, Veil,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::link::{common, those_there};
use super::variable::fields_of;
use super::{Source, Text, numbers};

/// The text of an effect that has something be seen less.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct VeilText {
    visibility: i32,
    opacity: i32,
    easing: i32,
    duration_seconds: i32,
    furni_source: i32,
    user_source: i32,
    click_through: bool,
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
    target_users: bool,
    target_user_source: i32,
}

/// What is left out of one that can be read.
impl Default for VeilText {
    fn default() -> Self {
        Self {
            visibility: 0,
            opacity: 100,
            easing: 0,
            duration_seconds: 1,
            furni_source: FurniSource::Picked.number(),
            user_source: 0,
            click_through: false,
            delay: 0,
            item_ids: Vec::new(),
            target_users: false,
            target_user_source: 0,
        }
    }
}

/// The text of one that has something shine.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GlowText {
    audience: i32,
    highlight_type: i32,
    strength: i32,
    color: i32,
    animation: i32,
    easing: i32,
    target_users: bool,
    furni_source: i32,
    user_source: i32,
    target_user_source: i32,
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

impl Default for GlowText {
    fn default() -> Self {
        let [highlight_type, strength, color, animation, easing] = Glow::default().numbers();
        Self {
            audience: 0,
            highlight_type,
            strength,
            color,
            animation,
            easing,
            target_users: false,
            furni_source: FurniSource::Picked.number(),
            user_source: 0,
            target_user_source: 0,
            delay: 0,
            item_ids: Vec::new(),
        }
    }
}

/// The text of one that puts furniture at a height.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HeightText {
    height: i32,
    mode: i32,
    furni_source: i32,
    delay: i32,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// The text of one about rollers.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct RollersText {
    delay: i32,
    speed: i32,
}

/// The text of one that rolls dice.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DiceText {
    delay: i32,
    furni_source: i32,
    #[serde(deserialize_with = "those_there")]
    furni_ids: Vec<i32>,
}

/// The text of one about the jukebox.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MusicText {
    delay: i32,
    play_or_stop: i32,
    track_index: i32,
}

/// Whether what a box is written down as has fields that are something else in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Look(_) | EffectKind::Tune(_))
    )
}

/// What such a text has in common with those of other boxes. Most of these boxes take one that cannot be made out for one
/// that nobody has set, and that for dice cannot be made out itself then.
pub(super) fn fields(kind: BoxKind, text: &str) -> serde_json::Result<Text> {
    fn check<T: DeserializeOwned>(text: &str) -> serde_json::Result<()> {
        fields_of::<T>(text).map(drop)
    }
    let is_sound = match kind {
        BoxKind::Effect(EffectKind::Look(LookKind::Veil)) => check::<VeilText>(text),
        BoxKind::Effect(EffectKind::Look(LookKind::Glow)) => check::<GlowText>(text),
        BoxKind::Effect(EffectKind::Tune(TuningKind::Height)) => check::<HeightText>(text),
        BoxKind::Effect(EffectKind::Tune(TuningKind::Rollers)) => check::<RollersText>(text),
        BoxKind::Effect(EffectKind::Tune(TuningKind::Dice)) => check::<DiceText>(text),
        BoxKind::Effect(EffectKind::Tune(TuningKind::Music)) => check::<MusicText>(text),
        _ => Ok(()),
    };
    match is_sound {
        Ok(()) => common(text),
        Err(error) if matches!(kind, BoxKind::Effect(EffectKind::Tune(TuningKind::Dice))) => {
            Err(error)
        }
        // Not even how long it waits counts then.
        Err(_) => Ok(Text::default()),
    }
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

fn furni(source: i32) -> FurniSource {
    let source = FurniSource::of(source).filter(|&source| source != FurniSource::SecondPicks);
    source.unwrap_or_default()
}

impl Source<'_> {
    pub(super) fn look(&self, kind: LookKind) -> Look {
        self.stored_look(kind).unwrap_or_else(|| Look::fresh(kind))
    }

    fn stored_look(&self, kind: LookKind) -> Option<Look> {
        let furni = |source: i32, ids: Vec<i32>| {
            let items = self.present(ids);
            Picks {
                source: match furni(source) {
                    FurniSource::Trigger if !items.is_empty() => FurniSource::Picked,
                    source => source,
                },
                items,
            }
        };
        Some(match kind {
            LookKind::Veil => {
                let text: VeilText = self.sound_fields()?;
                let transparency = 100 - text.opacity.clamp(0, 100);
                Look {
                    becomes: Appearance::Veiled {
                        veil: Veil::new(transparency, text.click_through, text.easing),
                        seconds: Appearance::seconds(text.duration_seconds),
                    },
                    furni: furni(text.furni_source, text.item_ids),
                    seen_by: Onlookers {
                        is_everybody: text.visibility == 1,
                        users: users(text.user_source),
                    },
                    is_of_people: text.target_users,
                    people: users(text.target_user_source),
                }
            }
            LookKind::Glow => {
                let text: GlowText = self.sound_fields()?;
                Look {
                    becomes: Appearance::Glows(Glow::new([
                        text.highlight_type,
                        text.strength,
                        text.color,
                        text.animation,
                        text.easing,
                    ])),
                    furni: furni(text.furni_source, text.item_ids),
                    seen_by: Onlookers {
                        is_everybody: text.audience == 1,
                        users: users(text.user_source),
                    },
                    is_of_people: text.target_users,
                    people: users(text.target_user_source),
                }
            }
        })
    }

    pub(super) fn tuning(&self, kind: TuningKind) -> Tuning {
        self.stored_tuning(kind)
            .unwrap_or_else(|| Tuning::fresh(kind))
    }

    fn stored_tuning(&self, kind: TuningKind) -> Option<Tuning> {
        Some(match kind {
            TuningKind::Height => {
                let text: HeightText = self.sound_fields()?;
                Tuning::Height {
                    picks: Picks {
                        source: furni(text.furni_source),
                        items: self.present(text.item_ids),
                    },
                    thousandths: Tuning::thousandths(text.height),
                    is_back: text.mode == 1,
                }
            }
            TuningKind::Rollers => Tuning::pace(self.sound_fields::<RollersText>()?.speed),
            TuningKind::Dice => {
                let text: DiceText = self.sound_fields()?;
                Tuning::Dice(Picks {
                    source: furni(text.furni_source),
                    items: self.present(text.furni_ids),
                })
            }
            TuningKind::Music => {
                let text: MusicText = self.sound_fields()?;
                Tuning::music(text.play_or_stop, text.track_index)
            }
        })
    }
}

/// The text of such an effect, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let delay = effect.delay.number();
    match &effect.deed {
        Deed::Look(look) => Some(write_look(look, delay)),
        Deed::Tune(tuning) => Some(write_tuning(tuning, delay)),
        _ => None,
    }
}

fn write_look(look: &Look, delay: i32) -> serde_json::Result<String> {
    let furni_source = look.furni.source.number();
    let item_ids = numbers(&look.furni.items);
    let (audience, user_source) = (
        look.seen_by.is_everybody.into(),
        look.seen_by.users.number(),
    );
    let target_user_source = look.people.number();
    match look.becomes {
        Appearance::Veiled { veil, seconds } => serde_json::to_string(&VeilText {
            visibility: audience,
            opacity: veil.opacity().into(),
            easing: veil.easing.into(),
            duration_seconds: seconds.into(),
            furni_source,
            user_source,
            click_through: veil.lets_clicks_through,
            delay,
            item_ids,
            target_users: look.is_of_people,
            target_user_source,
        }),
        Appearance::Glows(glow) => {
            let [highlight_type, strength, color, animation, easing] = glow.numbers();
            serde_json::to_string(&GlowText {
                audience,
                highlight_type,
                strength,
                color,
                animation,
                easing,
                target_users: look.is_of_people,
                furni_source,
                user_source,
                target_user_source,
                delay,
                item_ids,
            })
        }
    }
}

fn write_tuning(tuning: &Tuning, delay: i32) -> serde_json::Result<String> {
    match tuning {
        Tuning::Height {
            picks,
            thousandths,
            is_back,
        } => serde_json::to_string(&HeightText {
            height: (*thousandths).into(),
            mode: (*is_back).into(),
            furni_source: picks.source.number(),
            delay,
            item_ids: numbers(&picks.items),
        }),
        Tuning::Rollers(pace) => serde_json::to_string(&RollersText {
            delay,
            speed: (*pace).into(),
        }),
        Tuning::Dice(picks) => serde_json::to_string(&DiceText {
            delay,
            furni_source: picks.source.number(),
            furni_ids: numbers(&picks.items),
        }),
        Tuning::Music { plays, place } => serde_json::to_string(&MusicText {
            delay,
            play_or_stop: (*plays).into(),
            track_index: i32::try_from(*place).unwrap_or(i32::MAX),
        }),
    }
}
