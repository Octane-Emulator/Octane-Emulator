//! Who is in which team, and how they come to be there: through a gate, or because wired puts them in it.
//!
//! Nobody plays two games at once. Whoever comes into another leaves the first.

use super::{Room, Sport};
use crate::furniture::{Goods, ItemId, TeamColour};
use crate::room::feat::Step;
use crate::room::ledger::Entry;
use crate::room::packet;
use crate::room::visitor::{Client, VisitId, Visitor};
use crate::room::wired::Who;

/// The most that a gate shows to be in a team.
pub(super) const SHOWN_AT_MOST: usize = 5;

/// The teams, in the order of their numbers.
const COLOURS: [TeamColour; 4] = [
    TeamColour::Red,
    TeamColour::Green,
    TeamColour::Blue,
    TeamColour::Yellow,
];

/// The bubbles people talk in who are in a team.
const fn bubble(colour: TeamColour) -> i32 {
    match colour {
        TeamColour::Red => 130,
        TeamColour::Blue => 131,
        TeamColour::Yellow => 132,
        TeamColour::Green => 133,
    }
}

/// Which team somebody is put in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room) enum Joining {
    /// This one.
    Chosen(TeamColour),
    /// The one with the fewest in it.
    Smallest,
    /// Any.
    Random,
}

impl<C: Client> Room<C> {
    /// The team somebody is in.
    pub(in crate::room) fn team_of(&self, visit: VisitId) -> Option<TeamColour> {
        self.games.played_by(visit).map(|(_, colour)| colour)
    }

    /// The team somebody is in as far as wired goes, for which everybody who plays tag is in the red one.
    pub(in crate::room) fn side_of(&self, visit: VisitId) -> Option<TeamColour> {
        let plays_tag = self.games.tag.played_by(visit).is_some();
        self.team_of(visit)
            .or_else(|| plays_tag.then_some(TeamColour::Red))
    }

    /// The bubble somebody talks in, if it is not up to them because they are in a team.
    pub(in crate::room) fn team_bubble(&self, visit: VisitId) -> Option<i32> {
        self.team_of(visit).map(bubble)
    }

    /// The effect of the team somebody is in, or none if they are in none.
    pub(in crate::room) fn team_effect(&self, visit: VisitId) -> i32 {
        let plays = self.games.played_by(visit);
        plays.map_or(0, |(sport, colour)| sport.effect(colour))
    }

    /// Somebody has stepped onto a gate. They are in its team from then on, or in none if they were in one.
    pub(super) fn pass_gate(&mut self, who: Who, gate: ItemId, sport: Sport, colour: TeamColour) {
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

    /// Wired puts somebody in a team, be there a round or not. The gates do not count them until somebody leaves.
    pub(in crate::room) fn put_in_team(&mut self, visit: VisitId, sport: Sport, how: Joining) {
        let colour = match how {
            Joining::Chosen(colour) => colour,
            Joining::Smallest => self.smallest_team(visit, sport),
            Joining::Random => {
                let any = self.chance.pick(&COLOURS).copied();
                any.unwrap_or(TeamColour::Red)
            }
        };
        self.leave_the_field(visit);
        let plays = self.games.played_by(visit);
        if plays == Some((sport, colour)) {
            return;
        }
        if let Some((other, _)) = plays {
            self.discharge(visit, other);
        }
        self.enlist(visit, sport, colour);
    }

    /// The team of a game with the fewest in it but for somebody. If it is as small as others are, they stay in the one
    /// they are in.
    fn smallest_team(&self, visit: VisitId, sport: Sport) -> TeamColour {
        let game = self.games.of(sport);
        let own = game.team_of(visit);
        let size = |colour: TeamColour| {
            let members = game.team(colour).map_or(0, |team| team.members.len());
            members.saturating_sub(usize::from(own == Some(colour)))
        };
        let smallest = COLOURS.into_iter().map(size).min().unwrap_or_default();
        let as_small = |colour: &TeamColour| size(*colour) == smallest;
        let first = COLOURS.into_iter().find(as_small);
        own.filter(as_small).or(first).unwrap_or(TeamColour::Red)
    }

    /// Wired takes somebody out of whatever they play. Whoever plays nothing is told so all the same.
    pub(in crate::room) fn take_out_of_team(&mut self, visit: VisitId) {
        if !self.stop_playing(visit) {
            self.tell_one(visit, packet::is_playing(false));
        }
    }

    /// Takes somebody out of whatever they play, and says whether they played anything.
    pub(in crate::room) fn stop_playing(&mut self, visit: VisitId) -> bool {
        if self.games.tag.played_by(visit).is_some() {
            self.leave_the_field(visit);
            return true;
        }
        let plays = self.games.played_by(visit);
        if let Some((sport, _)) = plays {
            self.discharge(visit, sport);
        }
        plays.is_some()
    }

    /// Somebody comes to be in a team.
    fn enlist(&mut self, visit: VisitId, sport: Sport, colour: TeamColour) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        self.games.of_mut(sport).join(visit, user, colour);
        self.wear_for_team(visit, sport.effect(colour));
        self.ledger.enter(Entry::Plays(visit, true));
        self.tell_one(visit, packet::is_playing(true));
    }

    /// Somebody is in no team any more. What they have scored stays with it while a round goes on.
    pub(super) fn discharge(&mut self, visit: VisitId, sport: Sport) {
        // Wired tells them before they lose their colours, and has nobody stand still who could walk again.
        if sport != Sport::Wired {
            self.wear_for_team(visit, 0);
            self.let_walk(Who::Visitor(visit));
        }
        self.strike_off(visit, sport);
        self.ledger.enter(Entry::Plays(visit, false));
        self.tell_one(visit, packet::is_playing(false));
        if sport == Sport::Wired {
            self.wear_for_team(visit, 0);
        }
    }

    /// Somebody who is held where they are looks the way whoever holds them wants it.
    fn wear_for_team(&mut self, visit: VisitId, effect: i32) {
        if !self.is_frozen(visit) {
            self.give(Who::Visitor(visit), Goods::Effect, effect, None);
        }
    }

    /// Takes somebody out of the teams of a game.
    fn strike_off(&mut self, visit: VisitId, sport: Sport) {
        let played = self.games.of_mut(sport).leave(visit);
        if let Some(user) = played.filter(|_| sport != Sport::Wired) {
            self.feat(user, "GamePlayed", Step::By(1));
        }
        self.games.freeze.fighters.remove(&visit);
        self.count_players(sport);
    }

    /// Somebody who is gone from the room is out of their team as well.
    pub(in crate::room) fn leave_the_team(&mut self, gone: &Visitor<C>) {
        self.hand_in_kit(gone);
        self.forget_feats(gone.visit);
        let mut played = self.games.tag.drop_out(gone.visit);
        if let Some((sport, _)) = self.games.played_by(gone.visit) {
            self.strike_off(gone.visit, sport);
            played = true;
        }
        if played && let Some(packet) = self.sound(packet::is_playing(false)) {
            gone.client.send(&packet);
        }
    }
}
