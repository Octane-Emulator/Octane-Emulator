//! Polls: questions that whoever comes into a room is asked, one after the other. A room has one of them or none.
//!
//! Somebody who has answered any of its questions, or did not want to, is not asked again. Whoever answers the last one and
//! has answered all others gets a badge, if there is one for it. What a whole room says yes or no to is something else, and
//! is the room's own (`room/quizzing.rs` in `polaris-game`).

pub mod packet;
pub(crate) mod table;

use std::collections::HashMap;

use crate::shop::NewBadge;

/// How long an answer is at most in the database.
const LONGEST_ANSWER: usize = 255;

/// Something somebody is asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Question {
    /// Its number.
    pub id: i32,
    /// Where it comes among the others.
    pub place: i32,
    /// How it is answered: 1 is by one of the choices, 2 by any of them, and anything else by writing something.
    pub kind: i32,
    /// What is asked.
    pub text: String,
    /// How many have to be chosen. With a question that follows on another, the choice it follows on, of which the first is 0.
    pub least: i32,
    /// What there is to choose, each with what the client calls it.
    pub choices: Vec<(String, String)>,
}

/// A question that everybody is asked, with those that are asked only after some of its answers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MainQuestion {
    /// The question itself.
    pub question: Question,
    /// What may be asked after it, in order.
    pub follow_ups: Vec<Question>,
}

/// Some questions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Poll {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub title: String,
    /// What somebody is told who has answered.
    pub thanks: String,
    /// The badge for that, or nothing.
    pub badge: String,
    /// What is asked, in order.
    pub questions: Vec<MainQuestion>,
    /// The question after which there is a badge.
    last: i32,
}

/// A question as it is in the database, with the poll and the question it belongs to. That is no question for one of its own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredQuestion {
    /// The poll.
    pub poll: i32,
    /// The question it follows on.
    pub parent: i32,
    /// The question itself, without its choices.
    pub question: Question,
    /// Its choices in one text: `name:text;name:text`.
    pub choices: String,
}

/// A text taken apart as Java does it, which leaves out what is empty at its end.
fn split(text: &str, sign: char) -> Vec<&str> {
    if !text.contains(sign) {
        return vec![text];
    }
    let mut parts: Vec<&str> = text.split(sign).collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

/// What there is to choose. `None` when that cannot be read.
fn choices(text: &str) -> Option<Vec<(String, String)>> {
    let choice = |choice| match split(choice, ':').as_slice() {
        [name, text, ..] => Some(((*name).to_owned(), (*text).to_owned())),
        _ => None,
    };
    split(text, ';').into_iter().map(choice).collect()
}

impl Poll {
    /// A poll that asks nothing yet.
    #[must_use]
    pub fn new(id: i32, title: String, thanks: String, badge: String) -> Self {
        Self {
            id,
            title,
            thanks,
            badge,
            ..Self::default()
        }
    }

    /// Whether it asks this, of everybody or after some answer.
    #[must_use]
    pub fn asks(&self, question: i32) -> bool {
        self.questions.iter().any(|main| {
            main.question.id == question || main.follow_ups.iter().any(|one| one.id == question)
        })
    }

    /// What there is for whoever answers this question.
    #[must_use]
    pub fn prize_after(&self, question: i32) -> Option<Finish> {
        let has_prize = self.last == question && !self.badge.is_empty();
        has_prize.then(|| Finish {
            questions: self.questions.iter().map(|main| main.question.id).collect(),
            badge: self.badge.clone(),
        })
    }

    fn put(&mut self, parent: i32, question: Question) {
        if parent <= 0 {
            self.last = question.id;
            self.questions.push(MainQuestion {
                question,
                follow_ups: Vec::new(),
            });
            self.questions.sort_by_key(|main| main.question.place);
        } else if let Some(main) = self.questions.iter_mut().find(|q| q.question.id == parent) {
            main.follow_ups.push(question);
            main.follow_ups.sort_by_key(|question| question.place);
        }
    }
}

/// All polls there are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Polls(HashMap<i32, Poll>);

impl Polls {
    /// These polls with these questions, which have to come in the order of what they follow on and then of their places.
    #[must_use]
    pub fn new(polls: Vec<Poll>, questions: Vec<StoredQuestion>) -> Self {
        let mut polls: HashMap<i32, Poll> = polls.into_iter().map(|poll| (poll.id, poll)).collect();
        for stored in questions {
            let Some(poll) = polls.get_mut(&stored.poll) else {
                continue;
            };
            let mut question = stored.question;
            if question.kind == 1 || question.kind == 2 {
                let Some(choices) = choices(&stored.choices) else {
                    tracing::error!(
                        question = question.id,
                        "its choices cannot be read, so it is not asked"
                    );
                    continue;
                };
                question.choices = choices;
            }
            poll.put(stored.parent, question);
        }
        Self(polls)
    }

    /// The poll with this number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Poll> {
        self.0.get(&id)
    }
}

/// What somebody says to a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The poll.
    pub poll: i32,
    /// The question.
    pub question: i32,
    /// What they say, or have chosen.
    parts: Vec<String>,
}

/// How many things somebody can say to a question.
pub const MOST_PARTS: i32 = 20;
/// How long each of them is at most.
const LONGEST_PART: usize = 255;
/// And all of them together, with a colon before each.
const LONGEST_TOGETHER: usize = 2048;

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

impl Reply {
    /// Somebody says this, unless that is more than anybody can.
    #[must_use]
    pub fn new(poll: i32, question: i32, parts: Vec<String>) -> Option<Self> {
        let lengths = parts.iter().map(|part| length(part).saturating_add(1));
        let is_short = parts.iter().all(|part| length(part) <= LONGEST_PART);
        let fits = is_short && !parts.is_empty() && lengths.sum::<usize>() <= LONGEST_TOGETHER;
        fits.then_some(Self {
            poll,
            question,
            parts,
        })
    }

    /// Whether it is to what the whole room is asked and not to a poll.
    #[must_use]
    pub const fn is_vote(&self) -> bool {
        self.poll == 0 && self.question <= 0
    }

    /// A yes or a no, if it is either.
    #[must_use]
    pub fn vote(&self) -> Option<bool> {
        match self.parts.concat().replace(':', "").as_str() {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        }
    }

    /// What is written down.
    #[must_use]
    pub fn text(&self) -> String {
        let text = self.parts.join(":");
        let short = crate::chat::shorten(&text, LONGEST_ANSWER);
        // Where the emulator cuts a sign in two, its database makes a question mark of the half that is left.
        let is_cut = short.len() < text.len() && length(short) < LONGEST_ANSWER;
        format!("{short}{}", if is_cut { "?" } else { "" })
    }
}

/// What there is for whoever has answered all of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finish {
    /// The questions.
    pub questions: Vec<i32>,
    /// The badge.
    pub badge: String,
}

/// What somebody has got for their answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Earned {
    /// This badge.
    Badge(NewBadge),
    /// Nothing, as they have the badge already.
    Before,
}

#[cfg(test)]
mod tests {
    use super::{Poll, Polls, Question, Reply, StoredQuestion, choices};

    fn stored(id: i32, parent: i32, place: i32) -> StoredQuestion {
        StoredQuestion {
            poll: 1,
            parent,
            question: Question {
                id,
                place,
                kind: 3,
                ..Question::default()
            },
            choices: String::new(),
        }
    }

    #[test]
    fn questions_are_in_order_and_follow_on_those_that_everybody_is_asked() {
        let poll = Poll::new(1, String::new(), String::new(), "ONE".to_owned());
        // The last to be read is the last, wherever it comes.
        let questions = [(4, -1, 9), (2, 0, 3), (5, 2, 8), (6, 2, 7), (7, 5, 1)];
        let questions = questions.map(|(id, parent, place)| stored(id, parent, place));
        let polls = Polls::new(vec![poll], questions.to_vec());
        let poll = polls.get(1).cloned().unwrap_or_default();
        let order = |questions: &[Question]| questions.iter().map(|q| q.id).collect::<Vec<_>>();
        let asked: Vec<_> = poll
            .questions
            .iter()
            .map(|main| (main.question.id, order(&main.follow_ups)))
            .collect();
        assert_eq!(asked, [(2, vec![6, 5]), (4, vec![])]);
        assert!(poll.asks(5) && !poll.asks(7));
        let prize = poll.prize_after(2).map(|finish| finish.questions);
        assert_eq!((prize, poll.prize_after(4)), (Some(vec![2, 4]), None));
    }

    #[test]
    fn choices_that_cannot_be_read_are_none() {
        let read = |text| choices(text).map(|all| all.len());
        assert_eq!(read("a:b;c:d:e;;"), Some(2));
        assert_eq!(read(":b"), Some(1));
        assert_eq!(read(";"), Some(0));
        for text in ["", "a", "a:", "a:b;;c:d", ":"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn an_answer_is_as_long_as_the_database_takes() {
        let reply = |parts: &[String]| Reply::new(1, 2, parts.to_vec());
        assert_eq!(reply(&[]), None);
        assert_eq!(reply(&["a".repeat(256)]), None);
        assert_eq!(reply(&vec!["a".repeat(255); 9]), None);
        let text = |parts: &[String]| reply(parts).map(|reply| reply.text());
        assert_eq!(
            text(&["a".to_owned(), "b".to_owned()]),
            Some("a:b".to_owned())
        );
        let long = format!("{}😀", "a".repeat(252));
        let cut = format!("{}?", "a:".to_owned() + &long[..252]);
        assert_eq!(text(&["a".to_owned(), long]), Some(cut));
    }
}
