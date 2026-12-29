//! The games people play in a room, in teams of four colours.
//!
//! What all games have in common is here: who is in which team, what they have scored, and whether a round is going
//! on. A [clock] begins a round of every game the room has and ends it. What is peculiar to a game is in a
//! module of its own: [banzai] and [freeze]. What is played without teams and clocks is [football] and [tag].

mod ball;
mod banzai;
mod blobs;
mod boards;
mod clock;
mod dribble;
mod field;
mod fighter;
mod football;
mod freeze;
mod hop;
mod kit;
mod scores;
mod side;
mod tag;
mod teams;

pub use banzai::BanzaiRules;
pub(super) use clock::Pace;
pub use freeze::FreezeRules;
pub(super) use scores::Rating;
pub(super) use side::Points;
pub use side::{Results, Score};
pub(super) use teams::Joining;

pub(super) use crate::furniture::wired::Sport;

use std::collections::BTreeMap;

use super::Room;
use super::load::Beat;
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::floor::Position;
use crate::furniture::{Banzai, Football, Freeze, Item, ItemId, Nature, Stage, Tag, TeamColour};
use ball::Roll;
use banzai::BanzaiGame;
use clock::Running;
use dribble::Dribble;
use freeze::FreezeGame;
use hop::Hop;
use side::Match;
use tag::TagGames;

impl Sport {
    const ALL: [Self; 3] = [Self::Banzai, Self::Freeze, Self::Wired];

    /// The effect of a team.
    const fn effect(self, colour: TeamColour) -> i32 {
        match (self, colour) {
            (Self::Banzai, colour) => 32 + colour.number(),
            (Self::Freeze, colour) => 39 + colour.number(),
            (Self::Wired, TeamColour::Red) => 223,
            (Self::Wired, TeamColour::Blue) => 224,
            (Self::Wired, TeamColour::Yellow) => 225,
            (Self::Wired, TeamColour::Green) => 226,
        }
    }

    /// What the emulator writes down its rounds as.
    const fn recorded_as(self) -> &'static str {
        match self {
            Self::Banzai => "polaris.hotel.games.battlebanzai.BattleBanzaiGame",
            Self::Freeze => "polaris.hotel.games.freeze.FreezeGame",
            Self::Wired => "polaris.hotel.games.wired.WiredGame",
        }
    }

    /// The team a gate leads into, if it is one into this game.
    const fn gate(self, nature: Nature) -> Option<TeamColour> {
        match (self, nature) {
            (Self::Banzai, Nature::Banzai(Banzai::Gate(colour)))
            | (Self::Freeze, Nature::Freeze(Freeze::Gate(colour))) => Some(colour),
            _ => None,
        }
    }
}

/// The games of a room, and what belongs to them.
#[derive(Debug, Default)]
pub(super) struct Games {
    banzai: BanzaiGame,
    freeze: FreezeGame,
    wired: Match,
    /// The clocks that have been started since they were put down.
    clocks: BTreeMap<ItemId, Running>,
    /// What rolls.
    balls: BTreeMap<ItemId, Roll>,
    /// What goes along with whoever walks into it.
    dribbles: BTreeMap<ItemId, Dribble>,
    /// What those looked like before who wear the clothes of a team.
    pub(super) kits: BTreeMap<VisitId, String>,
    tag: TagGames,
    /// Until when boards for the best scores show what counts, in seconds since 1970.
    boards_hold_until: i64,
    /// Counts up, to tell what has been planned for a clock or a ball from what was before.
    serial: u64,
}

impl Games {
    const fn of(&self, sport: Sport) -> &Match {
        match sport {
            Sport::Banzai => &self.banzai.game,
            Sport::Freeze => &self.freeze.game,
            Sport::Wired => &self.wired,
        }
    }

    const fn of_mut(&mut self, sport: Sport) -> &mut Match {
        match sport {
            Sport::Banzai => &mut self.banzai.game,
            Sport::Freeze => &mut self.freeze.game,
            Sport::Wired => &mut self.wired,
        }
    }

    /// The game somebody plays, and their team in it.
    fn played_by(&self, visit: VisitId) -> Option<(Sport, TeamColour)> {
        let mut sports = Sport::ALL.into_iter();
        sports.find_map(|sport| Some((sport, self.of(sport).team_of(visit)?)))
    }

    /// The game that scores are asked of: the one somebody plays, or else the first the room has.
    fn asked_of(&self, visit: Option<VisitId>) -> Option<Sport> {
        let played = visit.and_then(|visit| self.played_by(visit));
        let known = || {
            Sport::ALL
                .into_iter()
                .find(|&sport| self.of(sport).is_known)
        };
        played.map(|(sport, _)| sport).or_else(known)
    }

    const fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
}

/// Something that games have a room do at some moment.
#[derive(Debug)]
pub(super) enum Task {
    /// A clock counts one second.
    Count(ItemId, u64),
    /// A ball rolls on.
    Roll(ItemId, u64),
    /// Battle Banzai goes on, if it is still the same round.
    Banzai(u32),
    /// The tiles of whoever has won go on or off.
    Flicker(banzai::Flicker),
    /// A ball that is dribbled or shot is due on the next square, if it still rolls as it did when this was planned.
    Dribble(ItemId, u64),
    /// It shows that somebody is it.
    Tagged(VisitId),
    /// Freeze goes on, if it is still the same round.
    Freeze(u32),
    /// A snowball bursts.
    Burst(freeze::Snowball),
    /// Tiles have this state from now on, once a snowball has burst over them. It is told in short, or in full.
    Clear(Vec<ItemId>, &'static str, bool),
    /// Somebody who is out gets to an exit.
    TakeOut(VisitId),
    /// They glow no more.
    Fade(VisitId),
    /// Somebody is on their way through a teleporter.
    Hop(Hop),
    /// The time is over for what everybody is asked until then.
    CountVotes(i32),
    /// What the room is filled with to see how much it can carry goes on.
    Load(Beat),
}

impl<C: Client> Room<C> {
    pub(super) fn do_task(&mut self, task: Task) {
        match task {
            Task::Count(clock, serial) => self.count_second(clock, serial),
            Task::Roll(ball, serial) => self.roll_on(ball, serial),
            Task::Banzai(round) => self.run_banzai(round),
            Task::Flicker(flicker) => self.flicker(flicker),
            Task::Dribble(id, serial) => self.dribble_on(id, serial),
            Task::Tagged(visit) => self.show_tagged(visit),
            Task::Freeze(round) => self.run_freeze(round),
            Task::Burst(snowball) => self.burst(snowball),
            Task::Clear(tiles, state, is_short) => self.clear_tiles(&tiles, state, is_short),
            Task::TakeOut(visit) => self.take_off_the_field(visit),
            Task::Fade(visit) => self.stop_glowing(visit),
            Task::Hop(hop) => self.hop_further(hop),
            Task::CountVotes(ends) => self.count_votes(ends),
            Task::Load(beat) => self.keep_beat(beat),
        }
    }

    /// Puts something in a state and shows it, without anything coming of it. If wired has that happen it is told along
    /// with all else that it does.
    fn put_in(&mut self, id: ItemId, state: impl Into<String>) {
        self.ground.arrangement.set_state(id, state.into());
        if self.wired.is_at_work() {
            self.show_by_wired(id);
        } else {
            self.show_state(id);
        }
    }

    /// Opens the gates of a game, or bars them, by whether a round goes on.
    pub(super) fn open_gates(&mut self, sport: Sport) {
        let is_on = self.games.of(sport).is_on();
        let stage = if is_on { Stage::Untouched } else { Stage::Open };
        let mut squares = Vec::new();
        for id in self.pieces(|nature| sport.gate(nature).is_some()) {
            self.ground.arrangement.set_stage(id, stage);
            let gate = self.ground.arrangement.floor_item(id);
            squares.extend(gate.map(|gate| gate.position));
        }
        self.tell_heights(&squares);
    }

    /// Somebody who was kept where they are can walk again.
    pub(in crate::room) fn let_walk(&mut self, who: Who) {
        if let Some(unit) = self.unit_of_mut(who) {
            unit.allow_walking(true);
        }
    }

    /// A round of every game begins that is not going on already. That of wired begins in any case.
    fn begin_games(&mut self) {
        for sport in Sport::ALL {
            self.games.of_mut(sport).is_known = true;
        }
        self.begin_banzai();
        self.begin_freeze();
        let now = self.time_of_play();
        self.games.wired.begin(now);
    }

    /// Every game that goes on is over, but for that of wired if it is spared.
    fn end_games(&mut self, spares_wired: bool) {
        if self.games.banzai.game.is_on() {
            self.end_banzai();
            self.stop_banzai();
        }
        if self.games.freeze.game.is_on() {
            self.end_freeze();
        }
        if self.games.wired.is_on() && !spares_wired {
            self.end_wired_game();
        }
    }

    fn pause_games(&mut self, is_paused: bool) {
        for sport in Sport::ALL {
            self.games.of_mut(sport).pause(is_paused);
        }
    }

    /// Gets something ready that is about to be put on the floor.
    pub(super) fn set_up(&self, item: &mut Item) {
        match item.definition.kind.nature {
            Nature::Banzai(Banzai::Tile) if self.games.banzai.game.is_on() => {
                "1".clone_into(&mut item.state);
            }
            Nature::Clock(clock) => clock::set_up(item, clock),
            Nature::Blob => blobs::TAKEN.clone_into(&mut item.state),
            Nature::HighScores => self.draw_board(item),
            nature => {
                let is_open =
                    |sport: &Sport| sport.gate(nature).is_some() && !self.games.of(*sport).is_on();
                if Sport::ALL.iter().any(is_open) {
                    item.stage = Stage::Open;
                }
            }
        }
    }

    /// Something is about to be taken off the floor.
    pub(super) fn take_out_of_play(&mut self, id: ItemId) {
        let nature = self.ground.arrangement.item(id);
        match nature.map(|item| item.definition.kind.nature) {
            Some(Nature::Clock(clock)) => self.take_clock(id, clock),
            Some(
                Nature::Banzai(Banzai::Tile | Banzai::Gate(_) | Banzai::Counter(_))
                | Nature::Freeze(_),
            ) => {
                self.ground.arrangement.set_state(id, "0".to_owned());
            }
            Some(Nature::Banzai(Banzai::Puck)) => {
                self.games.balls.remove(&id);
            }
            Some(
                Nature::Football(Football::Ball | Football::Dribbled | Football::Board(_))
                | Nature::Tag(Tag::Pole(_)),
            ) => {
                self.games.balls.remove(&id);
                self.games.dribbles.remove(&id);
                self.ground.arrangement.set_state(id, "0".to_owned());
            }
            _ => {}
        }
    }

    /// Somebody has stepped off something that games are played with, from this square.
    pub(super) fn play_off(&mut self, who: Who, id: ItemId, from: Position) {
        let item = self.ground.arrangement.item(id);
        match item.map(|item| item.definition.kind.nature) {
            Some(Nature::Football(Football::Ball)) => self.heel(who, id, from),
            Some(Nature::Tag(Tag::Field(rink))) => self.end_skating(who, id, rink),
            Some(Nature::Football(Football::Dribbled)) => {
                let to = self.unit_of(who).map(crate::walking::Unit::position);
                self.stop_dribbling(who, id, (from, to.unwrap_or(from)));
            }
            _ => {}
        }
    }

    /// Somebody has stepped onto something that games are played with.
    pub(super) fn play_on(&mut self, who: Who, id: ItemId) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let nature = item.definition.kind.nature;
        for sport in Sport::ALL {
            if let Some(colour) = sport.gate(nature) {
                self.pass_gate(who, id, sport, colour);
            }
        }
        match nature {
            Nature::Banzai(Banzai::Tile) => self.colour_tile(who, id),
            Nature::Banzai(Banzai::Teleporter) => self.hop(who, id),
            Nature::Banzai(Banzai::Puck) => self.kick(who, id),
            Nature::Freeze(Freeze::Block) => self.take_what_is_in(who, id),
            Nature::Blob => self.take_blob(who, id),
            Nature::Football(Football::Ball) => self.run_into(who, id),
            Nature::Football(Football::Dribbled) => self.dribble(who, id),
            Nature::Football(Football::Gate) => self.change_clothes(who, id),
            Nature::Tag(Tag::Field(rink)) => {
                self.begin_skating(who, id, rink);
                self.step_onto_field(who, rink);
            }
            _ => {}
        }
    }

    /// A clock is off the floor, and that ends the games. Wired does not find it any more when it hears of that.
    pub(super) fn end_games_without(&mut self, taken: &Item) {
        if matches!(taken.definition.kind.nature, Nature::Clock(_)) {
            self.end_games(false);
        }
    }
}

impl<C> Room<C> {
    /// The furniture on the floor that is one of these, in the order of its numbers.
    fn pieces(&self, is_one: impl Fn(Nature) -> bool) -> Vec<ItemId> {
        let floor = self.ground.arrangement.floor_items();
        let pieces = floor.filter(|piece| is_one(piece.item.definition.kind.nature));
        pieces.map(|piece| piece.item.id).collect()
    }
}
