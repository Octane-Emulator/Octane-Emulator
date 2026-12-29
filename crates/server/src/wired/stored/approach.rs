//! What boxes are written down as that have something find its own way to something else.

use polaris_game::furniture::wired::{
    Approach, ApproachKind, BoxKind, Deed, EffectKind, Errand, FurniSource, Picks, Setup,
};

use super::official::OfficialText;
use super::{Source, numbers};

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(kind, BoxKind::Effect(EffectKind::Approach(_)))
}

impl Source<'_> {
    pub(super) fn approach(&self, kind: ApproachKind) -> Approach {
        let mut text: OfficialText = self.own_fields().unwrap_or_default();
        let picks = Picks {
            source: text.furni(0, FurniSource::Picked),
            items: self.present(std::mem::take(&mut text.item_ids)),
        };
        match kind {
            ApproachKind::Furniture => Approach::Furniture(Errand {
                picks,
                to_people: text.number(0, 0) == 1,
                users: text.users(0),
                onto: Picks {
                    source: text.furni(1, FurniSource::Picked),
                    items: self.present(std::mem::take(&mut text.item_ids2)),
                },
                squares: Errand::nearest(text.number(1, 1)),
            }),
            ApproachKind::People => Approach::People {
                picks,
                users: text.users(0),
            },
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let Setup::Effect(effect) = setup else {
        return None;
    };
    let Deed::Approach(approach) = &effect.deed else {
        return None;
    };
    let delay = effect.delay.number();
    let text = match &**approach {
        Approach::Furniture(errand) => OfficialText {
            item_ids: numbers(&errand.picks.items),
            item_ids2: numbers(&errand.onto.items),
            int_params: vec![errand.to_people.into(), errand.squares.into()],
            furni_sources: vec![errand.picks.source.number(), errand.onto.source.number()],
            user_sources: vec![errand.users.number()],
            delay,
            ..OfficialText::default()
        },
        Approach::People { picks, users } => OfficialText {
            item_ids: numbers(&picks.items),
            furni_sources: vec![picks.source.number()],
            user_sources: vec![users.number()],
            delay,
            ..OfficialText::default()
        },
    };
    Some(serde_json::to_string(&text))
}
