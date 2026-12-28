//! What boxes are written down as that have people wear an effect, or that give them a tag.

use polaris_game::furniture::wired::{
    BoxKind, Costume, Deed, EffectKind, FurniSource, Outfit, PersonCheck, Picks, Setup, Style,
    StyleKind, UserSource,
};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::{Source, numbers, quantifier};

/// The text of an effect that gives a tag, or takes one.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TagText {
    tag: String,
    delay: i32,
    user_source: i32,
}

/// The text of one that has people wear an effect.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CostumeText {
    effect_id: Option<i32>,
    priority: Option<i32>,
    effect_type: Option<i32>,
    user_source: i32,
    delay: i32,
    /// The effect, as it was once typed.
    #[serde(skip_serializing)]
    message: Option<String>,
}

/// The text of a box about one of the effects of a room. It has a place for whatever a box of the newer sort could have.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct OutfitText {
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
    matches!(kind, BoxKind::Effect(EffectKind::Style(_)))
}

/// The two parts of an old text about an effect somebody is to wear: how long that waits, and the effect.
fn old_costume(old: &str) -> Option<(&str, &str)> {
    let mut parts = old.trim_end_matches('\t').split('\t');
    parts.next().zip(parts.next())
}

/// How long an old text says that a box waits.
pub(super) fn old_delay(kind: StyleKind, old: &str) -> &str {
    let delay = old_costume(old).filter(|_| kind == StyleKind::Effect);
    delay.map_or("", |(delay, _)| delay)
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

impl Source<'_> {
    pub(super) fn style(&self, kind: StyleKind) -> Style {
        match kind {
            StyleKind::Tag | StyleKind::TagLost => {
                let text: TagText = self.own_fields().unwrap_or_default();
                Style::Tag {
                    tag: text.tag,
                    users: users(text.user_source),
                    is_taken: kind == StyleKind::TagLost,
                }
            }
            StyleKind::Effect => Style::Effect(self.costume()),
            StyleKind::Outfit => Style::Outfit(self.outfit().0),
            StyleKind::AnyOutfit => {
                let (outfit, _) = self.outfit();
                Style::AnyOutfit(Outfit {
                    choice: 0,
                    picks: Picks {
                        source: FurniSource::Picked,
                        ..outfit.picks
                    },
                    ..outfit
                })
            }
        }
    }

    fn costume(&self) -> Costume {
        let otherwise = Costume::default();
        let typed = |text: &str| text.trim().parse().ok().map(Costume::effect);
        if let Some((_, effect)) = old_costume(self.old) {
            return Costume {
                effect: typed(effect),
                ..otherwise
            };
        }
        let text = self.fields_or(CostumeText {
            effect_id: otherwise.effect.map(i32::from),
            ..CostumeText::default()
        });
        let effect = text.effect_id.map(Costume::effect);
        Costume {
            effect: effect.or_else(|| typed(text.message.as_deref()?)),
            priority: text.priority.map_or(otherwise.priority, Costume::priority),
            spares_own: text.effect_type == Some(1),
            users: users(text.user_source),
        }
    }

    /// One of the effects of a room, and whether it is about all people or any of them, as far as it asks.
    fn outfit(&self) -> (Outfit, i32) {
        let text: OutfitText = self.own_fields().unwrap_or_default();
        let number = |index: usize| text.int_params.get(index).copied().unwrap_or_default();
        let outfit = Outfit {
            effect: number(0),
            choice: number(1),
            picks: Picks {
                source: text
                    .furni_sources
                    .first()
                    .map_or(FurniSource::Picked, |&source| {
                        FurniSource::of(source).unwrap_or_default()
                    }),
                items: self.present(text.item_ids),
            },
            users: text
                .user_sources
                .first()
                .copied()
                .map_or(UserSource::Trigger, users),
            text: text.text,
        };
        (outfit, text.quantifier)
    }

    pub(super) fn dressed(&self) -> PersonCheck {
        let (outfit, number) = self.outfit();
        PersonCheck::Dressed {
            outfit,
            quantifier: quantifier(number == 1),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let Deed::Style(style) = &effect.deed else {
        return None;
    };
    let delay = effect.delay.number();
    Some(match &**style {
        Style::Tag { tag, users, .. } => serde_json::to_string(&TagText {
            tag: tag.clone(),
            delay,
            user_source: users.number(),
        }),
        Style::Effect(costume) => serde_json::to_string(&CostumeText {
            effect_id: Some(costume.effect.map_or(-1, i32::from)),
            priority: Some(costume.priority.into()),
            effect_type: Some(costume.spares_own.into()),
            user_source: costume.users.number(),
            delay,
            message: None,
        }),
        Style::Outfit(outfit) => write_outfit(outfit, 0, delay),
        Style::AnyOutfit(outfit) => serde_json::to_string(&OutfitText {
            int_params: vec![outfit.effect],
            furni_sources: Vec::new(),
            ..written(outfit, 0, delay)
        }),
    })
}

/// The text of a box about one of the effects of a room.
pub(super) fn write_outfit(
    outfit: &Outfit,
    quantifier: i32,
    delay: i32,
) -> serde_json::Result<String> {
    serde_json::to_string(&written(outfit, quantifier, delay))
}

fn written(outfit: &Outfit, quantifier: i32, delay: i32) -> OutfitText {
    OutfitText {
        item_ids: numbers(&outfit.picks.items),
        int_params: vec![outfit.effect, outfit.choice],
        text: outfit.text.clone(),
        furni_sources: vec![outfit.picks.source.number()],
        user_sources: vec![outfit.users.number()],
        quantifier,
        delay,
        ..OutfitText::default()
    }
}
