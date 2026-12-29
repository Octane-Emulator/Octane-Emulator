//! The forms of triggers that wait for what people do, or what is done with them.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::happening::{
    ButtonChoice, GroupChange, Happening, HappeningKind, Tap,
};
use crate::furniture::wired::menu::MenuFault;
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::{ItemId, Nature};

impl Reading<'_> {
    pub(super) fn happening(
        &self,
        kind: HappeningKind,
        terms: &Terms<'_>,
    ) -> Result<Happening, Fault> {
        // Zero is for any.
        let number = || self.number(0).unwrap_or_default().max(0);
        Ok(match kind {
            HappeningKind::DozesOff => Happening::DozesOff,
            HappeningKind::WakesUp => Happening::WakesUp,
            HappeningKind::BeginsDancing => Happening::BeginsDancing,
            HappeningKind::StopsDancing => Happening::StopsDancing,
            HappeningKind::RoomOpens => Happening::RoomOpens,
            HappeningKind::TakesItem => Happening::TakesItem(number()),
            HappeningKind::DiceRests => Happening::DiceRests(number()),
            HappeningKind::PressesKey => Happening::PressesKey(number()),
            HappeningKind::SaysOwnName => Happening::SaysOwnName(self.keyword()),
            HappeningKind::ClicksTile => Happening::ClicksTile(self.click_tiles()?),
            HappeningKind::ClicksSomebody => Happening::ClicksSomebody(Tap {
                blocks_menu: self.is_ticked(0),
                keeps_still: self.is_ticked(1),
            }),
            HappeningKind::ChangesGroup => Happening::ChangesGroup(GroupChange {
                has_left: self.is_ticked(0),
                group: GroupChange::typed(&self.form.text),
            }),
            HappeningKind::ChoosesButton => {
                let choice = ButtonChoice {
                    is_for_people: self.number(0) != Some(0),
                    button: self.form.text.trim_matches(|c| c <= ' ').to_owned(),
                };
                let mut buttons = terms.buttons();
                // One that waits for none is only not set yet.
                if !choice.button.is_empty()
                    && !buttons.any(|button| button.is(choice.is_for_people, &choice.button))
                {
                    return Err(Fault::Menu(MenuFault::NoSuchButton));
                }
                Happening::ChoosesButton(choice)
            }
            HappeningKind::SkipsScene => Happening::SkipsScene,
            HappeningKind::AnswersWindow => Happening::AnswersWindow(self.answers()?),
            HappeningKind::EndsWindow => Happening::EndsWindow(self.windows()?),
        })
    }

    /// The tiles somebody is to click, and nothing else.
    fn click_tiles(&self) -> Result<Picks, Fault> {
        let picks = self.furni_from(self.trigger_source());
        let is_tile = |id: &ItemId| {
            let item = self.item(*id);
            item.is_some_and(|item| item.definition.kind.nature == Nature::ClickTile)
        };
        if picks.source == FurniSource::Picked && !picks.items.iter().all(is_tile) {
            return Err(Fault::NotClickTiles);
        }
        Ok(picks)
    }
}
