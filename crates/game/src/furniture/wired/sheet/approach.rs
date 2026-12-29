//! What is on the forms of boxes that have something find its own way to something else.

use super::Sheet;
use crate::furniture::wired::approach::Approach;

impl Sheet {
    pub(super) fn of_approach(approach: &Approach) -> Self {
        match approach {
            Approach::Furniture(errand) => Self {
                second_picks: errand.onto.items.clone(),
                furni_sources: vec![errand.picks.source.number(), errand.onto.source.number()],
                ..Self::with(&errand.picks)
            }
            .about(errand.users)
            .and(&[errand.to_people.into(), errand.squares.into()]),
            Approach::People { picks, users } => Self::with(picks).about(*users),
        }
    }
}
