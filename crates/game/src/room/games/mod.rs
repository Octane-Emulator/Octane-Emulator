//! The games people play in a room, in teams of four colours.
//!
//! What all games have in common is here: who is in which team, what they have scored, and whether a round is going
//! on. A [clock] begins a round of every game the room has and ends it. What is peculiar to a game is in a
//! module of its own: [banzai] and [freeze]. What is played without teams and clocks is [football] and [tag].

mod ball;
mod banzai;
mod clock;
mod dribble;
mod field;
mod fighter;
mod football;
mod freeze;
mod hop;
mod kit;
mod side;
mod tag;

pub use banzai::BanzaiRules;
pub use freeze::FreezeRules;
pub use side::{Results, Score};

use std::collections::BTreeMap;

use super::Room;
use super::feat::Step;
use super::ledger::Entry;
use super::packet;
use super::visitor::{Client, VisitId, Visitor};
use super::wired::Who;
use crate::floor::Position;
use crate::furniture::{
    Banzai, Football, Freeze, Goods, Item, ItemId, Nature, Stage, Tag, TeamColour,
};
use ball::Roll;
use banzai::BanzaiGame;
use clock::Running;
use dribble::Dribble;
use freeze::FreezeGame;
use hop::Hop;
use side::Match;
use tag::TagGames;

/// The bubbles people talk in who are in a team.
const fn bubble(colour: TeamColour) -> i32 {
    match colour {
        TeamColour::Red => 130,
        TeamColour::Blue => 131,
        TeamColour::Yellow => 132,
        TeamColour::Green => 133,
    }
}

/// The most that a gate shows to be in a team.
const SHOWN_AT_MOST: usize = 5;

/// A game that is played in teams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sport {
    /// Battle Banzai.
    Banzai,
    /// Freeze.
    Freeze,
}

impl Sport {
    const ALL: [Self; 2] = [Self::Banzai, Self::Freeze];

    /// The effect of a team is this and its number.
    const fn effect(self) -> i32 {
        match self {
            Self::Banzai => 32,
            Self::Freeze => 39,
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
    /// The clocks that somebody has started.
    clocks: BTreeMap<ItemId, Running>,
    /// What rolls.
    balls: BTreeMap<ItemId, Roll>,
    /// What goes along with whoever walks into it.
    dribbles: BTreeMap<ItemId, Dribble>,
    /// What those looked like before who wear the clothes of a team.
    kits: BTreeMap<VisitId, String>,
    tag: TagGames,
    /// Counts up, to tell what has been planned for a clock or a ball from what was before.
    serial: u64,
}

impl Games {
    const fn of(&self, sport: Sport) -> &Match {
        match sport {
            Sport::Banzai => &self.banzai.game,
            Sport::Freeze => &self.freeze.game,
        }
    }

    const fn of_mut(&mut self, sport: Sport) -> &mut Match {
        match sport {
            Sport::Banzai => &mut self.banzai.game,
            Sport::Freeze => &mut self.freeze.game,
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
        }
    }

    /// The furniture on the floor that is one of these, in the order of its numbers.
    fn pieces(&self, is_one: impl Fn(Nature) -> bool) -> Vec<ItemId> {
        let floor = self.ground.arrangement.floor_items();
        let pieces = floor.filter(|piece| is_one(piece.item.definition.kind.nature));
        pieces.map(|piece| piece.item.id).collect()
    }

    /// Puts something in a state and shows it, without anything coming of it.
    fn put_in(&mut self, id: ItemId, state: impl Into<String>) {
        self.ground.arrangement.set_state(id, state.into());
        self.show_state(id);
    }

    /// The team somebody is in.
    pub(super) fn team_of(&self, visit: VisitId) -> Option<TeamColour> {
        self.games.played_by(visit).map(|(_, colour)| colour)
    }

    /// The bubble somebody talks in, if it is not up to them because they are in a team.
    pub(super) fn team_bubble(&self, visit: VisitId) -> Option<i32> {
        self.team_of(visit).map(bubble)
    }

    /// The score of a team, and how many are in it: in the game somebody plays, or else in the one the room has.
    pub(super) fn standing(&self, of: Option<VisitId>, colour: TeamColour) -> (i32, usize) {
        let sport = self.games.asked_of(of);
        sport.map_or((0, 0), |sport| self.standing_in(sport, colour))
    }

    fn standing_in(&self, sport: Sport, colour: TeamColour) -> (i32, usize) {
        let team = self.games.of(sport).team(colour);
        team.map_or((0, 0), |team| (team.total(), team.members.len()))
    }

    /// Has a team have this score, whatever its members have scored. Says whether it could be done: not for a team
    /// nobody has been in, nor for less than nothing.
    pub(super) fn set_team_total(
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

    /// Somebody has stepped onto a gate. They are in its team from then on, or in none if they were in one.
    fn pass_gate(&mut self, who: Who, gate: ItemId, sport: Sport, colour: TeamColour) {
        self.games.of_mut(sport).is_known = true;
        if let Who::Visitor(visit) = who {
            self.leave_the_field(visit);
            let plays = self.games.played_by(visit).map(|(sport, _)| sport);
            if let Some(other) = plays {
                self.discharge(visit, other);
            }
            if plays != Some(sport) {
                self.enlist(visit, sport, colour);
            }
        }
        self.count_at_gate(gate, sport, colour);
    }

    /// Has a gate show how many are in its team.
    fn count_at_gate(&mut self, gate: ItemId, sport: Sport, colour: TeamColour) {
        let (_, members) = self.standing_in(sport, colour);
        let state = members.min(SHOWN_AT_MOST).to_string();
        self.ground.arrangement.set_state(gate, state);
        self.show_anew(gate);
    }

    /// Has all gates into a game show how many are in their teams.
    fn count_players(&mut self, sport: Sport) {
        for gate in self.pieces(|nature| sport.gate(nature).is_some()) {
            let item = self.ground.arrangement.item(gate);
            if let Some(colour) = item.and_then(|item| sport.gate(item.definition.kind.nature)) {
                self.count_at_gate(gate, sport, colour);
            }
        }
    }

    /// Somebody comes to be in a team.
    fn enlist(&mut self, visit: VisitId, sport: Sport, colour: TeamColour) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        self.games.of_mut(sport).join(visit, user, colour);
        if !self.is_frozen(visit) {
            let effect = sport.effect() + colour.number();
            self.give(Who::Visitor(visit), Goods::Effect, effect, None);
        }
        self.ledger.enter(Entry::Plays(visit, true));
        self.tell_one(visit, packet::is_playing(true));
    }

    /// Somebody is in no team any more. What they have scored stays with it while a round goes on.
    fn discharge(&mut self, visit: VisitId, sport: Sport) {
        if !self.is_frozen(visit) {
            self.give(Who::Visitor(visit), Goods::Effect, 0, None);
        }
        self.let_walk(Who::Visitor(visit));
        if let Some(user) = self.games.of_mut(sport).leave(visit) {
            self.feat(user, "GamePlayed", Step::By(1));
        }
        self.games.freeze.fighters.remove(&visit);
        self.count_players(sport);
        self.ledger.enter(Entry::Plays(visit, false));
        self.tell_one(visit, packet::is_playing(false));
    }

    /// Somebody who is gone from the room is out of their team as well.
    pub(super) fn leave_the_team(&mut self, gone: &Visitor<C>) {
        self.hand_in_kit(gone);
        self.forget_feats(gone.visit);
        let mut played = self.games.tag.drop_out(gone.visit);
        if let Some((sport, _)) = self.games.played_by(gone.visit) {
            if let Some(user) = self.games.of_mut(sport).leave(gone.visit) {
                self.feat(user, "GamePlayed", Step::By(1));
            }
            self.games.freeze.fighters.remove(&gone.visit);
            self.count_players(sport);
            played = true;
        }
        if played && let Some(packet) = self.sound(packet::is_playing(false)) {
            gone.client.send(&packet);
        }
    }

    /// Somebody who was kept where they are can walk again.
    pub(in crate::room) fn let_walk(&mut self, who: Who) {
        if let Some(unit) = self.unit_of_mut(who) {
            unit.allow_walking(true);
        }
    }

    /// A round of every game begins that is not going on already.
    fn begin_games(&mut self) {
        for sport in Sport::ALL {
            self.games.of_mut(sport).is_known = true;
        }
        self.begin_banzai();
        self.begin_freeze();
    }

    /// A round has come to its end. The owner of the room gets further by what was scored in it, and whoever has won
    /// by that.
    fn count_round(&self, sport: Sport) {
        let game = self.games.of(sport);
        self.feat_if_here(
            self.settings.owner.id,
            "GameAuthorExperience",
            game.played_points(),
        );
        for colour in game.winners() {
            for player in game.team(colour).map_or(&[][..], |team| &team.members) {
                self.feat(player.user, "GamePlayerExperience", Step::By(1));
            }
        }
    }

    /// Every game that goes on is over.
    fn end_games(&mut self) {
        if self.games.banzai.game.is_on() {
            self.end_banzai();
            self.stop_banzai();
        }
        if self.games.freeze.game.is_on() {
            self.end_freeze();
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

    /// The room is about to be closed.
    pub(super) fn put_games_away(&mut self) {
        self.put_clocks_back();
    }
}
