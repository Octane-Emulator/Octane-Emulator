//! What people do, or what is done with them, that a trigger can wait for.

use super::setup::Keyword;
use super::source::Picks;
use super::window::{Answers, windows_of};

/// What sort of thing that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HappeningKind {
    /// Somebody falls asleep.
    DozesOff,
    /// Somebody wakes up.
    WakesUp,
    /// Somebody begins to dance.
    BeginsDancing,
    /// Somebody stops dancing.
    StopsDancing,
    /// Somebody gets something in their hand.
    TakesItem,
    /// A dice comes to rest.
    DiceRests,
    /// Somebody presses a key.
    PressesKey,
    /// The room is opened.
    RoomOpens,
    /// Somebody says their own name.
    SaysOwnName,
    /// Somebody clicks a tile that is there for that.
    ClicksTile,
    /// Somebody clicks somebody.
    ClicksSomebody,
    /// Somebody comes to be in a group, or is not in it any more.
    ChangesGroup,
    /// Somebody chooses a button that boxes have put in a menu.
    ChoosesButton,
    /// Somebody skips it that their view is shown around.
    SkipsScene,
    /// Somebody does something in a window that wired has opened.
    AnswersWindow,
    /// Somebody is done with one.
    EndsWindow,
}

/// What has to happen for such a trigger to go off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happening {
    /// Somebody falls asleep.
    DozesOff,
    /// Somebody wakes up.
    WakesUp,
    /// Somebody begins to dance.
    BeginsDancing,
    /// Somebody stops dancing.
    StopsDancing,
    /// Somebody gets this in their hand, by the client's number, or anything if it is zero.
    TakesItem(i32),
    /// A dice comes to rest and shows this, or anything if it is zero.
    DiceRests(i32),
    /// Somebody presses this key, by the client's number, or any if it is zero.
    PressesKey(i32),
    /// The room is opened.
    RoomOpens,
    /// Somebody says their own name. The words are those of a trigger that waits for them, which this one does not look at.
    SaysOwnName(Keyword),
    /// Somebody clicks one of these tiles.
    ClicksTile(Picks),
    /// Somebody clicks somebody.
    ClicksSomebody(Tap),
    /// Somebody comes to be in a group, or is not in it any more.
    ChangesGroup(GroupChange),
    /// Somebody chooses a button that boxes have put in a menu.
    ChoosesButton(ButtonChoice),
    /// Somebody skips it that their view is shown around.
    SkipsScene,
    /// Somebody does one of these things in a window that wired has opened.
    AnswersWindow(Answers),
    /// Somebody is done with one of these windows.
    EndsWindow(Picks),
}

/// What a click on somebody does not do then, which it does otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tap {
    /// The client does not open its menu about whoever was clicked.
    pub blocks_menu: bool,
    /// Whoever has clicked does not turn to them.
    pub keeps_still: bool,
}

/// What becomes of somebody and a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GroupChange {
    /// Whether they are not in it any more.
    pub has_left: bool,
    /// The number of the group, or nothing for that of the room. There is no group of the number zero.
    pub group: Option<i32>,
}

impl GroupChange {
    /// The group whose number somebody has typed. What is no such number stands for that of the room.
    #[must_use]
    pub fn typed(text: &str) -> Option<i32> {
        let group = text.trim_matches(|c| c <= ' ').parse().ok();
        group.filter(|&group| group > 0)
    }

    /// The number the client knows either change by.
    #[must_use]
    pub const fn number(self) -> i32 {
        if self.has_left { 1 } else { 0 }
    }

    /// Whether this is what somebody has done, in a room of some group.
    pub(crate) fn is(self, group: i32, has_left: bool, of_the_room: i32) -> bool {
        group > 0 && has_left == self.has_left && group == self.group.unwrap_or(of_the_room)
    }
}

/// A button in one of the menus that boxes make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonChoice {
    /// Whether it is in the one about people, and not in that about furniture.
    pub is_for_people: bool,
    /// The name of the button. There is none without one.
    pub button: String,
}

impl Default for ButtonChoice {
    fn default() -> Self {
        Self {
            is_for_people: true,
            button: String::new(),
        }
    }
}

impl Happening {
    /// What one waits for that nobody has set.
    pub(super) fn fresh(kind: HappeningKind) -> Self {
        match kind {
            HappeningKind::DozesOff => Self::DozesOff,
            HappeningKind::WakesUp => Self::WakesUp,
            HappeningKind::BeginsDancing => Self::BeginsDancing,
            HappeningKind::StopsDancing => Self::StopsDancing,
            HappeningKind::TakesItem => Self::TakesItem(0),
            HappeningKind::DiceRests => Self::DiceRests(0),
            HappeningKind::PressesKey => Self::PressesKey(0),
            HappeningKind::RoomOpens => Self::RoomOpens,
            HappeningKind::SaysOwnName => Self::SaysOwnName(Keyword::default()),
            HappeningKind::ClicksTile => Self::ClicksTile(Picks::default()),
            HappeningKind::ClicksSomebody => Self::ClicksSomebody(Tap::default()),
            HappeningKind::ChangesGroup => Self::ChangesGroup(GroupChange::default()),
            HappeningKind::ChoosesButton => Self::ChoosesButton(ButtonChoice::default()),
            HappeningKind::SkipsScene => Self::SkipsScene,
            HappeningKind::AnswersWindow => Self::AnswersWindow(Answers {
                picks: windows_of(Vec::new()),
                inputs: Vec::new(),
            }),
            HappeningKind::EndsWindow => Self::EndsWindow(windows_of(Vec::new())),
        }
    }

    pub(super) const fn kind(&self) -> HappeningKind {
        match self {
            Self::DozesOff => HappeningKind::DozesOff,
            Self::WakesUp => HappeningKind::WakesUp,
            Self::BeginsDancing => HappeningKind::BeginsDancing,
            Self::StopsDancing => HappeningKind::StopsDancing,
            Self::TakesItem(_) => HappeningKind::TakesItem,
            Self::DiceRests(_) => HappeningKind::DiceRests,
            Self::PressesKey(_) => HappeningKind::PressesKey,
            Self::RoomOpens => HappeningKind::RoomOpens,
            Self::SaysOwnName(_) => HappeningKind::SaysOwnName,
            Self::ClicksTile(_) => HappeningKind::ClicksTile,
            Self::ClicksSomebody(_) => HappeningKind::ClicksSomebody,
            Self::ChangesGroup(_) => HappeningKind::ChangesGroup,
            Self::ChoosesButton(_) => HappeningKind::ChoosesButton,
            Self::SkipsScene => HappeningKind::SkipsScene,
            Self::AnswersWindow(_) => HappeningKind::AnswersWindow,
            Self::EndsWindow(_) => HappeningKind::EndsWindow,
        }
    }

    /// Whether it says whom somebody has clicked, which the boxes beside it can then be about.
    pub(super) const fn has_somebody_clicked(&self) -> bool {
        matches!(self, Self::ClicksSomebody(_) | Self::ChoosesButton(_))
    }

    /// The furniture that was picked for it.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::ClicksTile(picks)
            | Self::EndsWindow(picks)
            | Self::AnswersWindow(Answers { picks, .. }) => Some(picks),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::ClicksTile(picks)
            | Self::EndsWindow(picks)
            | Self::AnswersWindow(Answers { picks, .. }) => Some(picks),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GroupChange;

    #[test]
    fn a_group_is_typed_by_its_number() {
        assert_eq!(GroupChange::typed(" 12 "), Some(12));
        for text in ["", "0", "-3", "12a", "99999999999"] {
            assert_eq!(GroupChange::typed(text), None, "{text}");
        }
    }

    #[test]
    fn a_change_is_of_one_group_and_one_way() {
        let own = GroupChange::default();
        assert!(own.is(5, false, 5));
        assert!(!own.is(5, true, 5));
        assert!(!own.is(5, false, 6));
        assert!(!own.is(0, false, 0), "a room without a group");
        let other = GroupChange {
            has_left: true,
            group: Some(7),
        };
        assert!(other.is(7, true, 5));
        assert!(!other.is(5, true, 5));
    }
}
