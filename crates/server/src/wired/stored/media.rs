//! What boxes are written down as that have a room heard and seen.

use polaris_game::furniture::wired::{
    Advert, BoxKind, Broadcast, Deed, EffectKind, FurniSource, Holder, Jingle, Media, MediaKind,
    Operand, Picks, Setup, Subject, Variable,
};
use serde::{Deserialize, Serialize};

use super::official::OfficialText;
use super::{Source, numbers};

/// The text of one that puts a video on.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct BroadcastText {
    delay: i32,
    #[serde(rename = "video_id")]
    video: String,
    auto_start: i32,
}

/// The text of one that advertises a room.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct AdvertText {
    delay: i32,
    caption: String,
    description: String,
    category: i32,
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(kind, BoxKind::Effect(EffectKind::Media(_)))
}

impl Source<'_> {
    pub(super) fn media(&self, kind: MediaKind) -> Media {
        match kind {
            MediaKind::Jingle => Media::Jingle(self.jingle()),
            MediaKind::Broadcast => {
                let text = self.own_fields::<BroadcastText>();
                Media::Broadcast(text.map_or_else(Broadcast::default, |text| Broadcast {
                    video: Broadcast::typed(&text.video),
                    is_on: text.auto_start != 0,
                }))
            }
            MediaKind::Advert => {
                let text: AdvertText = self.own_fields().unwrap_or_default();
                Media::Advert(Advert {
                    title: text.caption,
                    text: text.description,
                    category: Advert::category(text.category),
                })
            }
        }
    }

    fn jingle(&self) -> Jingle {
        let Some(mut text) = self.own_fields::<OfficialText>() else {
            return Jingle::default();
        };
        let otherwise = Jingle::default();
        let holder = Holder::counted(text.number(3, 0));
        Jingle {
            pack: text.number(0, otherwise.pack),
            is_by_furniture: text.number(4, 0) == 1,
            packs: Picks {
                source: text.furni(0, FurniSource::Picked),
                items: self.present(std::mem::take(&mut text.item_ids)),
            },
            number: Operand {
                is_variable: text.number(1, 0) == 1,
                number: text.number(2, otherwise.number.number),
                what: Subject {
                    variable: Variable::sent(&text.variable_id),
                    holder,
                    furni: Picks {
                        source: text.furni(1, FurniSource::Trigger),
                        items: self.present(std::mem::take(&mut text.item_ids2)),
                    },
                    users: text.users(1),
                    cell: None,
                },
                ..Operand::default()
            },
            is_for_some: text.number(5, 0) == 1,
            listeners: text.users(0),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let Deed::Media(media) = &effect.deed else {
        return None;
    };
    let delay = effect.delay.number();
    Some(match &**media {
        Media::Jingle(jingle) => write_jingle(jingle, delay),
        Media::Broadcast(broadcast) => serde_json::to_string(&BroadcastText {
            delay,
            video: broadcast.video.clone(),
            auto_start: broadcast.is_on.into(),
        }),
        Media::Advert(advert) => serde_json::to_string(&AdvertText {
            delay,
            caption: advert.title.clone(),
            description: advert.text.clone(),
            category: advert.category,
        }),
    })
}

fn write_jingle(jingle: &Jingle, delay: i32) -> serde_json::Result<String> {
    let (number, what) = (&jingle.number, &jingle.number.what);
    let variable = what.variable.as_ref();
    serde_json::to_string(&OfficialText {
        item_ids: numbers(&jingle.packs.items),
        item_ids2: numbers(&what.furni.items),
        int_params: vec![
            jingle.pack,
            number.is_variable.into(),
            number.number,
            what.holder.on_the_wire(),
            jingle.is_by_furniture.into(),
            jingle.is_for_some.into(),
        ],
        furni_sources: vec![jingle.packs.source.number(), what.furni.source.number()],
        user_sources: vec![jingle.listeners.number(), what.users.number()],
        variable_id: variable
            .map_or_else(String::new, |variable| variable.on_the_wire(what.holder)),
        delay,
        ..OfficialText::default()
    })
}
