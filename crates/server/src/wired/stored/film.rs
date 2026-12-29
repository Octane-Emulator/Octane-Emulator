//! What boxes are written down as that show the view of people around, or ask whether that is so.

use polaris_game::furniture::wired::{
    BoxKind, Check, CheckKind, Condition, Deed, EffectKind, Film, FilmParts, FurniSource, Setup,
    Shot, ShotKind, UserSource, Variable,
};
use serde::{Deserialize, Serialize};

use super::{Source, numbers, quantifier};

/// The text of such a box. It has a place for whatever any of them could have.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct FilmText {
    item_ids: Option<Vec<Option<i32>>>,
    item_ids2: Option<Vec<Option<i32>>>,
    int_params: Option<Vec<i32>>,
    text: Option<String>,
    furni_sources: Option<Vec<i32>>,
    user_sources: Option<Vec<i32>>,
    variable_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_id2: Option<String>,
    quantifier: Option<i32>,
    delay: Option<i32>,
}

impl FilmText {
    /// One with nothing out of the ordinary in it.
    pub(super) fn plain() -> Self {
        Self {
            item_ids: Some(Vec::new()),
            item_ids2: Some(Vec::new()),
            int_params: Some(Vec::new()),
            text: Some(String::new()),
            furni_sources: Some(Vec::new()),
            user_sources: Some(Vec::new()),
            variable_id: Some(String::new()),
            variable_id2: None,
            quantifier: Some(0),
            delay: Some(0),
        }
    }

    fn users(&self, lot: usize) -> UserSource {
        let source = self.user_sources.as_ref().and_then(|all| all.get(lot));
        let source = source.copied().and_then(UserSource::of);
        source.unwrap_or_default()
    }
}

/// Whether what a box is written down as has fields that go by other names in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Effect(EffectKind::Film(_))
            | BoxKind::Condition {
                what: CheckKind::Filmed,
                ..
            }
    )
}

impl Source<'_> {
    pub(super) fn film(&self, kind: ShotKind) -> Film {
        let fresh = Film::fresh(kind);
        let Some(text) = self.own_fields::<FilmText>() else {
            return fresh;
        };
        let otherwise = fresh.shot.furni();
        let furni = |lot: usize| {
            let source = text.furni_sources.as_ref().and_then(|all| all.get(lot));
            let usual = otherwise.get(lot).copied().unwrap_or_default();
            source.map_or(usual, |&source| FurniSource::of(source).unwrap_or_default())
        };
        let variable = |name: &Option<String>| name.as_deref().and_then(Variable::sent);
        let numbers = text.int_params.as_deref().unwrap_or_default();
        let shot = Shot::made(
            kind,
            FilmParts {
                numbers,
                furni: [0, 1, 2].map(furni),
                users: [0, 1, 2, 3].map(|lot| text.users(lot)),
                variables: [variable(&text.variable_id), variable(&text.variable_id2)],
                text: text.text.clone().unwrap_or_default(),
            },
        );
        let present = |ids: &Option<Vec<Option<i32>>>| {
            let ids = ids.iter().flatten().flatten().copied();
            self.present(ids)
        };
        Film {
            viewers: text.users(0),
            picks: present(&text.item_ids),
            second_picks: present(&text.item_ids2),
            shot,
        }
    }

    pub(super) fn filmed(&self) -> Check {
        let text: FilmText = self.own_fields().unwrap_or_default();
        Check::Filmed {
            users: text.users(0),
            quantifier: quantifier(text.quantifier == Some(1)),
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    let text = match setup {
        Setup::Effect(effect) => match &effect.deed {
            Deed::Film(film) => write_film(film, effect.delay.number()),
            _ => return None,
        },
        Setup::Condition(Condition {
            check: Check::Filmed { users, quantifier },
            ..
        }) => FilmText {
            user_sources: Some(vec![users.number()]),
            quantifier: Some(super::variable::number_of(*quantifier)),
            ..FilmText::plain()
        },
        _ => return None,
    };
    Some(serde_json::to_string(&text))
}

fn write_film(film: &Film, delay: i32) -> FilmText {
    let ids = |items| Some(numbers(items).into_iter().map(Some).collect());
    let shot = &film.shot;
    let users = std::iter::once(film.viewers).chain(shot.users());
    let [first, second] = shot
        .variables()
        .map(|named| named.map(|(holder, variable)| variable.on_the_wire(holder)));
    FilmText {
        item_ids: ids(&film.picks),
        item_ids2: ids(&film.second_picks),
        int_params: Some(shot.numbers()),
        text: Some(shot.text().to_owned()),
        furni_sources: Some(shot.furni().iter().map(|source| source.number()).collect()),
        user_sources: Some(users.map(UserSource::number).collect()),
        variable_id: Some(first.unwrap_or_default()),
        variable_id2: second,
        quantifier: Some(0),
        delay: Some(delay),
    }
}
