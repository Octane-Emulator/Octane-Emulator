//! The games people play in a room, in teams of four colours.
//!
//! What all games have in common is here: who is in which team, what they have scored, and whether a round is going
//! on. A [clock](clock) begins a round of every game the room has and ends it. What is peculiar to a game is in a
//! module of its own.

mod ball;
mod banzai;
mod clock;
mod field;
mod hop;
mod side;

pub use banzai::BanzaiRules;
pub use side::{Results, Score};

use std::collections::BTreeMap;

use super::Room;
use super::ledger::Entry;
use super::packet;
use super::visitor::{Client, VisitId, Visitor};
use super::wired::Who;
use crate::furniture::{Banzai, Goods, Item, ItemId, Nature, TeamColour};
use ball::Roll;
use banzai::BanzaiGame;
use clock::Running;
use hop::Hop;

/// The bubbles people talk in who are in a team.
const fn bubble(colour: TeamColour) -> i32 {
    match colour {
        TeamColour::Red => 130,
        TeamColour::Blue => 131,
        TeamColour::Yellow => 132,
        TeamColour::Green => 133,
    }
}

/// The games of a room, and what belongs to them.
#[derive(Debug, Default)]
pub(super) struct Games {
    banzai: BanzaiGame,
    /// The clocks that somebody has started.
    clocks: BTreeMap<ItemId, Running>,
    /// What rolls.
    balls: BTreeMap<ItemId, Roll>,
    /// Counts up, to tell what has been planned for a clock or a ball from what was before.
    serial: u64,
}

impl Games {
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
    /// Somebody is on their way through a teleporter.
    Hop(Hop),
}

impl<C: Client> Room<C> {
    pub(super) fn do_task(&mut self, task: Task) {
        match task {
            Task::Count(clock, serial) => self.count_second(clock, serial),
            Task::Roll(ball, serial) => self.roll_on(ball, serial),
            Task::Banzai(round) => self.run_banzai(round),
            Task::Flicker(flicker) => self.flicker(flicker),
            Task::Hop(hop) => self.hop_further(hop),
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
        self.games.banzai.game.team_of(visit)
    }

    /// The bubble somebody talks in, if it is not up to them because they are in a team.
    pub(super) fn team_bubble(&self, visit: VisitId) -> Option<i32> {
        self.team_of(visit).map(bubble)
    }

    /// The score of a team, and how many are in it.
    pub(super) fn standing(&self, colour: TeamColour) -> (i32, usize) {
        let team = self.games.banzai.game.team(colour);
        team.map_or((0, 0), |team| (team.total(), team.members.len()))
    }

    /// Has a team have this score, whatever its members have scored. Says whether it could be done: not for a team
    /// nobody has been in, nor for less than nothing.
    pub(super) fn set_team_total(&mut self, colour: TeamColour, total: i32) -> bool {
        let game = &mut self.games.banzai.game;
        game.team_mut(colour)
            .is_some_and(|team| team.set_total(total))
    }

    /// Somebody comes to be in a team.
    fn enlist(&mut self, visit: VisitId, colour: TeamColour, effect: i32) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        self.games.banzai.game.join(visit, user, colour);
        if !self.is_frozen(visit) {
            self.give(Who::Visitor(visit), Goods::Effect, effect, None);
        }
        self.ledger.enter(Entry::Plays(visit, true));
        self.tell_one(visit, packet::is_playing(true));
    }

    /// Somebody is in no team any more. What they have scored stays with it.
    fn discharge(&mut self, visit: VisitId) {
        if !self.is_frozen(visit) {
            self.give(Who::Visitor(visit), Goods::Effect, 0, None);
        }
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.unit.allow_walking(true);
        }
        self.games.banzai.game.leave(visit);
        self.count_banzai_players();
        self.ledger.enter(Entry::Plays(visit, false));
        self.tell_one(visit, packet::is_playing(false));
    }

    /// Somebody who is gone from the room is out of their team as well.
    pub(super) fn leave_the_team(&mut self, gone: &Visitor<C>) {
        if self.games.banzai.game.leave(gone.visit) {
            self.count_banzai_players();
            if let Some(packet) = self.sound(packet::is_playing(false)) {
                gone.client.send(&packet);
            }
        }
    }

    /// A round of every game begins that is not going on already.
    fn begin_games(&mut self) {
        self.begin_banzai();
    }

    /// Every game that goes on is over.
    fn end_games(&mut self) {
        if self.games.banzai.game.is_on() {
            self.end_banzai();
            self.stop_banzai();
        }
    }

    fn pause_games(&mut self, is_paused: bool) {
        self.games.banzai.game.pause(is_paused);
    }

    /// Gets something ready that is about to be put on the floor.
    pub(super) fn set_up(&self, item: &mut Item) {
        match item.definition.kind.nature {
            Nature::Banzai(piece) => self.set_up_banzai(item, piece),
            Nature::Clock(clock) => clock::set_up(item, clock),
            _ => {}
        }
    }

    /// Something is about to be taken off the floor.
    pub(super) fn take_out_of_play(&mut self, id: ItemId) {
        let nature = self.ground.arrangement.item(id);
        match nature.map(|item| item.definition.kind.nature) {
            Some(Nature::Clock(clock)) => self.take_clock(id, clock),
            Some(Nature::Banzai(Banzai::Tile | Banzai::Gate(_) | Banzai::Counter(_))) => {
                self.ground.arrangement.set_state(id, "0".to_owned());
            }
            Some(Nature::Banzai(Banzai::Puck)) => {
                self.games.balls.remove(&id);
            }
            _ => {}
        }
    }

    /// Somebody has stepped onto something that games are played with.
    pub(super) fn play_on(&mut self, who: Who, id: ItemId) {
        let nature = self.ground.arrangement.item(id);
        if let Some(Nature::Banzai(piece)) = nature.map(|item| item.definition.kind.nature) {
            match piece {
                Banzai::Tile => self.colour_tile(who, id),
                Banzai::Gate(colour) => self.pass_banzai_gate(who, id, colour),
                Banzai::Teleporter => self.hop(who, id),
                Banzai::Puck => self.kick(who, id),
                Banzai::Counter(_) | Banzai::Sphere => {}
            }
        }
    }

    /// The room is about to be closed.
    pub(super) fn put_games_away(&mut self) {
        self.put_clocks_back();
    }
}
