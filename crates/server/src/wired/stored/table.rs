//! What boxes are written down as that do something with tables. How that is written is the same as on their forms, and so
//! it is the room's to say.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{Bookmark, Check, Deed, Extra, Setup, Survey, Upkeep};

use super::Source;

impl Source<'_> {
    /// Without what was picked and is not there any more.
    fn without_missing(&self, items: &mut Vec<ItemId>) {
        items.retain(|&item| self.state(item).is_some());
    }

    pub(super) fn upkeep(&self) -> Upkeep {
        let mut upkeep = Upkeep::read(self.all).unwrap_or_default().0;
        self.without_missing(&mut upkeep.items);
        upkeep
    }

    pub(super) fn survey(&self) -> Survey {
        let mut survey = Survey::read(self.all).unwrap_or_default();
        self.without_missing(&mut survey.items);
        survey
    }

    pub(super) fn bookmark(&self) -> Bookmark {
        let mut mark = Bookmark::read(self.all).unwrap_or_default();
        self.without_missing(&mut mark.items);
        mark
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<String> {
    match setup {
        Setup::Effect(effect) => match &effect.deed {
            Deed::Tabulate(upkeep) => Some(upkeep.text(effect.delay.number())),
            _ => None,
        },
        Setup::Condition(condition) => match &condition.check {
            Check::Survey(survey) => Some(survey.text()),
            _ => None,
        },
        Setup::Extra(Extra::Bookmark(mark)) => Some(mark.text()),
        _ => None,
    }
}
