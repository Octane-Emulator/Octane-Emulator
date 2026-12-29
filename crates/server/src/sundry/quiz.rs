//! The two quizzes: how people treat each other here, and how they stay safe.

use std::collections::HashMap;

/// How many questions somebody is asked.
const QUESTIONS: usize = 5;
/// How long it takes until somebody can try the first again, in milliseconds.
const PAUSE: i64 = 2 * 60 * 60 * 1000;

/// A quiz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quiz {
    /// How people treat each other here.
    Manners,
    /// How they stay safe.
    Safety,
}

impl Quiz {
    /// The quiz of this name.
    #[must_use]
    pub fn called(name: &str) -> Option<Self> {
        match name {
            "HabboWay1" => Some(Self::Manners),
            "SafetyQuiz1" => Some(Self::Safety),
            _ => None,
        }
    }

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Manners => "HabboWay1",
            Self::Safety => "SafetyQuiz1",
        }
    }

    /// The achievement for whoever knows everything.
    #[must_use]
    pub const fn achievement(self) -> &'static str {
        match self {
            Self::Manners => "HabboWayGraduate",
            Self::Safety => "SafetyQuizGraduate",
        }
    }

    /// Which answer is right, for each question.
    const fn answers(self) -> &'static [i32] {
        match self {
            Self::Manners => &[2, 1, 2, 0, 1, 3, 1, 3, 0, 0],
            Self::Safety => &[1, 1, 1, 1, 1, 0, 1, 1, 2, 2, 0, 0, 0],
        }
    }

    /// Which of these questions are answered wrong. One without an answer is.
    #[must_use]
    pub fn wrong(self, questions: &[i32], answers: &[i32]) -> Vec<i32> {
        let mut given = answers.iter();
        let mut wrong = questions.to_vec();
        wrong.retain(|&question| {
            let place = usize::try_from(question).ok();
            let right = place.and_then(|place| self.answers().get(place));
            given.next().copied().unwrap_or(-1) != right.copied().unwrap_or(-1)
        });
        wrong
    }
}

/// Who is asked what, and who has to wait.
#[derive(Debug, Default)]
pub struct Quizzes {
    asked: HashMap<(i32, Quiz), Vec<i32>>,
    waits_until: HashMap<(i32, Quiz), i64>,
}

impl Quizzes {
    /// Begins a quiz for somebody, whose questions `luck` picks. There are none for whoever has to wait.
    pub fn begin(
        &mut self,
        user: i32,
        quiz: Quiz,
        now: i64,
        mut luck: impl FnMut(i32) -> i32,
    ) -> Vec<i32> {
        if self
            .waits_until
            .get(&(user, quiz))
            .is_some_and(|&until| until > now)
        {
            return Vec::new();
        }
        self.waits_until.remove(&(user, quiz));
        let mut left: Vec<i32> = (0..).take(quiz.answers().len()).collect();
        let mut questions = Vec::new();
        while questions.len() < QUESTIONS && !left.is_empty() {
            let count = i32::try_from(left.len()).unwrap_or(i32::MAX);
            let place = usize::try_from(luck(count)).unwrap_or(0);
            questions.push(left.remove(place.min(left.len().saturating_sub(1))));
        }
        self.asked.insert((user, quiz), questions.clone());
        questions
    }

    /// Somebody answers what they were asked. Says which of it is wrong, or `None` when they were asked nothing.
    pub fn end(&mut self, user: i32, quiz: Quiz, answers: &[i32], now: i64) -> Option<Vec<i32>> {
        let questions = self.asked.remove(&(user, quiz))?;
        if quiz == Quiz::Manners {
            let until = now.saturating_add(PAUSE);
            self.waits_until.insert((user, quiz), until);
        }
        Some(quiz.wrong(&questions, answers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_has_tried_waits_two_hours() {
        let mut quizzes = Quizzes::default();
        let last = |count: i32| count - 1;
        assert_eq!(quizzes.end(1, Quiz::Manners, &[], 0), None);
        assert_eq!(quizzes.begin(1, Quiz::Manners, 0, last), [9, 8, 7, 6, 5]);
        let answers = [0, 0, 3, 0];
        assert_eq!(quizzes.end(1, Quiz::Manners, &answers, 0), Some(vec![6, 5]));
        assert_eq!(quizzes.begin(1, Quiz::Manners, PAUSE - 1, last).len(), 0);
        assert_eq!(quizzes.begin(1, Quiz::Manners, PAUSE, last).len(), 5);
        assert_eq!(quizzes.begin(1, Quiz::Safety, 0, |_| 0), [0, 1, 2, 3, 4]);
        assert_eq!(quizzes.end(1, Quiz::Safety, &[1; 5], 0), Some(vec![]));
        assert_eq!(quizzes.begin(1, Quiz::Safety, 0, |_| 0).len(), 5);
    }
}
