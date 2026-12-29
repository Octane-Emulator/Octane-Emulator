//! The forms of boxes about the windows of a room.

use super::{Fault, Reading};
use crate::furniture::Nature;
use crate::furniture::window::is_input;
use crate::furniture::wired::source::Picks;
use crate::furniture::wired::window::{
    Answers, WindowCheck, WindowDeed, WindowFault, offered, windows_of,
};

impl Reading<'_> {
    /// The furniture that was picked, all of which has to have a window. What is gone does no harm.
    pub(super) fn windows(&self) -> Result<Picks, Fault> {
        let items = self.present(&self.picks);
        let has_window = |id| {
            let item = self.item(id);
            item.is_some_and(|item| matches!(item.definition.kind.nature, Nature::Window(_)))
        };
        if self.picks.is_empty() || !items.iter().all(|&id| has_window(id)) {
            return Err(Fault::Window(WindowFault::NoWindow));
        }
        Ok(windows_of(items))
    }

    fn is_opted(&self) -> bool {
        self.number(0).is_some_and(|number| number != 0)
    }

    pub(super) fn window_deed(&self, opens: bool) -> Result<WindowDeed, Fault> {
        let picks = self.windows()?;
        if self.form.delay < 0 {
            return Err(Fault::Window(WindowFault::Delay));
        }
        Ok(WindowDeed {
            opens,
            picks,
            users: self.users(),
            reaches_group: self.is_opted(),
        })
    }

    pub(super) fn window_check(&self) -> Result<WindowCheck, Fault> {
        Ok(WindowCheck {
            picks: self.windows()?,
            users: self.users(),
            by_group: self.is_opted(),
            quantifier: self.quantifier(),
        })
    }

    /// What somebody has to do in windows, which has to be something that can be done in one of the room.
    pub(super) fn answers(&self) -> Result<Answers, Fault> {
        let picks = self.windows()?;
        let inputs: Vec<String> = self.form.text.split('\t').map(ToOwned::to_owned).collect();
        let offered = offered(self.arrangement);
        let is_twice =
            |(at, input): (usize, &String)| inputs.iter().take(at).any(|one| one == input);
        let will_do = inputs.len() <= Answers::MOST
            && inputs
                .iter()
                .all(|input| is_input(input) && offered.contains(input))
            && !inputs.iter().enumerate().any(is_twice);
        if !will_do {
            return Err(Fault::Window(WindowFault::Inputs));
        }
        Ok(Answers { picks, inputs })
    }
}
