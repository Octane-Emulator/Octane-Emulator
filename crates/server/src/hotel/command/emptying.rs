//! Whose belongings are to be done away with, and whether that is meant.

use std::collections::HashSet;

use octane_game::{Item, ItemId};
use octane_net::ConnectionId;

use super::{Hotel, Outcome, Typist};
use crate::command::Typed;
use crate::furniture::packet::{inventory, out_of_date};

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
    /// Whether they are asked again unless they write that word as it is, also with more behind it. Without that,
    /// any other word with more behind it does nothing.
    pub(super) is_strict: bool,
}

/// What is said about doing away with furniture.
const FURNITURE: Emptying = Emptying {
    question: (
        "commands.succes.cmd_empty.verify",
        "This will remove all items from your inventory. Type :empty %generic.yes% to continue!",
    ),
    nobody: (
        "commands.error.cmd_empty",
        "Target Habbo does not exist or is not online.",
    ),
    is_strict: false,
};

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
        let is_sure = if what.is_strict || typed.arguments() < 2 {
            typed.argument(0) == Some(&yes)
        } else {
            let word = typed.argument(0).unwrap_or_default();
            if word.to_lowercase() != yes.to_lowercase() {
                return None;
            }
            true
        };
        if !is_sure {
            let (name, otherwise) = what.question;
            let question = self.say_about(name, otherwise, ("%generic.yes%", &yes));
            if self.crowd(by.room) > CROWD {
                self.put_before(by.id, &question);
            } else {
                self.notify(by.id, question);
            }
            return None;
        }

        // With anything after a name, the emulator takes no notice of it.
        let Some(name) = typed.argument(1).filter(|_| typed.arguments() == 2) else {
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

    /// Does away with all furniture somebody has that is in no room, once whoever wants that has said that they mean it.
    pub(super) fn empty_furniture(&mut self, by: &Typist, typed: &Typed) -> Outcome {
        let Some(whom) = self.whose_to_empty(by, typed, &FURNITURE) else {
            return Outcome::Done;
        };
        let Some(session) = self.sessions.get_mut(&whom) else {
            return Outcome::Done;
        };
        let Some(guest) = session.guest() else {
            return Outcome::Done;
        };
        let catalogue = &self.catalogue;
        let mut gone: Vec<Item> = guest.furniture.look().cloned().collect();
        // What they have is not known yet.
        let Some(cleared) = guest.furniture.clear() else {
            return Outcome::Failed;
        };
        let cleared: HashSet<ItemId> = cleared.into_iter().collect();
        gone.retain(|item| cleared.contains(&item.id));
        let user = guest.account.id;
        let name = guest.account.name.clone();
        let left = guest.furniture.list();
        let left = left.map(|items| inventory(&items, catalogue));
        session.send(out_of_date());
        for packet in left.and_then(Result::ok).into_iter().flatten() {
            session.send(Ok(packet));
        }
        self.do_away_with(user, gone);
        self.answer_about(
            by,
            "commands.succes.cmd_empty.cleared",
            "Inventory cleared!",
            ("%username%", &name),
        );
        Outcome::Done
    }
}
