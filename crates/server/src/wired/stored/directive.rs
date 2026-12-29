//! What effects are written down as that tell people something, or have them say or do it.

use polaris_game::furniture::wired::{
    BoxKind, Clicks, Deed, Dictation, Directive, DirectiveKind, EffectKind, Hearers, Mute, Setup,
    UserSource,
};
use serde::{Deserialize, Serialize};

use super::Source;
use super::official::OfficialText;

/// The text of one that has people carry out a command.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CommandText {
    command: String,
    delay: i32,
    user_source: i32,
    configured_by_user_id: i32,
}

/// The text of one that keeps people from saying anything.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MuteText {
    delay: i32,
    length: i32,
    message: String,
    user_source: i32,
}

/// The text of one that says what becomes of clicks.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ClicksText {
    delay: i32,
    user_option: i32,
    furni_option: i32,
    user_source: i32,
}

/// Whether what a box is written down as has fields of its own. Those with a message have the fields of any other.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Direct(kind))
            if !matches!(kind, DirectiveKind::Alert | DirectiveKind::Utter)
    )
}

/// How long an old text says that a box waits.
pub(super) fn old_delay(kind: DirectiveKind, old: &str) -> &str {
    let mut parts = old.trim_end_matches('\t').split('\t');
    let delay = parts.next().unwrap_or_default();
    let has_enough = match kind {
        DirectiveKind::Alert | DirectiveKind::Utter | DirectiveKind::Command => {
            parts.next().is_some()
        }
        DirectiveKind::Mute => parts.count() >= 2,
        // There are no old texts for these.
        DirectiveKind::Audience | DirectiveKind::Clicks => false,
    };
    if has_enough { delay } else { "" }
}

/// For how long an old text says that people are to say nothing, and what they are told.
fn old_mute(old: &str) -> Option<(i32, &str)> {
    let mut parts = old.trim_end_matches('\t').split('\t');
    let (delay, minutes, message) = (parts.next()?, parts.next()?, parts.next()?);
    delay.parse::<i32>().ok()?;
    Some((minutes.parse().ok()?, message))
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

impl Source<'_> {
    pub(super) fn directive(&self, kind: DirectiveKind) -> Directive {
        match kind {
            DirectiveKind::Alert => Directive::Alert(self.message()),
            DirectiveKind::Utter => Directive::Utter(self.message()),
            DirectiveKind::Command => {
                if let Some((_, rest)) = self.old.split_once('\t') {
                    return Directive::Command(Dictation {
                        line: rest.split('\t').next().unwrap_or_default().to_owned(),
                        ..Dictation::default()
                    });
                }
                let text: CommandText = self.own_fields().unwrap_or_default();
                Directive::Command(Dictation {
                    line: text.command,
                    users: users(text.user_source),
                    author: text.configured_by_user_id.max(0),
                })
            }
            DirectiveKind::Mute => {
                let otherwise = Mute::default();
                if let Some((minutes, message)) = old_mute(self.old) {
                    return Directive::Mute(Mute {
                        minutes: Mute::stored(minutes),
                        message: message.to_owned(),
                        ..otherwise
                    });
                }
                Directive::Mute(self.own_fields().map_or(otherwise, |text: MuteText| Mute {
                    minutes: Mute::stored(text.length),
                    message: text.message,
                    users: users(text.user_source),
                }))
            }
            DirectiveKind::Audience => {
                let text: OfficialText = self.own_fields().unwrap_or_default();
                Directive::Audience(Hearers {
                    users: users(text.user_sources.first().copied().unwrap_or_default()),
                    colour: text.number(0, 0),
                })
            }
            DirectiveKind::Clicks => {
                let text: ClicksText = self.own_fields().unwrap_or_default();
                let users = users(text.user_source);
                Directive::Clicks(Clicks::of(text.user_option, text.furni_option, users))
            }
        }
    }
}

/// The text of such an effect, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let Deed::Direct(directive) = &effect.deed else {
        return None;
    };
    let delay = effect.delay.number();
    Some(match &**directive {
        // These have the fields of any other message.
        Directive::Alert(_) | Directive::Utter(_) => return None,
        Directive::Command(order) => serde_json::to_string(&CommandText {
            command: order.line.clone(),
            delay,
            user_source: order.users.number(),
            configured_by_user_id: order.author,
        }),
        Directive::Mute(mute) => serde_json::to_string(&MuteText {
            delay,
            length: mute.minutes.into(),
            message: mute.message.clone(),
            user_source: mute.users.number(),
        }),
        Directive::Audience(hearers) => serde_json::to_string(&OfficialText {
            int_params: vec![hearers.colour],
            user_sources: vec![hearers.users.number()],
            ..OfficialText::default()
        }),
        Directive::Clicks(clicks) => {
            let [user_option, furni_option] = clicks.numbers();
            serde_json::to_string(&ClicksText {
                delay,
                user_option,
                furni_option,
                user_source: clicks.users.number(),
            })
        }
    })
}
