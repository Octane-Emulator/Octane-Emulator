//! What boxes are written down as that have something find its own way to something else.

use polaris_game::furniture::wired::{
    Approach, ApproachKind, BoxKind, Deed, EffectKind, Errand, FurniSource, Picks, Setup,
    UserSource,
};
use serde::{Deserialize, Serialize};

use super::link::those_there;
use super::{Source, numbers};

/// The text of a box of the newer sort. It has a place for whatever any of them can have.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct PlainText {
    #[serde(deserialize_with = "those_there")]
    pub(super) item_ids: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    pub(super) item_ids2: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    pub(super) int_params: Vec<i32>,
    pub(super) text: String,
    #[serde(deserialize_with = "those_there")]
    pub(super) furni_sources: Vec<i32>,
    #[serde(deserialize_with = "those_there")]
    pub(super) user_sources: Vec<i32>,
    pub(super) variable_id: String,
    pub(super) quantifier: i32,
    pub(super) delay: i32,
}

impl PlainText {
    /// One of its numbers, or another if it has not as many.
    pub(super) fn number(&self, index: usize, otherwise: i32) -> i32 {
        self.int_params.get(index).copied().unwrap_or(otherwise)
    }

    /// Where the furniture of one lot comes from.
    pub(super) fn furni(&self, lot: usize, otherwise: FurniSource) -> FurniSource {
        let source = self.furni_sources.get(lot);
        source.map_or(otherwise, |&source| {
            FurniSource::of(source).unwrap_or_default()
        })
    }

    /// Where the people of one lot come from, which is whoever set the box off unless it says otherwise.
    pub(super) fn users(&self, lot: usize) -> UserSource {
        let source = self.user_sources.get(lot).copied();
        source.and_then(UserSource::of).unwrap_or_default()
    }
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(kind, BoxKind::Effect(EffectKind::Approach(_)))
}

impl Source<'_> {
    pub(super) fn approach(&self, kind: ApproachKind) -> Approach {
        let mut text: PlainText = self.own_fields().unwrap_or_default();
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
        Approach::Furniture(errand) => PlainText {
            item_ids: numbers(&errand.picks.items),
            item_ids2: numbers(&errand.onto.items),
            int_params: vec![errand.to_people.into(), errand.squares.into()],
            furni_sources: vec![errand.picks.source.number(), errand.onto.source.number()],
            user_sources: vec![errand.users.number()],
            delay,
            ..PlainText::default()
        },
        Approach::People { picks, users } => PlainText {
            item_ids: numbers(&picks.items),
            furni_sources: vec![picks.source.number()],
            user_sources: vec![users.number()],
            delay,
            ..PlainText::default()
        },
    };
    Some(serde_json::to_string(&text))
}
