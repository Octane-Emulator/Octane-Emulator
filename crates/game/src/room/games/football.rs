//! Football: a ball that people kick, goals, and boards that count what goes into them.
//!
//! Whoever walks to where the ball is kicks it far. Whoever walks through it on their way pushes it along. Whoever
//! steps off it kicks it back behind them, and whoever clicks it from beside it has it go a middling way. A ball goes
//! into a goal from the front only.

use super::ball::Roll;
use crate::floor::{Direction, Position};
use crate::furniture::{FloorItem, Football, ItemId, Nature, TeamColour};
use crate::room::feat::Step;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Room, packet};

/// How many squares a ball goes that is kicked, clicked, or pushed along.
const KICKED: u32 = 6;
const CLICKED: u32 = 4;
const PUSHED: u32 = 1;

/// How long a ball takes for a square, in thousandths of a second, and for each of the first few if it goes far.
const SLOW: u64 = 500;
const FAST: u64 = 125;
const FAST_FOR: u32 = 4;

/// How far a ball gets up, and the least it is stopped by.
const RISES: f64 = 1.65;

/// The most a board counts to.
const COUNTS_TO: i32 = 99;

/// What somebody does who has scored: they wave.
const WAVE: i32 = 1;

/// What the names of goals begin with that keep a ball.
const NET: &str = "fball_goal_";

/// What somebody wants of a board. Anything else puts it back to nothing.
const UP: i32 = 1;
const DOWN: i32 = 2;

const LIES: &str = "0";

/// Whether something that goes this way comes from before a goal that faces this way. `None` if there is no telling.
const fn is_from_the_front(way: u8, goal: u8) -> Option<bool> {
    Some(match goal {
        0 => way > 2 && way < 6,
        2 => way > 4,
        4 => way > 6 || way < 2,
        6 => way > 0 && way < 4,
        _ => return None,
    })
}

fn is_goal(item: &FloorItem) -> Option<TeamColour> {
    match item.item.definition.kind.nature {
        Nature::Football(Football::Goal(colour)) => Some(colour),
        _ => None,
    }
}

impl<C: Client> Room<C> {
    /// How many squares somebody still has ahead of them, and how many they have walked.
    fn strides_of(&self, who: Who) -> Option<(usize, u32)> {
        let unit = self.unit_of(who)?;
        Some((unit.path().count(), unit.steps_walked()))
    }

    /// Somebody has stepped onto a ball.
    pub(super) fn run_into(&mut self, who: Who, id: ItemId) {
        let ball = self.ground.arrangement.floor_item(id);
        let Some((at, unit)) = ball.map(|ball| ball.position).zip(self.unit_of(who)) else {
            return;
        };
        if unit.goal() == at {
            self.kick_ball(who, id);
        } else if self.strides_of(who) != Some((0, 2))
            && let Some(way) = self.way_of(who)
        {
            self.set_rolling(id, (who, way), PUSHED, true);
        }
    }

    /// Somebody kicks a ball the way they face.
    pub(in crate::room) fn kick_ball(&mut self, who: Who, id: ItemId) {
        let is_slow = self
            .ground
            .arrangement
            .item(id)
            .map(|item| item.state == "1");
        let (Some(is_slow), Some(way)) = (is_slow, self.way_of(who)) else {
            return;
        };
        let goes = match self.strides_of(who) {
            Some((0, 2)) if is_slow => 0,
            Some((0, 1)) => KICKED,
            _ => PUSHED,
        };
        self.call_pets_to(id);
        if goes > 0 {
            self.set_rolling(id, (who, way), goes, false);
        }
    }

    /// Somebody has stepped off a ball that was there. It goes back behind them, unless it rolls already.
    pub(super) fn heel(&mut self, who: Who, id: ItemId, from: Position) {
        if self.games.balls.contains_key(&id) {
            return;
        }
        let Some(unit) = self.unit_of(who) else {
            return;
        };
        let ahead = unit.path().next().unwrap_or(unit.goal());
        let is_only_step = unit.path().next().is_none() && unit.steps_walked() <= 1;
        let Some(way) = Direction::towards(from, ahead) else {
            return;
        };
        self.call_pets_to(id);
        let goes = if is_only_step { KICKED } else { PUSHED };
        self.set_rolling(id, (who, way.opposite()), goes, false);
    }

    /// Somebody clicks a ball beside them.
    pub(super) fn tackle(&mut self, who: Who, id: ItemId) {
        if let Some(way) = self.way_of(who) {
            self.set_rolling(id, (who, way), CLICKED, false);
        }
    }

    /// Whether a ball can go from one square to one beside it.
    pub(super) fn may_fly_to(&self, id: ItemId, from: Position, to: Position) -> bool {
        let arrangement = &self.ground.arrangement;
        let Some(ball) = arrangement.floor_item(id) else {
            return false;
        };
        if !self.ground.layout.holds(to) {
            return false;
        }
        let Some(top) = arrangement.top(to, Some(id)) else {
            return true;
        };
        let takes_more = |item: &FloorItem| item.item.definition.allows_stacking;
        if !arrangement.at(to).all(takes_more) {
            return false;
        }
        if top.z + top.item.definition.height - ball.z > RISES {
            return false;
        }
        let way = Direction::towards(from, to).filter(|_| is_goal(top).is_some());
        way.and_then(|way| is_from_the_front(way.rotation(), top.rotation.rotation()))
            .unwrap_or(true)
    }

    /// Whether a ball stops short of a square: somebody there may stop it, and a net keeps it.
    pub(super) fn is_caught(
        &mut self,
        id: ItemId,
        from: Position,
        to: Position,
        roll: Roll,
    ) -> bool {
        let may_be_stopped = self.chance.below(10) >= 3;
        let is_stopped = may_be_stopped && self.visitors.iter().any(|v| v.unit.position() == to);
        let under = self.ground.arrangement.top(from, Some(id));
        let is_in_net = under.is_some_and(|under| under.item.definition.name.starts_with(NET));
        is_stopped || (is_in_net && roll.gone != 1)
    }

    /// A ball is about to be on the next square, which may be in a goal. Gives back how long it takes to the one after.
    pub(super) fn fly_on(&mut self, id: ItemId, from: Position, to: Position, roll: Roll) -> u64 {
        let arrangement = &self.ground.arrangement;
        let was_over = arrangement.top(from, Some(id)).map(|item| item.item.id);
        let goal = arrangement.top(to, Some(id));
        let goal = goal.filter(|goal| Some(goal.item.id) != was_over);
        if let Some(colour) = goal.and_then(is_goal) {
            self.count_goal(roll.by);
            if let Some(unit) = self.unit_of(roll.by).map(crate::walking::Unit::id) {
                self.tell(packet::action(unit, WAVE));
            }
            for board in self.pieces(|n| n == Nature::Football(Football::Board(colour))) {
                self.count_on_board(board, 1);
            }
        }
        // The state is how many squares it still goes, and one.
        let left = (roll.goes + 1).saturating_sub(roll.gone);
        self.put_in(id, left.to_string());
        if roll.goes > FAST_FOR && roll.gone <= FAST_FOR {
            FAST
        } else {
            SLOW
        }
    }

    /// Somebody has scored, which counts for the owner of the room as well.
    fn count_goal(&self, by: Who) {
        let Who::Visitor(visit) = by else { return };
        let owner = self.settings.owner.id;
        self.feat_of(visit, "FootballGoalScored", 1);
        if self.visitor(visit).is_some_and(|by| by.profile.id != owner) {
            self.feat(owner, "FootballGoalScoredInRoom", Step::By(1));
        }
    }

    /// A ball comes to lie still.
    pub(super) fn come_to_lie(&mut self, id: ItemId) {
        self.put_in(id, LIES);
        self.call_pets_to(id);
    }

    /// Has a board count more, or less. It begins again at the end.
    fn count_on_board(&mut self, id: ItemId, more: i32) {
        let score = self.ground.arrangement.item(id);
        let score = score.and_then(|item| item.state.parse::<i32>().ok());
        let score = match score.unwrap_or_default().saturating_add(more) {
            score if score > COUNTS_TO => 0,
            score if score < 0 => COUNTS_TO,
            score => score,
        };
        self.write_on_board(id, score);
    }

    fn write_on_board(&mut self, id: ItemId, score: i32) {
        self.ground.arrangement.set_state(id, score.to_string());
        self.show_anew(id);
        self.save(id);
    }

    /// Somebody clicks a board, and says what it is to do.
    pub(in crate::room) fn use_board(&mut self, visit: VisitId, id: ItemId, what: i32) {
        if self.check_rights(visit).is_err() {
            return;
        }
        match what {
            UP => self.count_on_board(id, 1),
            DOWN => self.count_on_board(id, -1),
            _ => self.write_on_board(id, 0),
        }
        let item = self.ground.arrangement.item(id);
        if item.is_some_and(|item| item.definition.states > 1) {
            self.notice_change(visit, id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_goes_into_a_goal_from_the_front_only() {
        let ways = |goal| {
            let is_in = |way: &u8| is_from_the_front(*way, goal) == Some(true);
            (0..8).filter(is_in).collect::<Vec<_>>()
        };
        assert_eq!(ways(0), [3, 4, 5]);
        assert_eq!(ways(2), [5, 6, 7]);
        assert_eq!(ways(4), [0, 1, 7]);
        assert_eq!(ways(6), [1, 2, 3]);
        assert_eq!(is_from_the_front(0, 1), None);
    }
}
