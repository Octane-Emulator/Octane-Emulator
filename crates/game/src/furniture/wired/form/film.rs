//! The forms of boxes that show the view of people around.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::film::{Film, FilmFault, FilmParts, Shot, ShotKind, Speech};
use crate::furniture::wired::variable::{Holder, Variable};

impl Reading<'_> {
    pub(super) fn film(&self, kind: ShotKind, terms: &Terms<'_>) -> Result<Film, Fault> {
        if self.form.delay < 0 {
            return Err(Fault::Film(FilmFault::Delay));
        }
        if kind == ShotKind::Speak
            && let Some(fault) = Speech::fault_of(&self.form.text)
        {
            return Err(Fault::Film(fault));
        }
        let shot = Shot::made(
            kind,
            FilmParts {
                numbers: &self.form.numbers,
                furni: [0, 1, 2].map(|lot| self.furni_source(lot)),
                users: [0, 1, 2, 3].map(|lot| self.people_in(lot)),
                variables: [0, 1].map(|slot| self.named(slot).and_then(Variable::sent)),
                text: Speech::kept(&self.form.script),
            },
        );
        if !self.has_all_variables(&shot, terms) {
            return Err(Fault::Film(FilmFault::NoVariable));
        }
        Ok(Film {
            viewers: self.people_in(0),
            picks: self.present(&self.picks),
            second_picks: if kind.has_second_picks() {
                self.present(&self.second_picks)
            } else {
                Vec::new()
            },
            shot,
        })
    }

    /// What was chosen as one of the variables, if anything was.
    fn named(&self, slot: usize) -> Option<&str> {
        /// What the client calls it that none is chosen.
        const NONE: &str = "n";
        let chosen = self.form.variables.get(slot).map(|name| name.trim());
        chosen.filter(|name| !name.is_empty() && *name != NONE)
    }

    /// Whether every variable is chosen that something is to go by, and the one that changes can.
    fn has_all_variables(&self, shot: &Shot, terms: &Terms<'_>) -> bool {
        let is_chosen = |slot: usize, is_needed: bool| !is_needed || self.named(slot).is_some();
        match shot {
            Shot::Darken(dark) => {
                dark.is_over
                    || (is_chosen(0, dark.amount.is_variable)
                        && is_chosen(1, dark.radius.is_variable))
            }
            Shot::Speak(speech) if speech.endings != 0 => {
                let changed = self.named(0).is_some_and(|name| {
                    let is_of_people = Holder::sent_with(name).is_none_or(|of| of == Holder::User);
                    match &speech.variable {
                        Some(Variable::Made(id)) => {
                            is_of_people && terms.can_be_set_for_people(*id)
                        }
                        _ => false,
                    }
                });
                changed && is_chosen(1, speech.by.is_variable)
            }
            _ => true,
        }
    }
}
