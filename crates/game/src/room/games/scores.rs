//! What people and teams have scored, and what comes of the end of a round.

use super::side::{Phase, Points};
use super::{Room, Sport};
use crate::furniture::TeamColour;
use crate::room::feat::Step;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::{Cause, Event, Who};

/// How a team does among the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room) struct Rating {
    /// What it has scored.
    pub(in crate::room) total: i32,
    /// Its place, of which the first is one. Teams with as much share the better one. It is none for a team nobody has
    /// been in.
    pub(in crate::room) place: Option<u8>,
}

impl<C: Client> Room<C> {
    /// The score of a team, and how many are in it: in the game somebody plays, or else in the one the room has.
    pub(in crate::room) fn standing(
        &self,
        of: Option<VisitId>,
        colour: TeamColour,
    ) -> (i32, usize) {
        let sport = self.games.asked_of(of);
        sport.map_or((0, 0), |sport| self.standing_in(sport, colour))
    }

    pub(super) fn standing_in(&self, sport: Sport, colour: TeamColour) -> (i32, usize) {
        let team = self.games.of(sport).team(colour);
        team.map_or((0, 0), |team| (team.total(), team.members.len()))
    }

    /// Has a team have this score, whatever its members have scored. Says whether it could be done: not for a team
    /// nobody has been in, nor for less than nothing.
    pub(in crate::room) fn set_team_total(
        &mut self,
        of: Option<VisitId>,
        colour: TeamColour,
        total: i32,
    ) -> bool {
        let Some(sport) = self.games.asked_of(of) else {
            return false;
        };
        let team = self.games.of_mut(sport).team_mut(colour);
        team.is_some_and(|team| team.set_total(total))
    }

    /// The contest that conditions ask about: Battle Banzai or Freeze, if a round of it goes on. They know nothing of the
    /// game that wired has of its own.
    pub(in crate::room) fn contest(&self) -> Option<Sport> {
        let mut contests = [Sport::Banzai, Sport::Freeze].into_iter();
        contests.find(|&sport| self.games.of(sport).is_on())
    }

    /// The one somebody is in, and their team in it.
    pub(in crate::room) fn contest_of(&self, visit: VisitId) -> Option<(Sport, TeamColour)> {
        let plays = self.games.played_by(visit);
        plays.filter(|&(sport, _)| sport != Sport::Wired && self.games.of(sport).is_on())
    }

    /// How a team does in a game.
    pub(in crate::room) fn rating(&self, sport: Sport, colour: TeamColour) -> Rating {
        let game = self.games.of(sport);
        let Some(team) = game.team(colour) else {
            return Rating {
                total: 0,
                place: None,
            };
        };
        let total = team.total();
        let better = game.teams.values().filter(|other| other.total() > total);
        Rating {
            total,
            place: u8::try_from(better.count() + 1).ok(),
        }
    }

    /// What somebody has scored themselves who is in a team, or plays tag. In that only wired gives points.
    pub(in crate::room) fn score_of(&self, visit: VisitId) -> Option<i32> {
        let mut sports = Sport::ALL.into_iter();
        let score = sports.find_map(|sport| self.games.of(sport).score_of(visit));
        score.or_else(|| self.games.tag.score_of(visit))
    }

    /// The round that goes on of the game somebody plays, by when it began. One that stands still is none.
    pub(in crate::room) fn round_of(&self, visit: VisitId) -> Option<(Sport, i32)> {
        let (sport, _) = self.games.played_by(visit)?;
        let mut rounds = self.rounds();
        rounds.find(|&(other, _)| other == sport)
    }

    /// The game somebody plays, and when its round began, be it over by now.
    pub(in crate::room) fn last_round_of(&self, visit: VisitId) -> Option<(Sport, i32)> {
        let (sport, _) = self.games.played_by(visit)?;
        Some((sport, self.games.of(sport).began()))
    }

    /// Whether a round of Battle Banzai goes on that does not stand still.
    pub(in crate::room) fn is_banzai_on(&self) -> bool {
        self.games.banzai.game.phase == Phase::Running
    }

    /// All the rounds that go on, by when they began.
    pub(in crate::room) fn rounds(&self) -> impl Iterator<Item = (Sport, i32)> {
        let games = Sport::ALL.map(|sport| (sport, self.games.of(sport)));
        let run = games.into_iter();
        run.filter(|(_, game)| game.phase == Phase::Running)
            .map(|(sport, game)| (sport, game.began()))
    }

    /// Wired gives somebody points, or takes some, in the game they play. Says whether they play any.
    pub(in crate::room) fn gift_points(&mut self, visit: VisitId, points: i32) -> bool {
        if let Some((sport, _)) = self.games.played_by(visit) {
            self.score(visit, sport, points, true);
            return true;
        }
        let Some(points) = self.games.tag.score(visit, points) else {
            return false;
        };
        self.tell_of_points(visit, points);
        true
    }

    /// Wired has somebody have scored so much themselves, and says whether that could be: not if they play nothing, nor
    /// less than nothing.
    pub(in crate::room) fn set_score(&mut self, visit: VisitId, score: i32) -> bool {
        match self.score_of(visit) {
            Some(before) if score >= 0 => self.gift_points(visit, score.saturating_sub(before)),
            _ => false,
        }
    }

    /// Wired gives a team points of its own, or takes some of those. Nobody hears of that.
    pub(in crate::room) fn gift_team_points(
        &mut self,
        sport: Sport,
        colour: TeamColour,
        points: i32,
    ) {
        if let Some(team) = self.games.of_mut(sport).team_mut(colour) {
            team.add(points);
        }
    }

    /// Whether anybody has been in a team of a game.
    pub(in crate::room) fn has_team(&self, sport: Sport, colour: TeamColour) -> bool {
        self.games.of(sport).team(colour).is_some()
    }

    /// Somebody has scored, or lost some of it. What wired does about it is done before anything else is.
    pub(super) fn score(&mut self, visit: VisitId, sport: Sport, points: i32, is_gift: bool) {
        if let Some(points) = self.games.of_mut(sport).score(visit, points, is_gift) {
            self.tell_of_points(visit, points);
        }
    }

    fn tell_of_points(&mut self, visit: VisitId, points: Points) {
        if points.gained > 0 {
            self.happen_at_once(Event::scored(Who::Visitor(visit), points));
        }
    }

    /// The game of wired is over.
    pub(super) fn end_wired_game(&mut self) {
        self.enter_results(Sport::Wired);
        self.count_round(Sport::Wired);
        self.games.wired.end();
    }

    /// A round has come to its end, though it still counts as going on. The owner of the room gets further by what was
    /// scored in it, and whoever has won by that. Wired hears of everybody who has won, and then of everybody who has
    /// not, unless nobody has scored.
    pub(super) fn count_round(&mut self, sport: Sport) {
        let now = self.time_of_play();
        self.games.of_mut(sport).finish(now);
        let game = self.games.of(sport);
        self.feat_if_here(
            self.settings.owner.id,
            "GameAuthorExperience",
            game.played_points(),
        );
        let winners = game.winners();
        if !winners.is_empty() {
            self.tell_of_results(sport, &winners);
        }
        self.file_round(sport);
        self.show_boards();
        self.put_away_blobs();
    }

    fn tell_of_results(&mut self, sport: Sport, winners: &[TeamColour]) {
        for &colour in winners {
            for (visit, user) in self.members(sport, colour) {
                self.happen_at_once(Event::new(Cause::Won, Some(Who::Visitor(visit))));
                self.feat(user, "GamePlayerExperience", Step::By(1));
            }
        }
        let teams = self.games.of(sport).teams.keys().copied();
        let others: Vec<_> = teams.filter(|colour| !winners.contains(colour)).collect();
        for colour in others {
            for (visit, _) in self.members(sport, colour) {
                self.happen_at_once(Event::new(Cause::Lost, Some(Who::Visitor(visit))));
            }
        }
    }

    fn members(&self, sport: Sport, colour: TeamColour) -> Vec<(VisitId, i32)> {
        let team = self.games.of(sport).team(colour);
        let members = team.into_iter().flat_map(|team| &team.members);
        members.map(|player| (player.visit, player.user)).collect()
    }
}

impl<C> Room<C> {
    /// What time it is for a round that begins or ends, in seconds since 1970. It goes by when clocks were due and not by
    /// how much of a cycle is over, so that a round is as long as its clock says, whatever has started it.
    pub(super) fn time_of_play(&self) -> i32 {
        self.wired.seconds_after(self.timetable.moment())
    }

    /// Has it be written down what came of a round.
    pub(super) fn enter_results(&self, sport: Sport) {
        let results = self.games.of(sport).results(sport.recorded_as());
        if !results.scores.is_empty() {
            self.ledger.enter(Entry::Scored(results));
        }
    }

    /// The same of every round that goes on, as nobody will see the end of it.
    pub(super) fn enter_results_so_far(&mut self) {
        for sport in Sport::ALL {
            if self.games.of(sport).is_on() {
                self.enter_results(sport);
                let now = self.time_of_play();
                self.games.of_mut(sport).finish(now);
                self.file_round(sport);
                self.games.of_mut(sport).end();
            }
        }
    }
}
