//! Tag: one of those on a field is it, until they touch somebody else there.
//!
//! It is played on grass, on ice and on roller skates. Whoever steps onto a field plays, and whoever steps off it does
//! not any more. For each pole there is somebody who is it, or one if there is none. Roller skates have no poles.

use std::collections::BTreeMap;

use super::Task;
use super::side::{Match, Points};
use crate::floor::Position;
use crate::furniture::{Goods, ItemId, Nature, Rink, Tag, TeamColour};
use crate::room::ledger::Entry;
use crate::room::profile::Gender;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Room, packet};

/// How long a pole shows that somebody else is it, in thousandths of a second.
const SHOWN_FOR: u64 = 1000;

/// How long somebody has skates before it shows that they are it: a cycle of the room.
const SHOWS_AFTER: u64 = 500;

/// Who plays tag in a room.
#[derive(Debug, Default)]
pub(super) struct TagGames {
    players: BTreeMap<VisitId, Rink>,
    /// Those on each field as the red team of a game that never has a round. Only wired gives them points.
    teams: BTreeMap<Rink, Match>,
    /// Who is it, and the pole each of them goes with.
    taggers: Vec<(VisitId, Rink, Option<ItemId>)>,
}

impl TagGames {
    pub(super) fn played_by(&self, visit: VisitId) -> Option<Rink> {
        self.players.get(&visit).copied()
    }

    fn begin_to_play(&mut self, visit: VisitId, user: i32, rink: Rink) {
        self.players.insert(visit, rink);
        let team = self.teams.entry(rink).or_default();
        team.join(visit, user, TeamColour::Red);
    }

    /// What somebody has got of wired while they play.
    pub(super) fn score_of(&self, visit: VisitId) -> Option<i32> {
        let rink = self.players.get(&visit)?;
        self.teams.get(rink)?.score_of(visit)
    }

    /// Gives somebody points, or takes some. Says what has become of the score of all on their field, if they play.
    pub(super) fn score(&mut self, visit: VisitId, points: i32) -> Option<Points> {
        let rink = self.players.get(&visit)?;
        self.teams.get_mut(rink)?.score(visit, points, true)
    }

    /// Somebody plays no more. Says whether they did.
    pub(super) fn drop_out(&mut self, visit: VisitId) -> bool {
        for team in self.teams.values_mut() {
            team.leave(visit);
        }
        self.taggers.retain(|&(tagger, ..)| tagger != visit);
        self.players.remove(&visit).is_some()
    }

    fn is_it(&self, visit: VisitId) -> bool {
        self.taggers.iter().any(|&(tagger, ..)| tagger == visit)
    }

    fn taggers_on(&self, rink: Rink) -> usize {
        self.taggers
            .iter()
            .filter(|&&(_, on, _)| on == rink)
            .count()
    }
}

/// The effect of somebody on a field, and of whoever is it.
const fn effect(rink: Rink, gender: Gender, is_it: bool) -> i32 {
    match (rink, gender, is_it) {
        (Rink::Grass, _, false) => 0,
        (Rink::Grass, _, true) => 68,
        (Rink::Ice, Gender::Male, false) => 38,
        (Rink::Ice, Gender::Female, false) => 39,
        (Rink::Ice, Gender::Male, true) => 45,
        (Rink::Ice, Gender::Female, true) => 46,
        (Rink::Rollers, Gender::Male, false) => 55,
        (Rink::Rollers, Gender::Female, false) => 56,
        (Rink::Rollers, Gender::Male, true) => 57,
        (Rink::Rollers, Gender::Female, true) => 58,
    }
}

impl<C: Client> Room<C> {
    fn wear_skates(&mut self, visit: VisitId, rink: Rink, is_it: bool) {
        let who = Who::Visitor(visit);
        if let Some(gender) = self.gender_of(who) {
            self.give(who, Goods::Effect, effect(rink, gender, is_it), None);
        }
    }

    /// The poles of a field that go with nobody, and how many there are in all.
    fn free_poles(&self, rink: Rink) -> (Vec<ItemId>, usize) {
        let mut poles = self.pieces(|nature| nature == Nature::Tag(Tag::Pole(rink)));
        let all = poles.len();
        let taggers = &self.games.tag.taggers;
        poles.retain(|&pole| taggers.iter().all(|&(.., taken)| taken != Some(pole)));
        (poles, all)
    }

    /// Somebody has stepped onto a field, and plays there unless they play something already.
    pub(super) fn step_onto_field(&mut self, who: Who, rink: Rink) {
        let Who::Visitor(visit) = who else { return };
        if self.games.tag.played_by(visit).is_some() || self.games.played_by(visit).is_some() {
            return;
        }
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        self.games.tag.begin_to_play(visit, user, rink);
        self.ledger.enter(Entry::Plays(visit, true));
        self.tell_one(visit, packet::is_playing(true));

        let (free, all) = self.free_poles(rink);
        let taggers = self.games.tag.taggers_on(rink);
        let is_it = if rink == Rink::Rollers {
            (taggers == 0).then_some(None)
        } else {
            let pole = free.first().filter(|_| all > taggers);
            pole.map(|&pole| Some(pole))
        };
        self.wear_skates(visit, rink, false);
        if let Some(pole) = is_it {
            self.timetable.plan(SHOWS_AFTER, Task::Tagged(visit));
            self.games.tag.taggers.push((visit, rink, pole));
        }
    }

    /// It shows that somebody is it.
    pub(super) fn show_tagged(&mut self, visit: VisitId) {
        if let Some(rink) = self.games.tag.played_by(visit)
            && self.games.tag.is_it(visit)
        {
            self.wear_skates(visit, rink, true);
        }
    }

    /// Somebody plays tag no more.
    pub(super) fn leave_the_field(&mut self, visit: VisitId) {
        if self.games.tag.drop_out(visit) {
            self.ledger.enter(Entry::Plays(visit, false));
            self.tell_one(visit, packet::is_playing(false));
            self.give(Who::Visitor(visit), Goods::Effect, 0, None);
        }
    }

    /// Somebody takes a step. Whoever plays tag plays on if there is a field there, and is it if nobody is.
    pub(in crate::room) fn skate(&mut self, who: Who, to: Position) {
        let Who::Visitor(visit) = who else { return };
        let Some(rink) = self.games.tag.played_by(visit) else {
            return;
        };
        let field = Nature::Tag(Tag::Field(rink));
        let mut there = self.ground.arrangement.at(to);
        let is_on = there.any(|item| item.item.definition.kind.nature == field);
        drop(there);
        if !is_on {
            self.leave_the_field(visit);
        } else if self.games.tag.taggers_on(rink) == 0 {
            self.tag(rink, None, visit);
        }
    }

    /// Somebody turns to a square. If they are it, and beside it, whoever is there is it now.
    pub(in crate::room) fn reach_out(&mut self, visit: VisitId, at: Position) {
        let tag = &self.games.tag;
        let Some(rink) = tag.played_by(visit).filter(|_| tag.is_it(visit)) else {
            return;
        };
        let from = self.visitor(visit).map(|visitor| visitor.unit.position());
        if !from.is_some_and(|from| from.x.abs_diff(at.x) <= 1 && from.y.abs_diff(at.y) <= 1) {
            return;
        }
        let mut others = self.visitors.iter().filter(|other| {
            other.visit != visit
                && other.unit.position() == at
                && tag.played_by(other.visit) == Some(rink)
        });
        if let Some(other) = others.next().map(|other| other.visit) {
            self.tag(rink, Some(visit), other);
        }
    }

    /// Somebody is it from now on. Whoever was it before them stays it only while there are poles left.
    fn tag(&mut self, rink: Rink, by: Option<VisitId>, visit: VisitId) {
        let tag = &self.games.tag;
        if tag.is_it(visit) {
            return;
        }
        let tagger = by.and_then(|by| tag.taggers.iter().find(|&&(tagger, ..)| tagger == by));
        let pole = tagger.and_then(|&(.., pole)| pole);
        self.wear_skates(visit, rink, true);
        let (free, all) = self.free_poles(rink);
        if let Some(&last) = free
            .last()
            .filter(|_| all > self.games.tag.taggers_on(rink))
        {
            // They are told once more for each pole that is free.
            for _ in &free {
                self.wear_skates(visit, rink, true);
            }
            self.games.tag.taggers.push((visit, rink, Some(last)));
        } else {
            if let Some(by) = by {
                self.wear_skates(by, rink, false);
                self.games.tag.taggers.retain(|&(tagger, ..)| tagger != by);
            }
            self.games.tag.taggers.push((visit, rink, pole));
        }
        if let Some(pole) = pole {
            self.put_in(pole, "1");
            let back = Task::Clear(vec![pole], "0", true);
            self.timetable.plan(SHOWN_FOR, back);
        }
    }
}
