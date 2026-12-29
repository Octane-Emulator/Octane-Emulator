//! What boxes are written down as that do something for people. What they are handed is written as what others say is.

use polaris_game::furniture::wired::{
    BoxKind, Deed, EffectKind, FurniSource, Picks, SendOff, Setup, Treat, TreatKind, UserSource,
};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::{Source, numbers};

/// The text of one that has people look otherwise.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LookText {
    figure: String,
    delay: i32,
    user_source: i32,
}

/// The text of one that opens something in their client.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LinkText {
    link: String,
    delay: i32,
    user_source: i32,
}

/// The text of one that sends them to another room. Before furniture could lead there it went by the number of the
/// room alone.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SendOffText {
    #[serde(rename = "roomIdText")]
    room: String,
    delay: i32,
    user_source: i32,
    furni_source: Option<i32>,
    #[serde(deserialize_with = "those_there")]
    item_ids: Vec<i32>,
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Treat(
            TreatKind::Dress | TreatKind::Open | TreatKind::SendOff
        ))
    )
}

fn users(source: i32) -> UserSource {
    UserSource::of(source).unwrap_or_default()
}

impl Source<'_> {
    pub(super) fn treat(&self, kind: TreatKind) -> Treat {
        match kind {
            TreatKind::Hold => Treat::Hold(self.message()),
            TreatKind::Dress => {
                let text: LookText = self.own_fields().unwrap_or_default();
                Treat::Dress {
                    figure: text.figure,
                    users: users(text.user_source),
                }
            }
            TreatKind::Open => {
                let text: LinkText = self.own_fields().unwrap_or_default();
                Treat::Open {
                    link: Treat::link(&text.link).to_owned(),
                    users: users(text.user_source),
                }
            }
            TreatKind::SendOff => Treat::SendOff(self.send_off()),
        }
    }

    fn send_off(&self) -> SendOff {
        let text: SendOffText = self.own_fields().unwrap_or_default();
        let source = text.furni_source.map(FurniSource::of);
        let source = match source {
            None => FurniSource::Picked,
            Some(Some(FurniSource::SecondPicks) | None) => FurniSource::Trigger,
            Some(Some(source)) => source,
        };
        SendOff {
            room: SendOff::typed(&text.room).unwrap_or_default().to_owned(),
            picks: Picks {
                source,
                items: self.present(text.item_ids),
            },
            users: users(text.user_source),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let Deed::Treat(treat) = &effect.deed else {
        return None;
    };
    let delay = effect.delay.number();
    Some(match &**treat {
        Treat::Hold(_) => return None,
        Treat::Dress { figure, users } => serde_json::to_string(&LookText {
            figure: figure.clone(),
            delay,
            user_source: users.number(),
        }),
        Treat::Open { link, users } => serde_json::to_string(&LinkText {
            link: link.clone(),
            delay,
            user_source: users.number(),
        }),
        Treat::SendOff(send_off) => serde_json::to_string(&SendOffText {
            room: send_off.room.clone(),
            delay,
            user_source: send_off.users.number(),
            furni_source: Some(send_off.picks.source.number()),
            item_ids: numbers(&send_off.picks.items),
        }),
    })
}
