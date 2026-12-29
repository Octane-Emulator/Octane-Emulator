//! What is on the forms of boxes that put furniture in a room, take it out or have people get it.

use super::{PICKS, Sheet};
use crate::furniture::wired::source::FurniSource;
use crate::furniture::wired::supply::{Doubling, Endowing, Making, Supply};
use crate::furniture::wired::variable::{Holder, Variable};

impl Sheet {
    pub(super) fn of_supply(supply: &Supply) -> Self {
        match supply {
            Supply::Double(doubling) => Self::of_doubling(doubling),
            Supply::Dissolve(picks) => Self::with(picks),
            Supply::Make(making) => Self::of_making(making),
            Supply::Return { picks, is_for_good } => {
                Self::with(picks).and(&[(*is_for_good).into()])
            }
            Supply::Endow(Endowing {
                article,
                amount,
                is_taken,
                users,
            }) => {
                Self::default()
                    .about(*users)
                    .and(&[*article, (*amount).into(), (*is_taken).into()])
            }
        }
    }

    /// What was picked stays on it though it may be gone.
    fn of_doubling(doubling: &Doubling) -> Self {
        let number = &doubling.number;
        let made = |id| Variable::Made(id);
        let given = doubling.variable.map(made);
        let given = given.as_ref().map(|given| (Holder::Furni, given));
        let other = number.what.named().filter(|_| number.is_variable);
        let variables = if doubling.has_variable {
            Variable::list(&[given, other])
        } else {
            Vec::new()
        };
        Self {
            most_picks: Some(PICKS),
            picks: doubling.models.iter().map(|model| model.id).collect(),
            furni_sources: vec![
                FurniSource::Picked.number(),
                doubling.beside.number(),
                number.what.furni.source.number(),
            ],
            user_sources: vec![doubling.users.number(), number.what.users.number()],
            variables,
            ..Self::default()
        }
        .and(&[
            doubling.is_at_person.into(),
            doubling.is_elsewhere.into(),
            doubling.height.number(),
            doubling.columns.into(),
            doubling.rows.into(),
            doubling.rise.into(),
            doubling.has_variable.into(),
            number.is_variable.into(),
            number.number,
            number.what.holder.on_the_wire(),
        ])
    }

    fn of_making(making: &Making) -> Self {
        let (column, row) = making.square;
        Self::default().and(&[
            making.article,
            making.amount.into(),
            making.is_elsewhere.into(),
            column,
            row,
            making.facing.rotation().into(),
        ])
    }
}
