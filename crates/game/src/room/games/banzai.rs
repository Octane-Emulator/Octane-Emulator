//! Battle Banzai: teams colour the tiles of a field by walking over them.
//!
//! A tile a team has walked over three times is locked, and nobody else can have it. A team that closes in a part of the
//! field with tiles it has locked gets all of that. The round is over when the clock is through or every tile is locked.
//!
//! The state of a tile is three times the number of its team, and up to two more for how often it has been walked over
//! since it was theirs. That of one nobody has is `1` while a round goes on.

use std::collections::{BTreeMap, BTreeSet};

use super::Task;
use super::field::closed_in;
use super::side::{Match, Phase};
use crate::furniture::{Banzai, Item, ItemId, Nature, Stage, TeamColour, packet};
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Room, packet as room_packet};

/// The name the emulator writes scores down under.
const NAME: &str = "polaris.hotel.games.battlebanzai.BattleBanzaiGame";

/// The effect of a team is this and its number.
const EFFECT: i32 = 32;

/// The most that a gate shows to be in a team.
const SHOWN_AT_MOST: usize = 5;

/// How often the tiles of whoever has won go off or on again, and how long it takes until they do.
const FLICKERS: u32 = 10;
const FLICKERS_EVERY: u64 = 500;

/// What somebody does who has won: they wave.
const WAVE: i32 = 1;

/// The state of a tile nobody has while a round goes on, and while none does.
const OPEN: &str = "1";
const DARK: &str = "0";

/// What tiles are worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BanzaiRules {
    /// One nobody has, or another team.
    pub taking: i32,
    /// Walking over one's own again.
    pub filling: i32,
    /// One that is locked, or closed in.
    pub locking: i32,
}

impl Default for BanzaiRules {
    fn default() -> Self {
        Self {
            taking: 0,
            filling: 0,
            locking: 1,
        }
    }
}

/// The game, and how its round goes.
#[derive(Debug, Default)]
pub(super) struct BanzaiGame {
    pub(super) game: Match,
    /// Which round it is.
    round: u32,
    /// The tiles there were when it began.
    tiles: BTreeSet<ItemId>,
    /// Those that are locked, and by whom.
    locked: BTreeMap<TeamColour, BTreeSet<ItemId>>,
    /// How many turns it takes until the spheres light up, and how many of them light up only then.
    lights_in: u32,
    sparks: u32,
}

/// The tiles of whoever has won, which go off and on.
#[derive(Debug)]
pub(in crate::room) struct Flicker {
    round: u32,
    colour: TeamColour,
    tiles: BTreeSet<ItemId>,
    turn: u32,
}

/// The state of a tile a team has locked.
const fn locked_by(colour: TeamColour) -> i32 {
    colour.number() * 3 + 2
}

fn is_tile(nature: Nature) -> bool {
    nature == Nature::Banzai(Banzai::Tile)
}

fn is_sphere(nature: Nature) -> bool {
    nature == Nature::Banzai(Banzai::Sphere)
}

fn is_gate(nature: Nature) -> bool {
    matches!(nature, Nature::Banzai(Banzai::Gate(_)))
}

impl<C: Client> Room<C> {
    pub(super) fn set_up_banzai(&self, item: &mut Item, piece: Banzai) {
        let is_on = self.games.banzai.game.is_on();
        match piece {
            Banzai::Tile if is_on => OPEN.clone_into(&mut item.state),
            Banzai::Gate(_) if !is_on => item.stage = Stage::Open,
            _ => {}
        }
    }

    /// Opens the gates, or bars them, by whether a round goes on.
    pub(in crate::room) fn open_banzai_gates(&mut self) {
        let is_on = self.games.banzai.game.is_on();
        let stage = if is_on { Stage::Untouched } else { Stage::Open };
        let gates = self.pieces(is_gate);
        let mut squares = Vec::new();
        for id in gates {
            self.ground.arrangement.set_stage(id, stage);
            let gate = self.ground.arrangement.floor_item(id);
            squares.extend(gate.map(|gate| gate.position));
        }
        self.tell_heights(&squares);
    }

    fn show_on_spheres(&mut self, state: i32) {
        for sphere in self.pieces(is_sphere) {
            self.put_in(sphere, state.to_string());
        }
    }

    /// Somebody has stepped onto a gate. They are in its team from then on, or in none if they were in one.
    pub(super) fn pass_banzai_gate(&mut self, who: Who, gate: ItemId, colour: TeamColour) {
        if let Who::Visitor(visit) = who {
            if self.games.banzai.game.team_of(visit).is_some() {
                self.discharge(visit);
            } else {
                self.enlist(visit, colour, EFFECT + colour.number());
            }
        }
        self.count_at_gate(gate, colour);
    }

    /// Has a gate show how many are in its team.
    fn count_at_gate(&mut self, gate: ItemId, colour: TeamColour) {
        let (_, members) = self.standing(colour);
        let state = members.min(SHOWN_AT_MOST).to_string();
        self.ground.arrangement.set_state(gate, state);
        self.show_anew(gate);
    }

    /// Has all gates show how many are in their teams.
    pub(super) fn count_banzai_players(&mut self) {
        for gate in self.pieces(is_gate) {
            let item = self.ground.arrangement.item(gate);
            if let Some(Nature::Banzai(Banzai::Gate(colour))) =
                item.map(|item| item.definition.kind.nature)
            {
                self.count_at_gate(gate, colour);
            }
        }
    }

    /// A round begins, unless one goes on.
    pub(super) fn begin_banzai(&mut self) {
        if self.games.banzai.game.is_on() {
            return;
        }
        let tiles = self.pieces(is_tile);
        for &tile in &tiles {
            self.put_in(tile, OPEN);
        }
        for counter in self.pieces(|n| matches!(n, Nature::Banzai(Banzai::Counter(_)))) {
            self.put_in(counter, DARK);
        }
        let now = self.wired.seconds();
        let banzai = &mut self.games.banzai;
        banzai.lights_in = 3;
        banzai.sparks = 2;
        banzai.round = banzai.round.wrapping_add(1);
        banzai.tiles = tiles.into_iter().collect();
        banzai.game.begin(now);
        let round = banzai.round;
        self.show_on_spheres(1);
        self.open_banzai_gates();
        self.timetable.plan(0, Task::Banzai(round));
    }

    /// The spheres light up, and the last of the first two more than the others.
    fn light_spheres(&mut self) {
        for sphere in self.pieces(is_sphere) {
            self.put_in(sphere, "1");
            let sparks = &mut self.games.banzai.sparks;
            let was = *sparks;
            *sparks = was.saturating_sub(1);
            if was == 1 {
                self.put_in(sphere, "2");
            }
        }
    }

    /// The round goes on: the spheres show who is ahead, and it is over once every tile is locked.
    pub(super) fn run_banzai(&mut self, round: u32) {
        let banzai = &mut self.games.banzai;
        if banzai.round != round || !banzai.game.is_on() {
            return;
        }
        if banzai.lights_in > 0 {
            banzai.lights_in -= 1;
            let left = banzai.lights_in;
            if left == 0 {
                self.light_spheres();
            }
            if left > 1 {
                self.timetable.plan(500, Task::Banzai(round));
                return;
            }
        }
        self.timetable.plan(1000, Task::Banzai(round));
        let banzai = &self.games.banzai;
        if banzai.game.phase == Phase::Paused {
            return;
        }
        let locked: usize = banzai.locked.values().map(BTreeSet::len).sum();
        let is_full = !banzai.tiles.is_empty() && locked >= banzai.tiles.len();
        if let Some(leader) = banzai.game.leader() {
            self.show_on_spheres(leader.number() + 2);
        }
        if is_full && self.stop_clocks() {
            self.end_games();
        }
    }

    /// The round is over, and whoever has won is celebrated.
    pub(super) fn end_banzai(&mut self) {
        let banzai = &self.games.banzai;
        let teams = banzai.game.teams.values();
        let is_contest = teams.filter(|team| !team.members.is_empty()).count() != 1;
        let winners = banzai.game.winners();
        for &colour in &winners {
            let members = self.games.banzai.game.team(colour);
            let members = members.map_or(Vec::new(), |team| team.members.clone());
            for player in members.iter().filter(|p| is_contest && p.score > 0) {
                if let Some(unit) = self.visitor(player.visit).map(|v| v.unit.id()) {
                    self.tell(room_packet::action(unit, WAVE));
                }
            }
            if winners.len() == 1 {
                self.show_on_spheres(colour.number() + 6);
            }
            let banzai = &self.games.banzai;
            if let Some(tiles) = banzai.locked.get(&colour) {
                let flicker = Flicker {
                    round: banzai.round,
                    colour,
                    tiles: tiles.clone(),
                    turn: 0,
                };
                self.timetable.plan(0, Task::Flicker(flicker));
            }
        }
        let results = self.games.banzai.game.results(NAME);
        if !results.scores.is_empty() {
            self.ledger.enter(Entry::Scored(results));
        }
    }

    pub(super) fn stop_banzai(&mut self) {
        self.games.banzai.game.phase = Phase::Idle;
        self.open_banzai_gates();
        for tile in self.games.banzai.tiles.clone() {
            let item = self.ground.arrangement.item(tile);
            if item.is_some_and(|item| item.state == OPEN) {
                self.ground.arrangement.set_state(tile, DARK.to_owned());
                self.show_anew(tile);
            }
        }
        self.games.banzai.locked.clear();
    }

    /// The tiles of whoever has won go off, or on again.
    pub(super) fn flicker(&mut self, mut flicker: Flicker) {
        if flicker.round != self.games.banzai.round {
            return;
        }
        let is_off = flicker.turn.is_multiple_of(2);
        let state = if is_off { 0 } else { locked_by(flicker.colour) };
        for &tile in &flicker.tiles {
            self.ground.arrangement.set_state(tile, state.to_string());
        }
        let arrangement = &self.ground.arrangement;
        let tiles = flicker.tiles.iter();
        let tiles: Vec<_> = tiles.filter_map(|&id| arrangement.floor_item(id)).collect();
        self.tell(packet::item_states(&tiles));
        flicker.turn += 1;
        if flicker.turn == FLICKERS {
            self.show_on_spheres(0);
        } else {
            self.timetable.plan(FLICKERS_EVERY, Task::Flicker(flicker));
        }
    }

    /// Somebody has come over a tile, or had a puck do so.
    pub(super) fn colour_tile(&mut self, who: Who, tile: ItemId) {
        let Who::Visitor(visit) = who else { return };
        let banzai = &self.games.banzai;
        let state = self.ground.arrangement.item(tile);
        let state = state.and_then(|item| item.state.parse::<i32>().ok());
        let state = state.unwrap_or_default();
        let is_locked = state % 3 == 2;
        let Some(colour) = banzai.game.team_of(visit).filter(|_| !is_locked) else {
            return;
        };
        if banzai.game.phase != Phase::Running || !banzai.tiles.contains(&tile) {
            return;
        }
        let first = colour.number() * 3;
        let next = if state == first || state == first + 1 {
            state + 1
        } else {
            first
        };
        let is_locked = next == locked_by(colour);
        let rules = self.settings.banzai;
        self.score_in_banzai(
            visit,
            match next {
                _ if is_locked => rules.locking,
                _ if next == first => rules.taking,
                _ => rules.filling,
            },
        );
        self.count_score(colour);
        self.ground.arrangement.set_state(tile, next.to_string());
        self.show_anew(tile);
        if is_locked {
            self.lock_tile(colour, tile);
            self.close_in(visit, colour, tile);
        }
    }

    fn score_in_banzai(&mut self, visit: VisitId, points: i32) {
        self.games.banzai.game.score(visit, points);
    }

    fn lock_tile(&mut self, colour: TeamColour, tile: ItemId) {
        let locked = self.games.banzai.locked.entry(colour).or_default();
        locked.insert(tile);
    }

    /// Locks what a team has closed in by locking a tile.
    fn close_in(&mut self, visit: VisitId, colour: TeamColour, tile: ItemId) {
        let arrangement = &self.ground.arrangement;
        let square = |id: &ItemId| {
            let at = arrangement.floor_item(*id)?.position;
            Some((i32::from(at.x), i32::from(at.y)))
        };
        let banzai = &self.games.banzai;
        let Some(at) = square(&tile) else { return };
        let field = banzai.tiles.iter();
        let field: BTreeMap<_, ItemId> = field.filter_map(|id| Some((square(id)?, *id))).collect();
        let (own, others): (Vec<_>, Vec<_>) = banzai
            .locked
            .iter()
            .flat_map(|(&by, tiles)| tiles.iter().map(move |id| (by, id)))
            .partition(|&(by, _)| by == colour);
        let squares = |tiles: &[(TeamColour, &ItemId)]| {
            let tiles = tiles.iter().filter_map(|(_, id)| square(id));
            tiles.collect::<BTreeSet<_>>()
        };
        let (own, others) = (squares(&own), squares(&others));
        let is_field = field.keys().copied().collect();
        let within = closed_in(at, &is_field, &own, &others);
        let within: Vec<ItemId> = within
            .iter()
            .filter_map(|at| field.get(at).copied())
            .collect();
        for &tile in &within {
            self.lock_tile(colour, tile);
            let state = locked_by(colour).to_string();
            self.ground.arrangement.set_state(tile, state);
            self.show_anew(tile);
        }
        if !within.is_empty() {
            // The counters only show what it was worth the next time somebody scores.
            self.count_score(colour);
            let each = self.settings.banzai.locking;
            let tiles = i32::try_from(within.len()).unwrap_or(i32::MAX);
            self.score_in_banzai(visit, each.saturating_mul(tiles));
        }
    }

    /// Has the counters of a team show what it has scored.
    fn count_score(&mut self, colour: TeamColour) {
        let (score, _) = self.standing(colour);
        for counter in self.pieces(|n| n == Nature::Banzai(Banzai::Counter(colour))) {
            let shown = self.ground.arrangement.item(counter);
            let shown = shown.and_then(|item| item.state.parse::<i32>().ok());
            if shown != Some(score) {
                self.put_in(counter, score.to_string());
            }
        }
    }
}
