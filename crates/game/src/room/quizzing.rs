//! A question that everybody in the room says yes or no to, for as long as somebody has given them.

use super::Room;
use super::games::Task;
use super::packet;
use super::visitor::{Client, VisitId};

/// A question, and what has been said to it. It stays when the time is over, and is nothing by then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Quiz {
    question: String,
    /// Until when, in seconds since 1970.
    ends: i32,
    no: i32,
    yes: i32,
    /// The users who have said something.
    voters: Vec<i32>,
}

/// So many seconds in thousandths, as clients are told them.
const fn thousandths(seconds: i32) -> i32 {
    seconds.saturating_mul(1000)
}

impl<C: Client> Room<C> {
    /// The question that is open now.
    fn quiz_now(&self) -> Option<&Quiz> {
        let now = self.wired.seconds();
        self.quiz.as_ref().filter(|quiz| now < quiz.ends)
    }

    /// Whether everybody is being asked something.
    pub(super) fn is_quizzed(&self) -> bool {
        self.quiz_now().is_some()
    }

    /// Asks everybody something for so many seconds, unless they are being asked something already.
    pub(super) fn ask_everybody(&mut self, question: String, seconds: u16) {
        if self.is_quizzed() || seconds == 0 {
            return;
        }
        let ends = self.wired.seconds().saturating_add(i32::from(seconds));
        self.tell(packet::quiz(&question, thousandths(i32::from(seconds))));
        self.quiz = Some(Quiz {
            question,
            ends,
            no: 0,
            yes: 0,
            voters: Vec::new(),
        });
        let after = u64::from(seconds).saturating_mul(1000);
        self.timetable.plan(after, Task::CountVotes(ends));
    }

    /// Somebody says yes or no, which they do once. Nobody does to a question that says nothing.
    pub(super) fn vote(&mut self, visit: VisitId, is_yes: bool) {
        if !self.is_quizzed() {
            return;
        }
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let quiz = self.quiz.as_mut();
        let quiz = quiz.filter(|quiz| !quiz.question.is_empty() && !quiz.voters.contains(&user));
        let Some(quiz) = quiz else { return };
        let votes = if is_yes { &mut quiz.yes } else { &mut quiz.no };
        *votes = votes.saturating_add(1);
        quiz.voters.push(user);
        let packet = packet::vote(user, is_yes, quiz.no, quiz.yes);
        self.tell(packet);
    }

    /// The time for a question is over, and everybody hears what was said. Another may have taken its place.
    pub(super) fn count_votes(&mut self, ends: i32) {
        let quiz = self.quiz.as_ref();
        let quiz = quiz.filter(|quiz| quiz.ends == ends && !quiz.question.is_empty());
        if let Some(quiz) = quiz {
            self.tell(packet::votes(quiz.no, quiz.yes));
        }
    }

    /// Asks the last to come in what everybody is being asked. Whoever has said something already sees how it stands.
    pub(super) fn ask_newcomer(&self) {
        let (Some(newcomer), Some(quiz)) = (self.visitors.last(), self.quiz_now()) else {
            return;
        };
        let left = quiz.ends.saturating_sub(self.wired.seconds());
        self.tell_one(
            newcomer.visit,
            packet::quiz(&quiz.question, thousandths(left)),
        );
        if quiz.voters.contains(&newcomer.profile.id) {
            self.tell_one(newcomer.visit, packet::votes(quiz.no, quiz.yes));
        }
    }
}
