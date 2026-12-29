//! What a box that writes something down is written down as.

use polaris_game::furniture::wired::{
    BoxKind, Deed, Effect, EffectKind, LogLevel, Note, Setup, UserSource,
};
use serde::{Deserialize, Serialize};

use super::Source;

/// The text of such a box.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct NoteText {
    message: Option<String>,
    delay: i32,
    user_source: i32,
    log_level: Option<i32>,
}

pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Note | EffectKind::NoteOtherwise)
    )
}

/// The two parts of an old text: how long the box waits, and what it says. One with less in it says nothing.
fn old_parts(old: &str) -> Option<(&str, &str)> {
    let mut parts = old.trim_end_matches('\t').split('\t');
    Some((parts.next()?, parts.next()?))
}

/// Whether an old text cannot be made out at all.
pub(super) fn is_broken(kind: BoxKind, old: &str) -> bool {
    let delay = old_parts(old).map(|(delay, _)| delay);
    has_own_text(kind) && delay.is_some_and(|delay| delay.parse::<i32>().is_err())
}

/// How long an old text says that the box waits.
pub(super) fn old_delay(old: &str) -> &str {
    old_parts(old).map_or("", |(delay, _)| delay)
}

impl Source<'_> {
    pub(super) fn note(&self, is_negative: bool) -> Note {
        let Some(text) = self.own_fields::<NoteText>() else {
            let said = old_parts(self.old).map_or("", |(_, said)| said);
            return Note {
                text: said.to_owned(),
                is_negative,
                ..Note::default()
            };
        };
        Note {
            text: text.message.unwrap_or_default(),
            level: text.log_level.and_then(LogLevel::of).unwrap_or_default(),
            users: UserSource::of(text.user_source).unwrap_or_default(),
            is_negative,
        }
    }
}

/// The text of a box, if it is one of these.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(Effect {
        delay,
        deed: Deed::Note(note),
    }) = setup
    else {
        return None;
    };
    Some(serde_json::to_string(&NoteText {
        message: Some(note.text.clone()),
        delay: delay.number(),
        user_source: note.users.number(),
        log_level: Some(note.level.number().into()),
    }))
}
