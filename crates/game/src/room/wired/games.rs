//! What boxes do in the games of a room, and what they ask about them.

use super::event::Who;
use super::memory::Receiver;
use super::stack::Scene;
use crate::furniture::wired::{
    Choice, ClockCheck, Contest, Enlisting, GameCheck, HighScoreCheck, Play, Reward, Side, Sport,
    Standing, UserSource,
};
use crate::furniture::{ItemId, TeamColour};
use crate::room::Room;
use crate::room::games::{Joining, Rating};
use crate::room::visitor::Client;

impl<C: Client> Room<C> {
    /// Does what an effect does with teams, scores and clocks.
    pub(super) fn play_along(&mut self, scene: &Scene, id: ItemId, play: &Play) {
        match play {
            Play::Enlist(enlisting) => self.enlist_by_wired(scene, *enlisting),
            Play::Discharge {
                users,
                is_for_all: false,
            } => {
                for visit in self.visitors_for(*users, scene) {
                    self.take_out_of_team(visit);
                }
            }
            Play::Discharge { users, .. } => {
                let people = match users {
                    // Whoever set it off stands for everybody.
                    UserSource::Trigger => self.visitors.iter().map(|v| v.visit).collect(),
                    _ => self.visitors_for(*users, scene),
                };
                for visit in people {
                    self.stop_playing(visit);
                }
            }
            Play::Reward { reward, users, .. } => self.give_rewards(scene, id, *reward, *users),
            Play::RewardTeam { reward, side } => {
                if let Some(colour) = side.colour() {
                    self.reward_team(id, *reward, colour);
                }
            }
            Play::OrderClock { picks, order } => {
                for clock in self.furniture_for(picks, scene) {
                    self.order_clock(clock, *order, scene.event.who);
                }
            }
            Play::ShiftClock { picks, shift, by } => {
                for clock in self.furniture_for(picks, scene) {
                    self.shift_clock(clock, *shift, by.in_halves());
                }
            }
            Play::RaiseHighScores { points, users } => {
                let people = self.visitors_for(*users, scene);
                self.raise_high_scores(&people, *points);
            }
            Play::WipeHighScores => self.wipe_high_scores(),
        }
    }

    fn enlist_by_wired(&mut self, scene: &Scene, enlisting: Enlisting) {
        let how = match (enlisting.choice, enlisting.side.colour()) {
            (Choice::Smallest, _) => Joining::Smallest,
            (Choice::Random, _) => Joining::Random,
            (Choice::Chosen, Some(colour)) => Joining::Chosen(colour),
            (Choice::Chosen, None) => return,
        };
        for visit in self.visitors_for(enlisting.users, scene) {
            self.put_in_team(visit, enlisting.sport, how);
        }
    }

    /// Gives people points in the game each of them plays, while a round of it goes on.
    fn give_rewards(&mut self, scene: &Scene, id: ItemId, reward: Reward, users: UserSource) {
        for visit in self.visitors_for(users, scene) {
            let user = self.visitor(visit).map(|visitor| visitor.profile.id);
            let (Some(user), Some(round)) = (user, self.round_of(visit)) else {
                continue;
            };
            if self.may_give(id, Receiver::User(user), round, reward) {
                self.gift_points(visit, reward.sum());
            }
        }
    }

    /// Gives a team points in every game of which a round goes on, if there is such a team.
    fn reward_team(&mut self, id: ItemId, reward: Reward, colour: TeamColour) {
        let rounds: Vec<_> = self.rounds().collect();
        for round in rounds {
            let (sport, _) = round;
            if self.has_team(sport, colour)
                && self.may_give(id, Receiver::Team(colour), round, reward)
            {
                self.gift_team_points(sport, colour, reward.sum());
            }
        }
    }

    fn may_give(&mut self, id: ItemId, to: Receiver, round: (Sport, i32), reward: Reward) -> bool {
        let memory = self.wired.memory(id);
        memory.is_none_or(|memory| memory.may_give(to, round, reward.times))
    }

    /// Whether something is so of the games of the room.
    pub(super) fn is_so_of_games(&self, check: &GameCheck, scene: &Scene) -> bool {
        match check {
            GameCheck::Plays {
                side,
                users,
                quantifier,
                ..
            } => {
                let people = self.people_for(*users, scene);
                quantifier.holds(people, |who| self.plays_for(who, *side))
            }
            GameCheck::Contest(contest) => self.does_as_well(contest, scene),
            GameCheck::BanzaiRuns => self.is_banzai_on(),
            GameCheck::Clocks(check) => self.shows_time(check, scene),
            GameCheck::HighScore(check) => self.have_scored(check, scene, true),
        }
    }

    /// Whether the best that people have scored on some boards is as a condition wants it, or is not, for each of them, if
    /// it wants that. Neither is so without a board, nor of a bot or a pet.
    pub(super) fn have_scored(&self, check: &HighScoreCheck, scene: &Scene, wants: bool) -> bool {
        let people = self.people_for(check.users, scene);
        !check.boards.is_empty()
            && check.quantifier.holds(people, |who| {
                let Who::Visitor(visit) = who else {
                    return false;
                };
                let user = self.visitor(visit).map(|visitor| visitor.profile.id);
                user.is_some_and(|user| {
                    let best = self.best_score_on(&check.boards, user);
                    check.order.holds(best.into(), check.points.into()) == wants
                })
            })
    }

    /// Whether somebody is in a team, or in any if none is said.
    fn plays_for(&self, who: Who, side: Side) -> bool {
        let Who::Visitor(visit) = who else {
            return false;
        };
        let plays_for = self.side_of(visit);
        plays_for.is_some() && (side == Side::NONE || plays_for == side.colour())
    }

    /// Whether a team does as a condition wants it to, or the teams of people do.
    fn does_as_well(&self, contest: &Contest, scene: &Scene) -> bool {
        let does = |rating: Rating| match contest.is {
            Standing::Score { comparison, points } => comparison.is_met(rating.total.cmp(&points)),
            Standing::Place(place) => rating.place == Some(place),
        };
        if let Some(colour) = contest.side.colour() {
            let sport = self.contest();
            return sport.is_some_and(|sport| does(self.rating(sport, colour)));
        }
        // A place is only asked of the team of whoever set the trigger off, in which the others have to be.
        let theirs = match scene.event.who {
            Some(Who::Visitor(visit)) => self.contest_of(visit),
            _ => None,
        };
        let is_so = |who: Who| {
            let Who::Visitor(visit) = who else {
                return false;
            };
            self.contest_of(visit).is_some_and(|plays| {
                let is_theirs = theirs == Some(plays);
                let (sport, colour) = plays;
                (is_theirs || matches!(contest.is, Standing::Score { .. }))
                    && does(self.rating(sport, colour))
            })
        };
        let people = self.people_for(contest.users, scene);
        contest.quantifier.holds(people, is_so)
    }

    /// Whether the time on clocks is as a condition wants it. Only those that count up have one: any other furniture is
    /// left out if one of them is enough, and is in the way if all of them have to be right.
    fn shows_time(&self, check: &ClockCheck, scene: &Scene) -> bool {
        let clocks = self.furniture_for(&check.picks, scene);
        let with = check.with.in_halves();
        check.quantifier.holds(clocks, |id| {
            let shown = self.halves_counted(id);
            shown.is_some_and(|shown| check.comparison.is_met(shown.cmp(&with)))
        })
    }
}
