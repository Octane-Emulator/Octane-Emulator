//! Freeze: teams throw snowballs at each other across a field of blocks.
//!
//! A snowball lies on its tile for two seconds and then bursts to the sides. It breaks blocks, in which there may be
//! something that helps, and freezes whoever it hits. Somebody who has been hit three times is out, and is taken to an
//! exit. The round is over when the clock is through.
//!
//! The state of a tile with a snowball on it is a thousand for each square that it reaches. Where one bursts it is `11`, how far
//! from the middle that is, and `00`. The state of a broken block is a thousand for what is in it, ten thousand more once
//! somebody has that, and how many thousandths of a second it takes to break.

use std::collections::BTreeMap;

use super::banzai::WAVE;
use super::fighter::{Blast, Fighter};
use super::side::{Match, Phase};
use super::{Sport, Task};
use crate::floor::{Direction, Position};
use crate::furniture::{Freeze, Goods, ItemId, Nature, TeamColour};
use crate::room::feat::Step;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Room, packet};

/// How long a snowball lies there, and how long the tiles show that it has burst, in thousandths of a second.
const BURSTS_AFTER: u64 = 2000;
const CLEARS_AFTER: u64 = 1000;

/// The effect of somebody who is out, how long it takes until they are at an exit, and how long they have it then.
const LEAVING: i32 = 4;
const LEAVES_AFTER: u64 = 2000;
const FADES_AFTER: u64 = 1500;

/// How much later a block breaks for each square it is away.
const BREAKS_LATER: u32 = 100;

/// The state of a tile that a snowball bursts on.
const BURST: &str = "11000";
/// The state of whatever is as it was in the beginning.
const WHOLE: &str = "0";

/// What helps somebody who has it.
const HELPS: std::ops::RangeInclusive<i32> = 2..=7;
/// Another life.
const LIFE: i32 = 6;

/// What is settled about Freeze.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreezeRules {
    /// What it is worth to have something that helps.
    pub for_finding: i32,
    /// What a block is worth.
    pub for_block: i32,
    /// What it is worth to hit somebody. Whoever hits their own team loses as much, and so does whoever is out.
    pub for_hit: i32,
    /// In how many blocks of a hundred there is something.
    pub finds_in: i32,
    /// For how many seconds nothing hits somebody who has a shield.
    pub shielded_for: i32,
    /// Whether two shields last twice as long.
    pub shields_add_up: bool,
    /// For how many seconds somebody is frozen.
    pub frozen_for: i32,
    /// How many snowballs they lose. They keep one.
    pub loses_snowballs: i32,
    /// How much less far their snowballs reach.
    pub loses_reach: i32,
    /// How many lives there are to be had.
    pub most_lives: i32,
    /// How many snowballs there are to be had.
    pub most_snowballs: i32,
}

impl Default for FreezeRules {
    /// As the emulator's own database has them.
    fn default() -> Self {
        Self {
            for_finding: 3,
            for_block: 1,
            for_hit: 10,
            finds_in: 33,
            shielded_for: 10,
            shields_add_up: true,
            frozen_for: 5,
            loses_snowballs: 5,
            loses_reach: 3,
            most_lives: 3,
            most_snowballs: 5,
        }
    }
}

/// The game, and how its round goes.
#[derive(Debug, Default)]
pub(super) struct FreezeGame {
    pub(super) game: Match,
    /// Which round it is.
    round: u32,
    /// What those have who play.
    pub(super) fighters: BTreeMap<VisitId, Fighter>,
}

/// A snowball that lies on a tile.
#[derive(Debug, Clone, Copy)]
pub(in crate::room) struct Snowball {
    by: VisitId,
    /// The round it was thrown in.
    round: u32,
    at: Position,
    /// How far it reaches.
    reach: u32,
}

/// How far a square is from where a snowball bursts.
fn ring(from: Position, to: Position) -> u32 {
    let (across, along) = (from.x.abs_diff(to.x), from.y.abs_diff(to.y));
    u32::from(across.max(along))
}

fn is(piece: Freeze) -> impl Fn(Nature) -> bool {
    move |nature| nature == Nature::Freeze(piece)
}

impl<C: Client> Room<C> {
    /// The team somebody is in who plays, and what they have.
    fn fighter(&self, visit: VisitId) -> Option<(TeamColour, Fighter)> {
        let colour = self.games.freeze.game.team_of(visit)?;
        let fighters = &self.games.freeze.fighters;
        Some((colour, fighters.get(&visit).copied().unwrap_or_default()))
    }

    /// A round begins, unless one goes on.
    pub(super) fn begin_freeze(&mut self) {
        let freeze = &mut self.games.freeze;
        if freeze.game.phase == Phase::Running {
            return;
        }
        let members = freeze.game.teams.values().flat_map(|team| &team.members);
        let members = members.map(|player| (player.visit, Fighter::ready()));
        freeze.fighters = members.collect();
        freeze.game.reset();
        let is_counted = |nature| matches!(nature, Nature::Freeze(Freeze::Counter(_)));
        for piece in self.pieces(|nature| is(Freeze::Block)(nature) || is_counted(nature)) {
            self.put_in(piece, WHOLE);
        }
        if self.games.freeze.game.is_on() {
            return;
        }
        let now = self.time_of_play();
        let freeze = &mut self.games.freeze;
        freeze.round = freeze.round.wrapping_add(1);
        freeze.game.begin(now);
        let round = freeze.round;
        self.bring_back_blobs();
        if !self.pieces(is(Freeze::Exit)).is_empty() {
            for visit in self.idlers_on_the_field() {
                self.send_out(visit);
            }
        }
        self.open_gates(Sport::Freeze);
        self.light_exits("1");
        self.run_freeze(round);
    }

    /// Who is on the field without being in a team.
    fn idlers_on_the_field(&self) -> Vec<VisitId> {
        let is_there = |at| {
            let mut there = self.ground.arrangement.at(at);
            there.any(|item| is(Freeze::Tile)(item.item.definition.kind.nature))
        };
        let visitors = self.visitors.iter().filter(|visitor| {
            self.fighter(visitor.visit).is_none() && is_there(visitor.unit.position())
        });
        visitors.map(|visitor| visitor.visit).collect()
    }

    fn light_exits(&mut self, state: &str) {
        for exit in self.pieces(is(Freeze::Exit)) {
            self.put_in(exit, state);
        }
    }

    /// A second goes by in the round.
    pub(super) fn run_freeze(&mut self, round: u32) {
        let freeze = &self.games.freeze;
        if freeze.round != round || !freeze.game.is_on() {
            return;
        }
        self.timetable.plan(1000, Task::Freeze(round));
        if freeze.game.phase == Phase::Paused {
            return;
        }
        let teams = freeze.game.teams.iter().map(|(&colour, team)| {
            let members = team.members.iter().map(|player| player.visit);
            (colour, members.collect::<Vec<_>>())
        });
        let mut out = Vec::new();
        for (colour, members) in teams.collect::<Vec<_>>() {
            for visit in members {
                if self.pass_second(visit) {
                    out.push(visit);
                }
            }
            self.count_freeze_score(colour);
        }
        for visit in out {
            // They lose once more what it costs to be hit.
            let points = self.settings.freeze.for_hit.saturating_neg();
            self.score_in_freeze(visit, points);
            if self.fighter(visit).is_some() {
                self.discharge(visit, Sport::Freeze);
            }
            self.send_out(visit);
        }
    }

    /// A second goes by for somebody who plays. Says whether they are out.
    fn pass_second(&mut self, visit: VisitId) -> bool {
        let fighters = &mut self.games.freeze.fighters;
        let fighter = fighters.entry(visit).or_default();
        let (may_walk, looks_otherwise) = fighter.pass_second();
        let is_out = fighter.is_out();
        if may_walk {
            self.let_walk(Who::Visitor(visit));
        }
        if looks_otherwise {
            self.show_fighter(visit);
        }
        is_out
    }

    /// Has the counters of a team show what it has scored.
    fn count_freeze_score(&mut self, colour: TeamColour) {
        let (score, _) = self.standing_in(Sport::Freeze, colour);
        for counter in self.pieces(|n| n == Nature::Freeze(Freeze::Counter(colour))) {
            let shown = self.ground.arrangement.item(counter);
            let shown = shown.and_then(|item| item.state.parse::<i32>().ok());
            if shown.unwrap_or_default() != score {
                self.put_in(counter, score.to_string());
            }
        }
    }

    /// Has somebody wear the effect that goes with how they are.
    fn show_fighter(&mut self, visit: VisitId) {
        if let Some((colour, fighter)) = self.fighter(visit) {
            let effect = fighter.effect(colour);
            self.give(Who::Visitor(visit), Goods::Effect, effect, None);
        }
    }

    /// Somebody has to leave the field: they glow, and are at an exit a moment later.
    fn send_out(&mut self, visit: VisitId) {
        self.give(Who::Visitor(visit), Goods::Effect, LEAVING, None);
        self.timetable.plan(LEAVES_AFTER, Task::TakeOut(visit));
    }

    /// Whether somebody plays anything by now who had to leave the field.
    fn plays_again(&self, visit: VisitId) -> bool {
        self.games.played_by(visit).is_some() || self.games.tag.played_by(visit).is_some()
    }

    /// Somebody who has to leave the field gets to any exit, unless they play again.
    pub(super) fn take_off_the_field(&mut self, visit: VisitId) {
        let who = Who::Visitor(visit);
        if self.unit_of(who).is_none() || self.plays_again(visit) {
            return;
        }
        self.let_walk(who);
        let exits = self.pieces(is(Freeze::Exit));
        if let Some(&exit) = self.chance.pick(&exits) {
            self.put_in(exit, "1");
            let exit = self.ground.arrangement.floor_item(exit);
            if let Some((at, top)) = exit.map(|exit| (exit.position, exit.top())) {
                let floor = self.ground.layout.tile(at);
                let floor = floor.map_or(top, |tile| f64::from(tile.model_height()));
                self.bring_somebody_to(who, at, top.max(floor));
            }
        }
        self.timetable.plan(FADES_AFTER, Task::Fade(visit));
    }

    /// Somebody who has left the field glows no more. Whoever plays again looks as their team does by now, and may have been
    /// hit.
    pub(super) fn stop_glowing(&mut self, visit: VisitId) {
        if self.plays_again(visit) {
            return;
        }
        let who = Who::Visitor(visit);
        if let Some(unit) = self.unit_of(who).map(crate::walking::Unit::id)
            && let Some(bearing) = self.bearing_of_mut(who)
        {
            let packet = bearing.wear(unit, 0);
            self.tell(packet);
        }
        self.let_walk(who);
    }

    /// The round is over, and whoever has won is celebrated.
    pub(super) fn end_freeze(&mut self) {
        self.enter_results(Sport::Freeze);
        self.count_round(Sport::Freeze);
        let game = &mut self.games.freeze.game;
        game.end();
        let winners = game.winners();
        let players = game.teams.iter().flat_map(|(colour, team)| {
            let has_won = winners.contains(colour);
            let members = team.members.iter();
            members.map(move |&player| (player, has_won && player.earned() > 0))
        });
        for (player, has_won) in players.collect::<Vec<_>>() {
            let visit = player.visit;
            self.let_walk(Who::Visitor(visit));
            if has_won {
                self.feat(player.user, "FreezeWinner", Step::By(player.earned()));
                if let Some(unit) = self.visitor(visit).map(|v| v.unit.id()) {
                    self.tell(packet::action(unit, WAVE));
                }
            }
            if player.earned() > 0 {
                self.feat(player.user, "FreezePlayer", Step::By(1));
            }
        }
        self.share_among_gates();
        self.open_gates(Sport::Freeze);
        self.light_exits(WHOLE);
    }

    /// Has the gates of each team show how many are in it, a second one only those the first cannot show.
    fn share_among_gates(&mut self) {
        let teams = self.games.freeze.game.teams.iter();
        let mut left: BTreeMap<_, _> = teams
            .map(|(&colour, team)| (colour, team.members.len()))
            .collect();
        for gate in self.pieces(|nature| Sport::Freeze.gate(nature).is_some()) {
            let item = self.ground.arrangement.item(gate);
            let colour = item.and_then(|item| Sport::Freeze.gate(item.definition.kind.nature));
            if let Some(left) = colour.and_then(|colour| left.get_mut(&colour)) {
                let shown = (*left).min(super::teams::SHOWN_AT_MOST);
                *left -= shown;
                self.put_in(gate, shown.to_string());
            }
        }
    }

    /// Somebody clicks a tile they are on, or a block beside them, and throws a snowball there if they can.
    pub(in crate::room) fn throw_at(&mut self, visit: VisitId, id: ItemId) {
        let (Some(piece), Some(visitor)) =
            (self.ground.arrangement.floor_item(id), self.visitor(visit))
        else {
            return;
        };
        let stands = visitor.unit.position();
        let nature = piece.item.definition.kind.nature;
        let at = piece.position;
        let tile = if is(Freeze::Tile)(nature) && stands == at {
            Some(id)
        } else if is(Freeze::Block)(nature) {
            let there = self.ground.arrangement.at(at);
            let tiles = there.filter(|item| is(Freeze::Tile)(item.item.definition.kind.nature));
            let lowest = tiles.min_by(|one, other| one.z.total_cmp(&other.z));
            lowest.map(|tile| tile.item.id)
        } else {
            None
        };
        let Some(tile) = tile else { return };
        let state = self.ground.arrangement.item(tile);
        let is_free = state.is_some_and(|item| matches!(item.state.as_str(), "" | WHOLE));
        let freeze = &mut self.games.freeze;
        let plays = freeze.game.phase == Phase::Running && freeze.game.team_of(visit).is_some();
        if !plays || !is_free || ring(stands, at) > 1 {
            return;
        }
        let round = freeze.round;
        let fighter = freeze.fighters.entry(visit).or_default();
        if !fighter.may_throw() {
            return;
        }
        let reach = u32::try_from(fighter.throw()).unwrap_or_default() + 1;
        let state = (reach * 1000).to_string();
        self.ground.arrangement.set_state(tile, state);
        self.show_anew(tile);
        let snowball = Snowball {
            by: visit,
            round,
            at,
            reach,
        };
        let clear = |state| Task::Clear(vec![tile], state, true);
        self.timetable.plan(BURSTS_AFTER, Task::Burst(snowball));
        self.timetable.plan(BURSTS_AFTER, clear(BURST));
        let whole = BURSTS_AFTER + CLEARS_AFTER;
        self.timetable.plan(whole, clear(WHOLE));
    }

    /// Tiles come to be in a state.
    pub(super) fn clear_tiles(&mut self, tiles: &[ItemId], state: &str, is_short: bool) {
        for &tile in tiles {
            self.ground.arrangement.set_state(tile, state.to_owned());
            if is_short {
                self.show_state(tile);
            } else {
                self.show_anew(tile);
            }
        }
    }

    /// The squares a snowball gets to.
    fn squares_hit(&self, snowball: Snowball, blast: Blast) -> Vec<Position> {
        let mut squares = Vec::new();
        let mut burst = |ways: [Direction; 4]| {
            for way in ways {
                let steps = 0..snowball.reach;
                let step = |step| self.ground.layout.step(snowball.at, way, step);
                squares.extend(steps.filter_map(step));
            }
        };
        let straight = [
            Direction::North,
            Direction::East,
            Direction::South,
            Direction::West,
        ];
        let slanted = [
            Direction::NorthEast,
            Direction::SouthEast,
            Direction::SouthWest,
            Direction::NorthWest,
        ];
        if blast != Blast::Slanted {
            burst(straight);
        }
        if blast != Blast::Straight {
            burst(slanted);
        }
        if blast != Blast::Slanted {
            squares.insert(0, snowball.at);
        }
        squares
    }

    /// A snowball bursts, if whoever threw it still plays and no other round has begun since.
    pub(super) fn burst(&mut self, snowball: Snowball) {
        let rules = self.settings.freeze;
        let freeze = &mut self.games.freeze;
        if freeze.round != snowball.round || freeze.game.team_of(snowball.by).is_none() {
            return;
        }
        let fighter = freeze.fighters.entry(snowball.by).or_default();
        fighter.add_snowball(&rules);
        let blast = fighter.blast;
        // The next goes to the sides again.
        fighter.blast = Blast::Straight;

        let mut tiles = Vec::new();
        for square in self.squares_hit(snowball, blast) {
            let ring = ring(snowball.at, square);
            let mut breaks = true;
            for (id, piece) in self.freeze_pieces_at(square) {
                match piece {
                    Freeze::Tile => {
                        let state = format!("11{}00", ring.min(9));
                        self.ground.arrangement.set_state(id, state);
                        self.show_anew(id);
                        tiles.push(id);
                        self.hit_whoever_is_at(square, snowball.by);
                    }
                    Freeze::Block if breaks => breaks = !self.break_block(id, ring, snowball.by),
                    _ => {}
                }
            }
        }
        let clear = Task::Clear(tiles, WHOLE, false);
        self.timetable.plan(CLEARS_AFTER, clear);
    }

    fn freeze_pieces_at(&self, at: Position) -> Vec<(ItemId, Freeze)> {
        let there = self.ground.arrangement.at(at);
        let pieces = there.filter_map(|item| match item.item.definition.kind.nature {
            Nature::Freeze(piece) => Some((item.item.id, piece)),
            _ => None,
        });
        pieces.collect()
    }

    /// Everybody on a square who plays is hit, but for those who are frozen or have a shield.
    fn hit_whoever_is_at(&mut self, square: Position, by: VisitId) {
        let there = self.visitors.iter();
        let there = there.filter(|visitor| visitor.unit.position() == square);
        for visit in there.map(|visitor| visitor.visit).collect::<Vec<_>>() {
            let Some((colour, fighter)) = self.fighter(visit) else {
                continue;
            };
            let game = &self.games.freeze.game;
            // One that bursts after the round is over hits nobody.
            if game.phase != Phase::Running || !fighter.may_be_hit() {
                continue;
            }
            let rules = self.settings.freeze;
            let is_own = game.team_of(by) == Some(colour);
            self.score_in_freeze(
                by,
                if is_own {
                    rules.for_hit.saturating_neg()
                } else {
                    rules.for_hit
                },
            );
            // Wired may have seen to them when it heard of that.
            let Some((_, mut fighter)) = self.fighter(visit) else {
                continue;
            };
            fighter.freeze(&rules);
            self.games.freeze.fighters.insert(visit, fighter);
            self.tell_lives(visit, fighter);
            if let Some(unit) = self.unit_of_mut(Who::Visitor(visit)) {
                unit.allow_walking(false);
            }
            self.show_fighter(visit);
            if visit != by {
                self.feat_of(visit, "EsA", 1);
            }
        }
    }

    /// Somebody has scored, or lost some of it. What they score counts for them at once.
    fn score_in_freeze(&mut self, visit: VisitId, points: i32) {
        self.score(visit, Sport::Freeze, points, false);
        self.feat_of(visit, "FreezePlayer", points);
    }

    fn tell_lives(&mut self, visit: VisitId, fighter: Fighter) {
        if let Some(unit) = self.visitor(visit).map(|visitor| visitor.unit.id()) {
            self.tell(packet::lives(unit, fighter.lives));
        }
    }

    /// Breaks a block, if it is whole, and says whether it was.
    fn break_block(&mut self, block: ItemId, ring: u32, by: VisitId) -> bool {
        let item = self.ground.arrangement.item(block);
        if item.is_none_or(|item| item.state != WHOLE) {
            return false;
        }
        let rules = self.settings.freeze;
        let is_in = i32::try_from(self.chance.below(100)).unwrap_or_default() < rules.finds_in;
        let what = if is_in { self.chance.below(6) + 2 } else { 1 };
        let state = format!("{what}{:03}", ring * BREAKS_LATER);
        self.put_in(block, state);
        self.score_in_freeze(by, rules.for_block);
        true
    }

    /// Somebody has stepped onto a broken block. They have what is in it, if that helps them.
    pub(super) fn take_what_is_in(&mut self, who: Who, block: ItemId) {
        let Who::Visitor(visit) = who else { return };
        let Some((_, fighter)) = self.fighter(visit) else {
            return;
        };
        let state = self.ground.arrangement.item(block);
        let state = state.and_then(|item| item.state.parse::<i32>().ok());
        let what = state.unwrap_or_default().div_euclid(1000);
        let is_running = self.games.freeze.game.phase == Phase::Running;
        if !is_running || !HELPS.contains(&what) || what == LIFE && fighter.needs_no_life() {
            return;
        }
        let state = ((what + 10) * 1000).to_string();
        self.ground.arrangement.set_state(block, state);
        self.show_anew(block);
        let rules = self.settings.freeze;
        self.score_in_freeze(visit, rules.for_finding);
        // Wired may have taken them out when it heard of that.
        let Some((_, mut fighter)) = self.fighter(visit) else {
            return;
        };
        let lives = fighter.lives;
        if what == *HELPS.end() {
            // They only look shielded once something else about them changes.
            self.show_fighter(visit);
        }
        fighter.find(what, &rules);
        self.games.freeze.fighters.insert(visit, fighter);
        if fighter.lives != lives {
            self.tell_lives(visit, fighter);
        }
        self.feat_of(visit, "FreezePowerUp", 1);
    }
}
