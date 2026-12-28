//! What is on the forms of boxes about games.

use super::Sheet;
use crate::furniture::wired::game::{ClockCheck, Contest, GameCheck, Play, Standing};
use crate::furniture::wired::setup::Quantifier;

impl Sheet {
    pub(super) fn of_play(play: &Play) -> Self {
        match play {
            Play::Enlist(enlisting) => Self::default().about(enlisting.users).and(&[
                enlisting.side.number(),
                enlisting.sport.number(),
                enlisting.choice.number(),
            ]),
            Play::Discharge { users, .. } => Self::default().about(*users),
            Play::Reward { reward, users, .. } => Self::default()
                .about(*users)
                .and(&[reward.sum(), reward.times.into()]),
            Play::RewardTeam { reward, side } => {
                Self::default().and(&[reward.sum(), reward.times.into(), side.number()])
            }
            Play::OrderClock { picks, order } => Self::with(picks).and(&[order.number()]),
            Play::ShiftClock { picks, shift, by } => {
                let [seconds, minutes, half] = by.numbers();
                Self::with(picks).and(&[seconds, minutes, half, shift.number()])
            }
            Play::RaiseHighScores { points, users } => Self {
                text: points.to_string(),
                ..Self::default().about(*users)
            },
            Play::WipeHighScores => Self::default(),
        }
    }

    pub(super) fn of_game_check(check: &GameCheck) -> Self {
        match check {
            GameCheck::Plays {
                side,
                users,
                quantifier,
                says_who,
            } => Self::default()
                .about(*users)
                .for_all(if *says_who {
                    *quantifier
                } else {
                    Quantifier::All
                })
                .and(&[side.number()]),
            GameCheck::Contest(contest) => Self::of_contest(contest),
            GameCheck::BanzaiRuns => Self::default(),
            GameCheck::Clocks(check) => Self::of_clocks(check),
            GameCheck::HighScore(check) => Self {
                picks: check.boards.clone(),
                ..Self::default().about(check.users)
            }
            .for_all(check.quantifier)
            .and(&[check.points, check.order.on_the_wire()]),
        }
    }

    fn of_contest(contest: &Contest) -> Self {
        let side = contest.side.number();
        let users = contest.users.number();
        let sheet = Self::default().about(contest.users);
        let sheet = match contest.is {
            Standing::Score { comparison, points } => {
                sheet.and(&[side, points, comparison.number(), users])
            }
            // The form counts from zero.
            Standing::Place(place) => sheet.and(&[side, i32::from(place) - 1, users]),
        };
        sheet.for_all(contest.quantifier)
    }

    fn of_clocks(check: &ClockCheck) -> Self {
        let [seconds, minutes, half] = check.with.numbers();
        Self::with(&check.picks).for_all(check.quantifier).and(&[
            seconds,
            minutes,
            half,
            check.comparison.number(),
        ])
    }
}
