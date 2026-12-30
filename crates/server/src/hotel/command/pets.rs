//! What becomes of pets.

use octane_game::room::pet::packet::inventory;
use octane_game::{Answer, Command, Question};

use super::emptying::Emptying;
use super::{Hotel, Outcome, Typist, key};
use crate::command::{PetInfo, Typed};
use crate::furniture::packet::out_of_date;
use crate::hotel::Moment;
use crate::hotel::ledger::MOVABLES;

/// What is said about doing away with pets.
const PETS: Emptying = Emptying {
    question: (
        "commands.succes.cmd_empty_pets.verify",
        "This will remove all pets from your inventory. Type :emptypets %generic.yes% to continue!",
    ),
    nobody: (
        "commands.error.cmd_empty_pets",
        "Target Habbo does not exist or is not online.",
    ),
    is_strict: true,
};

impl Hotel {
    /// Tells all there is to know about every pet in the room that has the name that was typed.
    pub(super) fn tell_pet(&self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_pet_info.pet_not_found",
                "\"Please provide a petname!\"",
            );
            return;
        };
        let (name, words, now) = (
            name.to_lowercase(),
            PetInfo::new(&self.texts, self.house.habits.window),
            now.seconds(),
        );
        let question = Question::new(None, move |survey| {
            let pets = survey.pets.iter();
            let called = pets.filter(|condition| condition.pet.name.to_lowercase() == name);
            Answer::Packets(called.map(|pet| words.about(pet, now)).collect())
        });
        self.tell_room(by.room, Command::Survey(by.visit, question));
    }

    /// Has them hear nothing more of what pets say, or hear it again.
    pub(super) fn mute_pets(&mut self, by: &Typist) {
        let Some(guest) = self.guest_mut(by.id) else {
            return;
        };
        let ignores = &mut guest.account.preferences.ignores_pets;
        *ignores = !*ignores;
        let (user, are_ignored) = (by.user, *ignores);
        self.desk
            .note(key(user), "whether they hear pets", move |store| {
                store.ignore_pets(user, are_ignored)
            });
        self.prick_ears(by.id);
        if are_ignored {
            self.answer(
                by,
                "commands.succes.cmd_mute_pets.ignored",
                "You're now ignoring pets.",
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_mute_pets.unignored",
                "You're no longer ignoring pets.",
            );
        }
    }

    /// Does away with every pet somebody has that is in no room, once whoever wants that has said
    /// that they mean it. There is no way back.
    pub(super) fn empty_pets(&mut self, by: &Typist, typed: &Typed) -> Outcome {
        let Some(whom) = self.whose_to_empty(by, typed, &PETS) else {
            return Outcome::Done;
        };
        let Some(session) = self.sessions.get_mut(&whom) else {
            return Outcome::Done;
        };
        let Some(guest) = session.guest() else {
            return Outcome::Done;
        };
        // What they have is not known yet.
        let Some(gone) = guest.pets.clear() else {
            return Outcome::Failed;
        };
        let name = guest.account.name.clone();
        let left = guest.pets.list().map(|pets| inventory(&pets));
        session.send(out_of_date());
        if let Some(left) = left {
            session.send(left);
        }
        self.desk
            .note(MOVABLES, "that pets are gone", move |store| {
                store.delete_pets(&gone)
            });
        self.answer_about(
            by,
            "commands.succes.cmd_empty_pets.cleared",
            "Pets inventory cleared!",
            ("%username%", &name),
        );
        Outcome::Done
    }
}
