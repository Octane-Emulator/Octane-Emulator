//! What is on the forms of extras that have to do with messages, and of those that say more about a variable.

use super::Sheet;
use crate::furniture::wired::catching::Catcher;
use crate::furniture::wired::variable::{Calendar, Captions, Holder, Levels, Rise, Variable};
use crate::furniture::wired::wording::{Insert, Written};

impl Sheet {
    pub(super) fn of_insert(insert: &Insert) -> Self {
        let is_every = i32::from(insert.is_every);
        let text = if insert.is_every {
            format!("{}\t{}", insert.name, insert.between)
        } else {
            insert.name.clone()
        };
        let sheet = match &insert.what {
            Written::People(users) => Self::default().about(*users).and(&[is_every]),
            Written::Furni(picks) => Self::with(picks).and(&[is_every]),
            Written::Number { what, in_words } => {
                let holder = what.holder.on_the_wire();
                Self::of_subject(what).and(&[is_every, holder, (*in_words).into()])
            }
        };
        Self { text, ..sheet }
    }

    pub(super) fn of_levels(levels: &Levels) -> Self {
        let ladder = levels.ladder();
        let head = [levels.parts().into(), ladder.rise.on_the_wire()];
        let (text, numbers) = match ladder.rise {
            Rise::Listed => (&*ladder.list, vec![]),
            Rise::Steady => ("", vec![ladder.step, ladder.most]),
            Rise::Growing => ("", vec![ladder.first, ladder.growth, ladder.most]),
        };
        Self::written(text).and(&[&head, &*numbers].concat())
    }

    pub(super) fn of_catcher(catcher: &Catcher) -> Self {
        let variable = catcher.variable();
        let named = variable
            .as_ref()
            .map(|variable| (Holder::Context, variable));
        Self {
            variables: Variable::list(&[named]),
            ..Self::written(&catcher.name)
        }
        .and(&[catcher.in_words.into()])
    }

    pub(super) fn of_captions(captions: &Captions) -> Self {
        Self::written(captions.text()).and(&[captions.column()])
    }

    pub(super) fn of_calendar(calendar: Calendar) -> Self {
        Self::default().and(&[calendar.parts(), calendar.occasion().number()])
    }
}
