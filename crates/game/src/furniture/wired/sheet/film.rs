//! What is on the forms of boxes that show the view of people around.

use super::Sheet;
use crate::furniture::wired::film::Film;
use crate::furniture::wired::source::UserSource;
use crate::furniture::wired::variable::Variable;

impl Sheet {
    pub(super) fn of_film(film: &Film) -> Self {
        let Film {
            viewers,
            picks,
            second_picks,
            shot,
        } = film;
        let users = std::iter::once(*viewers).chain(shot.users());
        Self {
            picks: picks.clone(),
            second_picks: second_picks.clone(),
            furni_sources: shot.furni().iter().map(|source| source.number()).collect(),
            user_sources: users.map(UserSource::number).collect(),
            variables: Variable::list(&shot.variables()),
            ..Self::written(shot.text())
        }
        .and(&shot.numbers())
    }
}
