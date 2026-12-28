//! What is on the forms of boxes about bots and pets.

use super::{ANY_WIDTH, Sheet};
use crate::furniture::wired::bot::{Act, Cast, Cue, Speech};
use crate::furniture::wired::source::{Picks, UserSource};

impl Sheet {
    /// Of a trigger that waits for bots, and for them to be on some furniture if it says so.
    pub(super) fn of_awaited_bots(bots: &Cast, picks: Option<&Picks>) -> Self {
        Self {
            text: bots.name.clone(),
            user_sources: vec![bots.source.number()],
            ..picks.map(Self::with).unwrap_or_default()
        }
    }

    pub(super) fn of_cue(cue: &Cue) -> Self {
        let Cue { cast, act } = cue;
        let users = |users: UserSource| vec![cast.source.number(), users.number()];
        let named = |sheet: Self| Self {
            text: cast.name.clone(),
            user_sources: vec![cast.source.number()],
            ..sheet
        };
        match act {
            Act::Teleport(picks) | Act::Walk(picks) => named(Self::with(picks)),
            Act::Speak(speech) => Self {
                user_sources: vec![cast.source.number()],
                ..Self::of_speech(&cast.name, speech)
            },
            Act::Address(speech, to) => Self {
                user_sources: users(*to),
                ..Self::of_speech(&cast.name, speech)
            },
            Act::Bring { item, users: to } => Self {
                user_sources: users(*to),
                ..named(Self::default())
            }
            .and(&[*item]),
            Act::Follow { users: to, is_on } => Self {
                user_sources: users(*to),
                ..named(Self::default())
            }
            .and(&[(*is_on).into()]),
            Act::Dress(figure) => Self {
                text: format!("{}\t{figure}", cast.name),
                ..named(Self::default())
            },
            Act::Dance(dance) => Self::written(&cast.name).and(&[*dance]),
            Act::Roam(picks) => Self {
                user_sources: vec![cast.source.number_for_pets()],
                ..named(Self::with(picks))
            },
        }
    }

    fn of_speech(name: &str, speech: &Speech) -> Self {
        Self::written(&format!("{name}\t{}", speech.text)).and(&[
            speech.is_other_way.into(),
            speech.width.map_or(ANY_WIDTH, i32::from),
            speech.is_anonymous.into(),
        ])
    }
}
