//! Which poll people are asked in a room, and asking everybody in it something.

use octane_game::{Answer, Command, Question};

use super::Typist;
use crate::command::{Typed, Verb};
use crate::hotel::Hotel;
use crate::hotel::entrance::key;
use crate::knowledge::Subject;
use crate::poll::Polls;

/// How many seconds a room is asked something, unless somebody says otherwise, and how many they can say.
const USUALLY: i32 = 60;
const AT_LEAST: i32 = 5;
const AT_MOST: i32 = 3600;

/// What is typed for no poll at all.
const NONE: i32 = 0;

/// What somebody is told who has polls read again.
pub(super) const READ_AGAIN: (&str, &str) = (
    "commands.succes.cmd_update_polls",
    "Room polls have been reloaded!",
);

impl Hotel {
    /// Somebody types something about polls.
    pub(super) fn run_polls(&mut self, by: &Typist, verb: Verb, typed: &Typed) {
        match verb {
            Verb::SetPoll => self.set_poll(by, typed),
            Verb::WordQuiz => self.start_quiz(by, typed),
            _ => self.learn(by, Subject::Polls),
        }
    }

    /// There are these polls from now on.
    pub(super) fn learn_polls(&mut self, polls: Polls) -> String {
        self.polls = polls;
        self.texts.say(READ_AGAIN.0, READ_AGAIN.1)
    }

    /// Somebody says which poll people are asked in the room.
    fn set_poll(&mut self, by: &Typist, typed: &Typed) {
        let Some(poll) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_set_poll.missing_arg",
                "Missing poll id. Use 0 to remove the poll from this room.",
            );
            return;
        };
        let Some(poll) = poll.parse::<i32>().ok().filter(|&poll| poll >= 0) else {
            self.answer(
                by,
                "commands.error.cmd_set_poll.invalid_number",
                "Please specify a valid number. Use 0 to remove the poll.",
            );
            return;
        };
        let room = by.room;
        let is_known = poll == NONE || self.polls.get(poll).is_some();
        let Some(open) = self.open.get_mut(&room).filter(|_| is_known) else {
            self.answer_about(
                by,
                "commands.error.cmd_set_poll.not_found",
                "Poll %id% not found!",
                ("%id%", &poll.to_string()),
            );
            return;
        };
        open.record.poll = poll;
        self.desk
            .note(key(room), "the poll of a room", move |store| {
                store.set_poll(room, poll)
            });
        self.answer(
            by,
            "commands.succes.cmd_set_poll",
            "Room poll has been updated!",
        );
    }

    /// Somebody has the whole room asked something, unless it is being asked something already.
    fn start_quiz(&self, by: &Typist, typed: &Typed) {
        // A number at the end is for how long, and not something that is asked.
        let (question, seconds) = typed.timed();
        if question.is_empty() {
            let usage = self
                .texts
                .say("commands.description.cmd_word_quiz", ":wordquiz <question>");
            let question = Question::new(None, move |survey| {
                if survey.is_quizzed {
                    Answer::Packets(Vec::new())
                } else {
                    Answer::Notice(usage)
                }
            });
            self.tell_room(by.room, Command::Survey(by.visit, question));
            return;
        }
        let seconds = seconds.unwrap_or(USUALLY).clamp(AT_LEAST, AT_MOST);
        let seconds = u16::try_from(seconds).unwrap_or(u16::MAX);
        self.tell_room(by.room, Command::Quiz(question, seconds));
    }
}
