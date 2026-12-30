//! What becomes of bots.

use octane_game::{Answer, BotRule, Command, Question, Rights};

use super::emptying::Emptying;
use super::{Hotel, Outcome, Typist, key};
use crate::bot::packet::inventory;
use crate::command::Typed;
use crate::furniture::packet::out_of_date;
use crate::hotel::ledger::MOVABLES;

/// What is said about doing away with bots.
const BOTS: Emptying = Emptying {
    question: (
        "commands.succes.cmd_empty_bots.verify",
        "This will remove all bots from your inventory. Type :emptybots %generic.yes% to continue!",
    ),
    nobody: (
        "commands.error.cmd_empty_bots",
        "Target Habbo does not exist or is not online.",
    ),
    is_strict: true,
};

impl Hotel {
    /// Lists the bots in the room, for those who have rights in it.
    pub(super) fn tell_bots(&self, by: &Typist) -> Outcome {
        if by.rights == Rights::None {
            return Outcome::Said;
        }
        let total = self.texts.say("total", "Total");
        let (name, number) = (
            self.texts.say("generic.bot.name", "Bot"),
            self.texts.say("generic.bot.id", "ID"),
        );
        let window = self.house.habits.window;
        let question =
            Question::new(None, move |survey| {
                let mut list = format!("{total}: {}", survey.bots.len());
                list.extend(survey.bots.iter().map(|(id, called)| {
                    format!("\r<b>{name}</b>: {called} <b>{number}</b>: {id}")
                }));
                Answer::Packets(vec![window.show(&list)])
            });
        self.tell_room(by.room, Command::Survey(by.visit, question));
        Outcome::Done
    }

    /// Has the bots in the room stay where they are, or lets them go.
    pub(super) fn freeze_bots(&mut self, by: &Typist) {
        if by.rights != Rights::Owner {
            self.refuse_here(by);
            return;
        }
        let Some(open) = self.open.get_mut(&by.room) else {
            return;
        };
        open.lets_bots_walk = !open.lets_bots_walk;
        let may_walk = open.lets_bots_walk;
        self.tell_room(by.room, Command::RuleBots(BotRule::MayWalk(may_walk)));
        if may_walk {
            self.answer(
                by,
                "commands.succes.cmd_freeze_bots.unfrozen",
                "Bots can now walk through your room.",
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_freeze_bots.frozen",
                "Bots are now frozen.",
            );
        }
    }

    /// Has them hear nothing more of what bots say, or hear it again.
    pub(super) fn mute_bots(&mut self, by: &Typist) {
        let Some(guest) = self.guest_mut(by.id) else {
            return;
        };
        let ignores = &mut guest.account.preferences.ignores_bots;
        *ignores = !*ignores;
        let (user, are_ignored) = (by.user, *ignores);
        self.desk
            .note(key(user), "whether they hear bots", move |store| {
                store.ignore_bots(user, are_ignored)
            });
        self.prick_ears(by.id);
        if are_ignored {
            self.answer(
                by,
                "commands.succes.cmd_mute_bots.ignored",
                "You are now ignoring bots.",
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_mute_bots.unignored",
                "You are no longer ignoring bots.",
            );
        }
    }

    /// Does away with every bot somebody has that is in no room, once whoever wants that has said
    /// that they mean it. There is no way back.
    pub(super) fn empty_bots(&mut self, by: &Typist, typed: &Typed) -> Outcome {
        let Some(whom) = self.whose_to_empty(by, typed, &BOTS) else {
            return Outcome::Done;
        };
        let Some(session) = self.sessions.get_mut(&whom) else {
            return Outcome::Done;
        };
        let Some(guest) = session.guest() else {
            return Outcome::Done;
        };
        // What they have is not known yet.
        let Some(gone) = guest.bots.clear() else {
            return Outcome::Failed;
        };
        let name = guest.account.name.clone();
        let left = guest.bots.list().map(|bots| inventory(&bots));
        session.send(out_of_date());
        if let Some(left) = left {
            session.send(left);
        }
        self.desk
            .note(MOVABLES, "that bots are gone", move |store| {
                store.delete_bots(&gone)
            });
        self.answer_about(
            by,
            "commands.succes.cmd_empty_bots.cleared",
            "Bots inventory cleared!",
            ("%username%", &name),
        );
        Outcome::Done
    }
}
