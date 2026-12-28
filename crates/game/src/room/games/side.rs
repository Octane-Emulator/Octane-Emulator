//! Teams, what they have scored, and whether a round is going on.

use std::collections::{BTreeMap, BTreeSet};

use crate::furniture::TeamColour;
use crate::room::visitor::VisitId;

/// Somebody in a team.
#[derive(Debug, Clone, Copy)]
pub(super) struct Player {
    pub(super) visit: VisitId,
    pub(super) user: i32,
    pub(super) score: i32,
}

/// A team. It stays when everybody has left it.
#[derive(Debug, Default)]
pub(super) struct Team {
    /// In the order they came to be in it.
    pub(super) members: Vec<Player>,
    /// What it has scored without any of those who are in it: what somebody left it who has gone.
    own: i32,
}

impl Team {
    /// What it has scored in all.
    pub(super) fn total(&self) -> i32 {
        let scores = self.members.iter().map(|player| player.score);
        scores.fold(self.own, i32::saturating_add)
    }

    /// Has it have scored so much in all. Says whether that could be.
    pub(super) fn set_total(&mut self, total: i32) -> bool {
        let more = total.checked_sub(self.total());
        match more.and_then(|more| self.own.checked_add(more)) {
            Some(own) if total >= 0 => {
                self.own = own;
                true
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        self.own = 0;
        for player in &mut self.members {
            player.score = 0;
        }
    }
}

/// How far a round is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Phase {
    /// There is none.
    #[default]
    Idle,
    /// It is going on.
    Running,
    /// It would be, but the clock stands still.
    Paused,
}

/// A game of a room, with its teams.
#[derive(Debug, Default)]
pub(super) struct Match {
    pub(super) phase: Phase,
    /// When the last round began, in seconds since 1970.
    began: i32,
    /// When the last round was over.
    ended: i32,
    /// Those who were in a team when it began, and have been since.
    from_the_start: BTreeSet<i32>,
    pub(super) teams: BTreeMap<TeamColour, Team>,
    /// Whether the room has it: since somebody came through one of its gates, or a clock was started.
    pub(super) is_known: bool,
}

impl Match {
    /// Whether a round is going on, or paused.
    pub(super) const fn is_on(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    pub(super) fn team(&self, colour: TeamColour) -> Option<&Team> {
        self.teams.get(&colour)
    }

    pub(super) fn team_mut(&mut self, colour: TeamColour) -> Option<&mut Team> {
        self.teams.get_mut(&colour)
    }

    pub(super) fn team_of(&self, visit: VisitId) -> Option<TeamColour> {
        let has = |team: &Team| team.members.iter().any(|player| player.visit == visit);
        let mut teams = self.teams.iter();
        teams.find(|(_, team)| has(team)).map(|(&colour, _)| colour)
    }

    pub(super) fn join(&mut self, visit: VisitId, user: i32, colour: TeamColour) {
        self.is_known = true;
        let team = self.teams.entry(colour).or_default();
        team.members.push(Player {
            visit,
            user,
            score: 0,
        });
    }

    /// Somebody leaves their team, if they are in one. While a round goes on it keeps what they have scored. Gives back
    /// who they are if they have played the last round to its end.
    pub(super) fn leave(&mut self, visit: VisitId) -> Option<i32> {
        let is_on = self.is_on();
        for team in self.teams.values_mut() {
            let mut members = team.members.iter();
            if let Some(place) = members.position(|player| player.visit == visit) {
                let left = team.members.remove(place);
                if is_on {
                    team.own = team.own.saturating_add(left.score);
                }
                let was_there = self.from_the_start.remove(&left.user);
                return (was_there && self.ended > self.began).then_some(left.user);
            }
        }
        None
    }

    /// What everybody has scored in all.
    pub(super) fn played_points(&self) -> i32 {
        let players = self.teams.values().flat_map(|team| &team.members);
        players.fold(0, |points, player| points.saturating_add(player.score))
    }

    /// Somebody has scored, or lost some of it. Nobody has less than nothing.
    pub(super) fn score(&mut self, visit: VisitId, points: i32) {
        let players = self.teams.values_mut().flat_map(|team| &mut team.members);
        for player in players.filter(|player| player.visit == visit) {
            player.score = player.score.saturating_add(points).max(0);
        }
    }

    /// A round begins at this time, and everybody has scored nothing yet.
    pub(super) fn begin(&mut self, now: i32) {
        self.phase = Phase::Running;
        self.began = now;
        let players = self.teams.values().flat_map(|team| &team.members);
        self.from_the_start = players.map(|player| player.user).collect();
        self.reset();
    }

    /// The round is over at this time.
    pub(super) const fn end(&mut self, now: i32) {
        self.phase = Phase::Idle;
        self.ended = now;
    }

    /// Everybody has scored nothing.
    pub(super) fn reset(&mut self) {
        self.teams.values_mut().for_each(Team::reset);
    }

    pub(super) const fn pause(&mut self, is_paused: bool) {
        self.phase = match (self.phase, is_paused) {
            (Phase::Running, true) => Phase::Paused,
            (Phase::Paused, false) => Phase::Running,
            (phase, _) => phase,
        };
    }

    /// The teams that have scored most, if any has scored anything.
    pub(super) fn winners(&self) -> Vec<TeamColour> {
        let top = self.teams.values().map(Team::total).max().unwrap_or(0);
        let teams = self.teams.iter();
        let winners = teams.filter(|(_, team)| top > 0 && team.total() == top);
        winners.map(|(&colour, _)| colour).collect()
    }

    /// Who is ahead: the first of the teams that have scored most, be it nothing.
    pub(super) fn leader(&self) -> Option<TeamColour> {
        let teams = self.teams.iter().rev();
        let leader = teams.max_by_key(|(_, team)| team.total());
        leader.map(|(&colour, _)| colour)
    }

    /// What came of the round, to be written down.
    pub(super) fn results(&self, game: &'static str) -> Results {
        let teams = self.teams.iter();
        let scores = teams.flat_map(|(colour, team)| {
            team.members.iter().map(|player| Score {
                user: player.user,
                team: colour.number(),
                score: player.score,
                team_score: team.own,
            })
        });
        Results {
            game,
            began: self.began,
            scores: scores.collect(),
        }
    }
}

/// What came of a round of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Results {
    /// Which game, by the name the emulator writes down.
    pub game: &'static str,
    /// When it began, in seconds since 1970.
    pub began: i32,
    /// What everybody has scored who was in a team at the end.
    pub scores: Vec<Score>,
}

/// What somebody has scored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    /// Who.
    pub user: i32,
    /// The number of their team.
    pub team: i32,
    /// What they have scored.
    pub score: i32,
    /// What their team has without any of those in it: from those who have left.
    pub team_score: i32,
}
