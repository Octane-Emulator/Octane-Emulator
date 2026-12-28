//! Whose belongings are to be done away with, and whether that is meant.

use polaris_net::ConnectionId;

use polaris_game::Item;

use super::{Hotel, Outcome, Typist};
use crate::command::{Typed, packet};
use crate::furniture::packet::{inventory, out_of_date};
use crate::hotel::discarding::{category_of, is_chest};
use crate::hotel::ledger::MOVABLES;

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
        let has_chests = |item: &&Item| is_chest(category_of(catalogue, item));
        let chests: Vec<Item> = guest.furniture.look().filter(has_chests).cloned().collect();
        // What they have is not known yet.
        let Some(mut gone) = guest.furniture.clear() else {
            return Outcome::Failed;
        };
        gone.retain(|item| !chests.iter().any(|chest| chest.id == *item));
        for chest in chests {
            guest.furniture.add(chest);
        }
        let name = guest.account.name.clone();
        let left = guest.furniture.list();
        let left = left.map(|items| inventory(&items, catalogue));
        session.send(out_of_date());
        for packet in left.and_then(Result::ok).into_iter().flatten() {
            session.send(Ok(packet));
        }
        self.desk
            .note(MOVABLES, "that furniture is gone", move |store| {
                store.delete_furniture(&gone)
            });
        self.answer_about(
            by,
            "commands.succes.cmd_empty.cleared",
            "Inventory cleared!",
            ("%username%", &name),
        );
        Outcome::Done
    }
}
