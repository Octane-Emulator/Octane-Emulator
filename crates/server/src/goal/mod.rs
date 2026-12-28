//! What everybody in the hotel works for together: a goal with levels, of which each does their part, with prizes for those
//! who have done most once it is over; and a badge for everybody once enough people are in at the same time.

pub mod packet;
pub mod records;
mod table;

use crate::house::Settings;

/// Who gives what comes of it.
pub const GIVER: &str = "Community Goal";
/// By which name it is written down that somebody has had the badge for so many being in.
pub const CROWD: &str = "concurrentusers";
/// How many of those who have done most are to be seen.
const MOST_LEADERS: i32 = 10;
/// How many goals that are over somebody hears of at once.
const MOST_PRIZES: i32 = 20;

/// How the hotel has its goals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalCare {
    /// How many have to be in at the same time, or 0 when it does not matter.
    pub crowd: i32,
    /// The badge everybody gets for that.
    pub badge: String,
    /// How many of those who have done most are to be seen.
    pub leaders: i32,
}

impl GoalCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        Self {
            crowd: settings
                .number("hotel.communitygoal.concurrentusers.goal", 0)
                .max(0),
            badge: settings.text(
                "hotel.communitygoal.concurrentusers.badge",
                "ConcurrentUsersReward",
            ),
            leaders: settings
                .number("hotel.communitygoal.halloffame.size", MOST_LEADERS)
                .clamp(1, MOST_LEADERS),
        }
    }
}

impl Default for GoalCare {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

/// What everybody works for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Goal {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub code: String,
    /// How far everybody has come together.
    pub score: i32,
    /// How far it is to each level.
    pub levels: Vec<i32>,
    /// How many get each prize, the best first.
    pub limits: Vec<i32>,
    /// What can be chosen.
    pub options: Vec<i32>,
    /// When it is over, in seconds since 1970, or 0 when it never is.
    pub until: i32,
}

/// The numbers in a text that has them with commas between. What is none is left out.
#[must_use]
pub fn numbers(text: &str) -> Vec<i32> {
    let parts = text.split(',').map(crate::navigator::trim);
    parts.filter_map(|part| part.parse().ok()).collect()
}

impl Goal {
    /// Whether it is over.
    #[must_use]
    pub fn is_over(&self, now: i64) -> bool {
        self.until > 0 && i64::from(self.until) <= now
    }

    /// The highest level everybody has got to.
    #[must_use]
    pub fn level(&self) -> usize {
        let reached = self.levels.iter().filter(|level| self.score >= **level);
        reached.count()
    }

    /// How far it is to the next level, or 0 once there is none.
    #[must_use]
    pub fn left(&self) -> i32 {
        let next = self.levels.get(self.level());
        next.map_or(0, |next| next.wrapping_sub(self.score).max(0))
    }

    /// How far everybody has come from the last level to the next, of a hundred.
    #[must_use]
    pub fn percent(&self) -> i32 {
        let level = self.level();
        let Some(next) = self.levels.get(level) else {
            return 100;
        };
        let last = level.checked_sub(1).and_then(|last| self.levels.get(last));
        let last = last.copied().unwrap_or_default();
        let span = next.wrapping_sub(last);
        if span <= 0 {
            return 100;
        }
        // The emulator counts in whole numbers that begin again below when they are too large.
        let come = self.score.wrapping_sub(last).wrapping_mul(100);
        come.checked_div(span).unwrap_or(100).clamp(0, 100)
    }
}

/// Which prize somebody gets who is this one of all, 1 being the best, or 0 for none.
#[must_use]
pub fn prize_for(rank: i32, limits: &[i32]) -> i32 {
    if rank <= 0 {
        return 0;
    }
    let mut end = 0_i32;
    for (limit, prize) in limits.iter().zip(1..) {
        end = end.wrapping_add((*limit).max(0));
        if rank <= end {
            return prize;
        }
    }
    0
}

/// What somebody has done for a goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Share {
    /// How much.
    pub score: i32,
    /// Which they are by that: 1 has done most. 0 when they have done nothing.
    pub rank: i32,
}

/// What somebody has won with a goal that is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Won {
    /// Which goal.
    pub goal: i32,
    /// What that is called.
    pub code: String,
    /// Which they were.
    pub rank: i32,
    /// What it is: a badge, or the name of furniture.
    pub reward: String,
    /// Whether it is a badge.
    pub is_badge: bool,
    /// What it is called for people.
    pub name: String,
    /// What is written on it, if it is a trophy.
    pub inscription: String,
}

impl Won {
    /// What is written on it for whoever has won it.
    #[must_use]
    pub fn engraving(&self) -> String {
        let rank = self.rank.to_string();
        if self.inscription.trim().is_empty() {
            return format!("{} #%rank%", self.code)
                .replace("%rank%", &rank)
                .replace("{0}", &rank);
        }
        self.inscription
            .replace("%rank%", &rank)
            .replace("{0}", &rank)
    }
}

/// How it stands with everybody being in at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrowdState {
    /// It does not matter.
    Off,
    /// There are not enough yet.
    Waiting,
    /// There are, and somebody can have the badge.
    There,
    /// They have had it.
    Rewarded,
}

#[cfg(test)]
mod tests {
    use super::{Goal, Won, numbers, prize_for};

    fn goal(score: i32) -> Goal {
        Goal {
            score,
            levels: vec![100, 300, 300, 1000],
            until: 50,
            ..Goal::default()
        }
    }

    #[test]
    fn everybody_comes_from_level_to_level() {
        let stand = |score| {
            let goal = goal(score);
            (goal.level(), goal.left(), goal.percent())
        };
        assert_eq!(stand(0), (0, 100, 0));
        assert_eq!(stand(150), (1, 150, 25));
        assert_eq!(stand(300), (3, 700, 0));
        assert_eq!(stand(1000), (4, 0, 100));
        assert_eq!(Goal::default().percent(), 100);
        assert!(goal(0).is_over(50) && !goal(0).is_over(49));
    }

    #[test]
    fn the_best_get_the_first_prize() {
        let limits = numbers("1, 2,x,-5,+3");
        assert_eq!(limits, [1, 2, -5, 3]);
        let prizes: Vec<_> = (0..=7).map(|rank| prize_for(rank, &limits)).collect();
        assert_eq!(prizes, [0, 1, 2, 2, 4, 4, 4, 0]);
    }

    #[test]
    fn a_trophy_says_which_they_were() {
        let mut won = Won {
            goal: 1,
            code: "summer".to_owned(),
            rank: 3,
            reward: String::new(),
            is_badge: false,
            name: String::new(),
            inscription: " ".to_owned(),
        };
        assert_eq!(won.engraving(), "summer #3");
        won.inscription = "%rank% of {0}".to_owned();
        assert_eq!(won.engraving(), "3 of 3");
    }
}
