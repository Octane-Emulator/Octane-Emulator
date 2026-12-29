//! Boxes that have quests and tasks of the day be variables.
//!
//! One that is called something and says which quest, which row of quests or which task it is about makes a variable that
//! people have: how far they are with that. The hotel knows how far that is, and only lets rooms change what it has said
//! wired may: see [`Syllabus`](crate::room::Syllabus).
//!
//! Beside a box that makes a counter it says how much of that is to be reached, whatever it is called, and what comes of
//! that are variables that are [worked out](super::variable) of the counter, like levels. One about a task of the day also
//! has a counter that people have begin at nothing every day.

use super::letters::{cut, on_one_line};
use super::variable::Maker;

/// What such a box is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Aim {
    /// A quest, and how far people are with it.
    Quest,
    /// Quests in a row, and how many of them people have completed.
    Chain,
    /// A task of the day, and how often people have done it today.
    Task,
}

/// What such a box is set to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pursuit {
    /// What it is about.
    pub of: Aim,
    /// What the variable is called.
    pub name: String,
    /// Which quest, which row of them or which task.
    pub code: String,
    /// How much of a counter beside it is to be reached. Clients have no place for that any more, but older boxes have it.
    pub target: i32,
}

/// How long the code of a quest can be, and that of a task, in the client's units.
const LONGEST_QUEST: usize = 500;
const LONGEST_TASK: usize = 100;

/// What is worked out of a counter, in the order of the numbers that go by. Rows of quests have no last one.
const PARTS: [&str; 5] = ["progress", "target", "is_complete", "percent", "remaining"];
const PARTS_OF_CHAIN: [&str; 4] = ["current_step", "total_steps", "is_complete", "percent"];

impl Pursuit {
    pub(super) const fn fresh(of: Aim) -> Self {
        Self {
            of,
            name: String::new(),
            code: String::new(),
            target: 0,
        }
    }

    /// One that says this, as it was written down or typed.
    #[must_use]
    pub fn new(of: Aim, name: &str, code: &str, target: i32) -> Self {
        let code = match of {
            // What comes before is what an older client had it called.
            Aim::Task => code.rsplit('\t').next().unwrap_or_default(),
            Aim::Quest | Aim::Chain => code,
        };
        let code = on_one_line(code);
        let code = code.trim_matches(|character| character <= ' ');
        let most = match of {
            Aim::Task => LONGEST_TASK,
            Aim::Quest | Aim::Chain => LONGEST_QUEST,
        };
        Self {
            of,
            name: Maker::stored_name(name),
            code: cut(code, most),
            target: target.max(0),
        }
    }

    /// One that somebody has typed: what it is called, and after a tab what it is about. An older client has only typed the
    /// task, and then it is called what it was `before`.
    pub(super) fn typed(typed: &str, target: Option<i32>, before: &Self) -> Self {
        let target = target.unwrap_or(before.target);
        let of = before.of;
        match typed.split_once('\t') {
            Some((name, code)) => Self::new(of, name, code, target),
            None if of == Aim::Task => Self {
                name: before.name.clone(),
                ..Self::new(of, "", typed, target)
            },
            None => Self::new(of, typed, "", target),
        }
    }

    /// Whether it makes a variable of its own.
    #[must_use]
    pub fn is_linked(&self) -> bool {
        !self.name.trim().is_empty() && !self.code.is_empty()
    }

    const fn parts(&self) -> &'static [&'static str] {
        match self.of {
            Aim::Chain => &PARTS_OF_CHAIN,
            Aim::Quest | Aim::Task => &PARTS,
        }
    }

    /// The numbers of what is worked out of a counter.
    pub(super) fn numbers(&self) -> impl Iterator<Item = u8> + use<> {
        (0..).take(self.parts().len())
    }

    /// What one of them is called.
    pub(super) fn part(&self, number: u8) -> &'static str {
        let parts = self.parts();
        parts.get(usize::from(number)).copied().unwrap_or_default()
    }

    /// What it is when so much has been counted.
    pub(super) fn value(&self, number: u8, counted: i32) -> i32 {
        let (done, target) = (counted.max(0), self.target);
        match number {
            0 if self.of == Aim::Chain && target > 0 => done.min(target),
            0 => done,
            1 => target,
            2 => (target > 0 && done >= target).into(),
            3 if target == 0 => 100,
            3 => {
                let percent = (i64::from(done) * 100).div_euclid(i64::from(target));
                i32::try_from(percent.min(100)).unwrap_or(100)
            }
            _ => target.saturating_sub(done).max(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Aim, Pursuit};

    #[test]
    fn what_is_typed_is_what_it_is_called_and_what_it_is_about() {
        let before = Pursuit::new(Aim::Quest, "old", "x", 7);
        let typed = Pursuit::typed("two words\tchat.\tfirst ", None, &before);
        assert_eq!(
            (typed.name.as_str(), typed.code.as_str(), typed.target),
            ("two_words", "chat.first", 7)
        );
        assert!(typed.is_linked());
        assert!(!Pursuit::typed("alone", Some(-3), &before).is_linked());

        let before = Pursuit::new(Aim::Task, "daily", "x", 7);
        let typed = Pursuit::typed("dance", Some(3), &before);
        assert_eq!(
            (typed.name.as_str(), typed.code.as_str(), typed.target),
            ("daily", "dance", 3)
        );
        let typed = Pursuit::typed("a\tb\tdance", None, &before);
        assert_eq!((typed.name.as_str(), typed.code.as_str()), ("a", "dance"));
    }

    #[test]
    fn what_is_left_of_a_counter_is_worked_out() {
        let values = |of, target, counted| {
            let pursuit = Pursuit::new(of, "", "", target);
            let numbers = pursuit.numbers();
            let values =
                numbers.map(|number| (pursuit.part(number), pursuit.value(number, counted)));
            values.map(|(_, value)| value).collect::<Vec<_>>()
        };
        assert_eq!(values(Aim::Quest, 3, 2), [2, 3, 0, 66, 1]);
        assert_eq!(values(Aim::Task, 3, 5), [5, 3, 1, 100, 0]);
        assert_eq!(values(Aim::Task, 0, -5), [0, 0, 0, 100, 0]);
        assert_eq!(values(Aim::Chain, 4, 9), [4, 4, 1, 100]);
        assert_eq!(values(Aim::Chain, 0, 9), [9, 0, 0, 100]);
        assert_eq!(
            values(Aim::Quest, i32::MAX, i32::MAX),
            [i32::MAX, i32::MAX, 1, 100, 0]
        );
    }
}
