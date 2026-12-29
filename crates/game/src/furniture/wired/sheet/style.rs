//! What is on the forms of boxes that have people wear an effect, or that give them a tag.

use super::Sheet;
use crate::furniture::wired::style::{Outfit, Style};

impl Sheet {
    pub(super) fn of_style(style: &Style) -> Self {
        match style {
            Style::Tag { tag, users, .. } => Self::written(tag).about(*users),
            Style::Effect(costume) => Self::default().about(costume.users).and(&costume.numbers()),
            Style::Outfit(outfit) => Self::of_outfit(outfit),
            Style::AnyOutfit(outfit) => Self {
                furni_sources: Vec::new(),
                ..Self::of_outfit(outfit)
            }
            .and(&[outfit.effect]),
        }
    }

    pub(super) fn of_outfit(outfit: &Outfit) -> Self {
        Self {
            text: outfit.text.clone(),
            ..Self::with(&outfit.picks)
        }
        .about(outfit.users)
        .and(&[outfit.effect, outfit.choice])
    }
}
