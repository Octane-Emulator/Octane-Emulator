//! What is on the forms of boxes that get people further with what the whole hotel counts, and of those about groups.

use super::Sheet;
use crate::furniture::wired::enrolling::{Enrolling, Enrolment};
use crate::furniture::wired::progress::Progress;
use crate::furniture::wired::pursuit::Pursuit;
use crate::furniture::wired::variable::{Operand, Variable};

impl Sheet {
    pub(super) fn of_progress(progress: &Progress) -> Self {
        // The variable is only shown if that is what counts.
        let variables = |amount: &Operand| {
            Variable::list(&[amount.what.named().filter(|_| amount.is_variable)])
        };
        match progress {
            Progress::Achieve { name, users } => Self::written(name).about(*users),
            Progress::Advance {
                name,
                is_raised,
                amount,
                users,
            } => Self {
                furni_sources: vec![amount.what.furni.source.number()],
                user_sources: vec![users.number(), amount.what.users.number()],
                variables: variables(amount),
                ..Self::written(name)
            }
            .and(&[
                (!is_raised).into(),
                amount.is_variable.into(),
                amount.number,
                amount.what.holder.on_the_wire(),
            ]),
            Progress::Track {
                track,
                task,
                is_added,
                amount,
                users,
            } => {
                let is_set = !(track.is_empty() && task.is_empty());
                let text = if is_set {
                    format!("{track}\t{task}")
                } else {
                    String::new()
                };
                Self {
                    variables: variables(amount),
                    ..Self::written(&text).about(*users)
                }
                .and(&[
                    (*is_added).into(),
                    amount.is_variable.into(),
                    amount.number,
                    amount.what.holder.on_the_wire(),
                ])
            }
            Progress::Reset { track, users } => Self::written(track).about(*users),
        }
    }

    pub(super) fn of_enrolling(enrolling: &Enrolling) -> Self {
        let sheet = Self::default().about(enrolling.users);
        match enrolling.what {
            Enrolment::Invited => sheet.and(&[enrolling.guild]),
            Enrolment::Removed { withdraws } => sheet.and(&[enrolling.guild, withdraws]),
        }
    }

    /// How much of a counter is to be reached is on no form any more.
    pub(super) fn of_pursuit(pursuit: &Pursuit) -> Self {
        Self::written(&format!("{}\t{}", pursuit.name, pursuit.code))
    }
}
