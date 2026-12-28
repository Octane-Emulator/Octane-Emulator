//! What is on the forms of conditions that ask something about people.

use super::Sheet;
use crate::furniture::wired::person::{Likeness, Once, PersonCheck, Quality};
use crate::furniture::wired::selector::Action;
use crate::furniture::wired::variable::Order;

impl Sheet {
    pub(super) fn of_action(action: Action) -> Self {
        Self::written(&action.text()).and(&[action.number()])
    }

    pub(super) fn of_person(check: &PersonCheck) -> Self {
        match check {
            PersonCheck::Is {
                what,
                users,
                quantifier,
            } => {
                let sheet = match what {
                    Quality::Near(range) => {
                        let numbers = [range.comparison.number(), users.number()];
                        Self::written(&range.text()).and(&numbers)
                    }
                    what => Self::of_quality(what),
                };
                sheet.about(*users).for_all(*quantifier)
            }
            PersonCheck::Among(likeness) => Self::of_likeness(likeness),
            PersonCheck::Dressed { outfit, quantifier } => {
                Self::of_outfit(outfit).for_all(*quantifier)
            }
            PersonCheck::Once(Once::Rested(seconds)) => {
                let seconds = i32::try_from(*seconds).unwrap_or(i32::MAX);
                Self::default().and(&[seconds])
            }
            PersonCheck::Once(Once::First(_) | Once::Daily(_)) => Self::default(),
        }
    }

    fn of_quality(what: &Quality) -> Self {
        match what {
            Quality::Gender(_) | Quality::Entitled | Quality::Near(_) => Self::default(),
            Quality::Ranked { order, rank } => {
                Self::default().and(&[(*rank).into(), order.on_the_wire()])
            }
            Quality::Member { is_other, group } => {
                let group = Some(group).filter(|&&group| *is_other && group > 0);
                Self::written(&group.map(ToString::to_string).unwrap_or_default())
            }
            Quality::Motto(text) | Quality::Tagged(text) => Self::written(text),
            Quality::Level(check) => {
                // There is no choice for any other level than one.
                let order = match check.order {
                    order @ (Order::Below | Order::Above) => order,
                    _ => Order::Same,
                };
                Self::written(&check.variable).and(&[check.level.into(), order.on_the_wire()])
            }
            Quality::Does(action) => Self::of_action(*action),
        }
    }

    fn of_likeness(likeness: &Likeness) -> Self {
        let among = likeness.among.number();
        Self {
            user_sources: vec![likeness.users.number(), among],
            ..Self::written(&likeness.name)
        }
        .for_all(likeness.quantifier)
        .and(&[likeness.sorts.number(), among])
    }
}
