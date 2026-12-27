//! Whose belongings are to be done away with, and whether that is meant.

use polaris_net::ConnectionId;

use super::{Hotel, Typist};
use crate::command::{Typed, packet};

/// Whoever holds this may do away with what others have.
const EMPTIES_OTHERS: &str = "acc_empty_others";
/// With more people than this around, a question is asked in a window of its own.
const CROWD: i32 = 10;

/// What is said about doing away with belongings of one kind: the names of the texts, and what they
/// are in a hotel that does not have them.
pub(super) struct Emptying {
    /// Whether somebody means it, with the word to say so.
    pub(super) question: (&'static str, &'static str),
    /// That there is nobody of that name.
    pub(super) nobody: (&'static str, &'static str),
}

impl Hotel {
    /// Whose belongings somebody wants to do away with: their own, or, for some, those of others.
    /// `None` when they have still to say that they mean it, or may not, which they are told.
    pub(super) fn whose_to_empty(
        &self,
        by: &Typist,
        typed: &Typed,
        what: &Emptying,
    ) -> Option<ConnectionId> {
        let yes = self.texts.say("generic.yes", "Yes");
        if typed.argument(0) != Some(&yes) {
            let (name, otherwise) = what.question;
            let question = self.say_about(name, otherwise, ("%generic.yes%", &yes));
            if self.crowd(by.room) > CROWD {
                self.tell_each([by.id], &packet::alert(&question));
            } else {
                self.notify(by.id, question);
            }
            return None;
        }

        let Some(name) = typed.argument(1) else {
            return Some(by.id);
        };
        let empties_others = self
            .guest(by.id)
            .is_some_and(|guest| guest.account.rank.holds(EMPTIES_OTHERS));
        if !empties_others {
            self.refuse_here(by);
            return None;
        }
        let Some(whom) = self.person(name) else {
            let (name, otherwise) = what.nobody;
            self.answer(by, name, otherwise);
            return None;
        };
        if whom != by.id && !self.may_act_on(by, whom) {
            self.refuse(by);
            return None;
        }
        Some(whom)
    }
}
