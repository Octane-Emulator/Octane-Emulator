//! What is on the forms of effects about how furniture and people look, and of those that adjust something about the room.

use super::Sheet;
use crate::furniture::wired::look::{Appearance, Look};
use crate::furniture::wired::tuning::Tuning;

impl Sheet {
    pub(super) fn of_look(look: &Look) -> Self {
        let is_everybody = i32::from(look.seen_by.is_everybody);
        let is_of_people = i32::from(look.is_of_people);
        let numbers = match look.becomes {
            Appearance::Veiled { veil, seconds } => vec![
                is_everybody,
                veil.transparency.into(),
                veil.lets_clicks_through.into(),
                veil.easing.into(),
                is_of_people,
                seconds.into(),
            ],
            Appearance::Glows(glow) => {
                let mut numbers = vec![is_everybody];
                numbers.extend(glow.numbers());
                numbers.push(is_of_people);
                numbers
            }
        };
        Self {
            picks: look.picked_in_order(),
            furni_sources: vec![look.furni.source.number()],
            user_sources: vec![look.seen_by.users.number(), look.people.number()],
            numbers,
            ..Self::default()
        }
    }

    pub(super) fn of_tuning(tuning: &Tuning) -> Self {
        match tuning {
            Tuning::Height {
                picks,
                thousandths,
                is_back,
            } => Self::with(picks).and(&[(*thousandths).into(), (*is_back).into()]),
            Tuning::Rollers(pace) => Self::default().and(&[(*pace).into()]),
            Tuning::Dice(picks) => Self::with(picks).and(&[picks.source.number()]),
            Tuning::Music { plays, place } => {
                let place = i32::try_from(*place).unwrap_or(i32::MAX);
                Self::default().and(&[(*plays).into(), place])
            }
        }
    }
}
