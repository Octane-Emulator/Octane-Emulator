//! The boards for the best scores: what a round comes to on them, and what wired writes there itself.
//!
//! Every board in the room has everything that is scored there. What it shows is worked out anew whenever something is
//! written on it, and when a day begins where the hotel is.

use std::sync::Arc;

use super::{Room, Sport};
use crate::furniture::highscore::{HighScores, Mark, Marking, Span};
use crate::furniture::{Item, ItemId, Nature};
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::{Cause, Event, Who};

impl<C> Room<C> {
    fn boards(&self) -> Vec<ItemId> {
        self.pieces(|nature| nature == Nature::HighScores)
    }

    fn enter_marking(&self, id: ItemId, marking: Marking) {
        self.ledger.enter(Entry::HighScores(id, marking));
    }

    /// Writes something on a board, and works out what it shows.
    fn write_on(&mut self, id: ItemId, write: impl FnOnce(&mut HighScores) -> Vec<Marking>) {
        let now = i64::from(self.wired.seconds());
        let Some(board) = self.ground.arrangement.scores_mut(id) else {
            return;
        };
        let mut markings = write(board);
        markings.extend(board.draw(now, &self.settings.zone));
        for marking in markings {
            self.enter_marking(id, marking);
        }
    }

    /// Writes on every board what the teams of a game have come to in the round that ends: of those with anybody left in
    /// them, whoever has scored, or how long it was.
    pub(super) fn file_round(&mut self, sport: Sport) {
        let boards = self.boards();
        if boards.is_empty() {
            return;
        }
        let game = self.games.of(sport);
        let (at, lasted) = (game.ended(), game.lasted());
        let winners = game.winners();
        let teams = game.teams.iter();
        let teams = teams.filter(|(_, team)| !team.members.is_empty());
        let marks = teams.map(|(colour, team)| Mark {
            users: team.members.iter().map(|player| player.user).collect(),
            score: team.total(),
            has_won: winners.contains(colour),
            at,
        });
        let marks: Vec<Mark> = marks.collect();
        let users = marks.iter().flat_map(|mark| &mark.users).copied();
        let names = self.names_of(users.collect());
        for id in boards {
            self.write_on(id, |board| {
                board.name(&names);
                let is_of_time = board.sort.measure.is_of_time();
                let marks = marks.iter().cloned();
                let marks = marks.filter(|mark| is_of_time || mark.has_won || mark.score > 0);
                let marks = marks.map(|mark| Mark {
                    score: if is_of_time { lasted } else { mark.score },
                    ..mark
                });
                marks.map(|mark| board.add(mark)).collect()
            });
        }
    }

    fn names_of(&self, users: Vec<i32>) -> Vec<(i32, Arc<str>)> {
        let name = |user: i32| {
            let visitor = self.visitors.iter().find(|v| v.profile.id == user)?;
            Some((user, visitor.profile.name.as_str().into()))
        };
        users.into_iter().filter_map(name).collect()
    }

    /// Gets a board ready that is about to be put on the floor.
    pub(super) fn draw_board(&self, item: &mut Item) {
        let now = i64::from(self.wired.seconds());
        if let Some(board) = &mut item.scores {
            let dropped = Arc::make_mut(board).draw(now, &self.settings.zone);
            if let Some(marking) = dropped {
                self.enter_marking(item.id, marking);
            }
        }
    }

    /// The best score somebody has on some boards, which is nothing at least. What is no board here has none.
    pub(in crate::room) fn best_score_on(&self, boards: &[ItemId], user: i32) -> i32 {
        let boards = boards.iter().filter_map(|&id| {
            let board = self.ground.arrangement.floor_item(id)?;
            board.item.scores.as_ref()
        });
        boards.map(|board| board.best_of(user)).max().unwrap_or(0)
    }
}

impl<C: Client> Room<C> {
    pub(super) fn show_boards(&mut self) {
        for id in self.boards() {
            self.show_anew(id);
        }
    }

    /// Has the boards show what counts today, if a day has begun since they last did. They do before anybody sees them.
    pub(in crate::room) fn turn_boards_over(&mut self) {
        let now = i64::from(self.wired.seconds());
        if now < self.games.boards_hold_until {
            return;
        }
        let today = Span::Day.around(now, &self.settings.zone);
        self.games.boards_hold_until = today.map_or(i64::MAX, |today| today.end);
        for id in self.boards() {
            self.write_on(id, |_| Vec::new());
            self.show_anew(id);
        }
    }

    /// Somebody with rights uses a board, which shows what is on it or does not any more. Wired hears of that as of a
    /// state that somebody chose, and not as of one that has changed.
    pub(in crate::room) fn use_high_scores(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        if let Some(state) = item.and_then(|item| item.state.parse::<i32>().ok()) {
            let state = state.wrapping_sub(1).wrapping_abs().to_string();
            self.ground.arrangement.set_state(id, state);
            self.save(id);
            self.show_anew(id);
        }
        self.happen(Event::new(Cause::Toggled, Some(Who::Visitor(visit))).with(id));
    }

    /// Wired gives people points on every board, as one team.
    pub(in crate::room) fn raise_high_scores(&mut self, people: &[VisitId], points: i32) {
        let users = people.iter().filter_map(|&visit| self.visitor(visit));
        let users: Vec<i32> = users.map(|visitor| visitor.profile.id).collect();
        if users.is_empty() || points <= 0 {
            return;
        }
        let names = self.names_of(users.clone());
        let at = self.wired.seconds();
        for id in self.boards() {
            self.write_on(id, |board| {
                board.name(&names);
                vec![board.raise(users.clone(), points, at)]
            });
            self.show_anew(id);
        }
    }

    /// Wired wipes every board.
    pub(in crate::room) fn wipe_high_scores(&mut self) {
        for id in self.boards() {
            self.write_on(id, |board| vec![board.wipe()]);
            self.show_anew(id);
        }
    }
}
