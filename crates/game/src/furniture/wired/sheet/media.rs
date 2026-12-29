//! What is on the forms of boxes that have a room heard and seen.

use super::Sheet;
use crate::furniture::wired::media::{Jingle, Media};
use crate::furniture::wired::variable::Variable;

impl Sheet {
    pub(super) fn of_media(media: &Media) -> Self {
        match media {
            Media::Jingle(jingle) => Self::of_jingle(jingle),
            Media::Broadcast(broadcast) => {
                Self::written(&broadcast.video).and(&[broadcast.is_on.into()])
            }
            Media::Advert(advert) => {
                Self::written(&format!("{}\t{}", advert.title, advert.text)).and(&[advert.category])
            }
        }
    }

    /// The variable stays on it though the box goes by a number.
    fn of_jingle(jingle: &Jingle) -> Self {
        let number = &jingle.number;
        Self {
            picks: jingle.packs.items.clone(),
            second_picks: number.what.furni.items.clone(),
            furni_sources: vec![
                jingle.packs.source.number(),
                number.what.furni.source.number(),
            ],
            user_sources: vec![jingle.listeners.number(), number.what.users.number()],
            variables: Variable::list(&[number.what.named()]),
            ..Self::default()
        }
        .and(&[
            jingle.pack,
            number.is_variable.into(),
            number.number,
            number.what.holder.on_the_wire(),
            jingle.is_by_furniture.into(),
            jingle.is_for_some.into(),
        ])
    }
}
