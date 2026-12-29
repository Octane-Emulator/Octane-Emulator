//! What people get further with by what they do.
//!
//! A room knows that somebody has scored or that a crab is fed, and not what a hotel makes of it. It says so by
//! [`Entry::Feat`], and the hotel knows how far they are and what they get for it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::Room;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::furniture::{Item, ItemId, Nature, Rink, Tag, Tread};

/// How much further somebody gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// By so much.
    By(i32),
    /// Up to so much, if they are not that far.
    UpTo(i32),
}

/// Something somebody has done that is counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feat {
    /// Who. They need not be in the room, or in the hotel at all.
    pub user: i32,
    /// What it counts for, by its name in the emulator.
    pub name: Cow<'static, str>,
    /// How much.
    pub step: Step,
    /// Whether it waits for them if they are not in the hotel. It is lost otherwise.
    pub waits: bool,
}

/// What a hotel has settled about what is counted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FeatRules {
    /// What it counts for to work out on some equipment for a while, by the name of that.
    pub workouts: BTreeMap<String, String>,
    /// Whether owners get further by having others in their rooms.
    pub counts_hosting: bool,
}

/// How long somebody has to work out for it to count, in seconds.
const WORKS_OUT_FOR: i32 = 120;

/// How many cycles go by until it is counted again who is in the room.
const HOSTS_FOR: u32 = 121;

/// What the room has to remember to count it.
#[derive(Debug, Default)]
pub(super) struct Tally {
    /// Who works out, on what, and since when.
    workouts: Vec<(VisitId, ItemId, i32)>,
    /// Who is on which piece of a rink, and since when.
    skaters: Vec<(VisitId, ItemId, i32)>,
    /// For how many cycles it has not been counted who is here.
    hosted_for: u32,
}

/// What it counts for to skate for a minute.
const fn skating(rink: Rink) -> Option<&'static str> {
    match rink {
        Rink::Grass => None,
        Rink::Ice => Some("TagC"),
        Rink::Rollers => Some("RbTagC"),
    }
}

/// What it counts for the owner of a room to have some of these in it.
fn building_with(item: &Item) -> Option<&'static str> {
    let kind = &item.definition.kind;
    Some(match kind.nature {
        Nature::BlackHole => "RoomDecoHoleFurniCount",
        Nature::Tag(Tag::Field(Rink::Grass)) => "RbBunnyTag",
        Nature::Tag(Tag::Field(Rink::Ice)) => "TagA",
        Nature::Tag(Tag::Field(Rink::Rollers)) => "RbTagA",
        _ if kind.tread == Tread::Slope => "snowBoardBuild",
        _ => return None,
    })
}

fn up_to(number: usize) -> Step {
    Step::UpTo(i32::try_from(number).unwrap_or(i32::MAX))
}

impl<C> Room<C> {
    /// Somebody has done something, wherever they are by now.
    pub(super) fn feat(&self, user: i32, name: impl Into<Cow<'static, str>>, step: Step) {
        if matches!(step, Step::By(times) if times <= 0) {
            return;
        }
        self.ledger.enter(Entry::Feat(Feat {
            user,
            name: name.into(),
            step,
            waits: true,
        }));
    }

    /// Somebody has done something, or had it done, which only counts if they are in the hotel.
    pub(super) fn feat_if_here(&self, user: i32, name: &'static str, times: i32) {
        if times <= 0 {
            return;
        }
        self.ledger.enter(Entry::Feat(Feat {
            user,
            name: name.into(),
            step: Step::By(times),
            waits: false,
        }));
    }

    /// Somebody in the room has done something so many times.
    pub(super) fn feat_of(&self, visit: VisitId, name: impl Into<Cow<'static, str>>, times: i32) {
        if let Some(visitor) = self.visitors.iter().find(|v| v.visit == visit) {
            self.feat(visitor.profile.id, name, Step::By(times));
        }
    }
}

impl<C: Client> Room<C> {
    /// Something has been put in the room. It counts how much there is of whoever that belongs to, how many different
    /// things, and for the owner of the room how many of some there are.
    pub(super) fn count_furniture(&self, item: &Item) {
        let owner = item.owner.id;
        let theirs = || self.furniture().filter(|item| item.owner.id == owner);
        let kinds: BTreeSet<i32> = theirs().map(|item| item.definition.id).collect();
        self.feat(owner, "RoomDecoFurniCount", up_to(theirs().count()));
        self.feat(owner, "RoomDecoFurniTypeCount", up_to(kinds.len()));
        self.count_building(item);
    }

    /// Something has been put in the room, whose owner has so many of it if it is of what counts for them.
    pub(super) fn count_building(&self, item: &Item) {
        if let Some(name) = building_with(item) {
            let alike = self.furniture();
            let alike = alike.filter(|other| building_with(other) == Some(name));
            self.feat(self.settings.owner.id, name, up_to(alike.count()));
        }
    }

    fn furniture(&self) -> impl Iterator<Item = &Item> {
        let arrangement = &self.ground.arrangement;
        let floor = arrangement.floor_items().map(|item| &item.item);
        floor.chain(arrangement.wall_items().map(|item| &item.item))
    }

    /// Lets some cycles go by for what is counted by time.
    pub(super) fn run_tally(&mut self, cycles: u32) {
        self.count_workouts();
        if !self.settings.gear.feats.counts_hosting {
            return;
        }
        self.tally.hosted_for = self.tally.hosted_for.saturating_add(cycles);
        if self.tally.hosted_for >= HOSTS_FOR {
            self.tally.hosted_for = 0;
            let owner = self.settings.owner.id;
            let guests = self.visitors.iter().filter(|v| v.profile.id != owner);
            let guests = i32::try_from(guests.count()).unwrap_or(i32::MAX);
            if guests > 0 {
                self.feat(owner, "RoomDecoHosting", Step::By(guests));
            }
        }
    }

    /// Somebody has got onto a piece of equipment.
    pub(super) fn begin_workout(&mut self, who: Who, id: ItemId) {
        let Who::Visitor(visit) = who else { return };
        let now = self.wired.seconds();
        self.end_workout(id);
        self.tally.workouts.push((visit, id, now));
    }

    /// Nobody is on a piece of equipment any more.
    pub(super) fn end_workout(&mut self, id: ItemId) {
        self.tally.workouts.retain(|&(_, on, _)| on != id);
    }

    fn count_workouts(&mut self) {
        let now = self.wired.seconds();
        let mut done = Vec::new();
        for (visit, id, since) in &mut self.tally.workouts {
            if now.saturating_sub(*since) >= WORKS_OUT_FOR {
                *since = now;
                done.push((*visit, *id));
            }
        }
        for (visit, id) in done {
            let item = self.ground.arrangement.item(id);
            let names = &self.settings.gear.feats.workouts;
            let name = item.and_then(|item| names.get(&item.definition.name));
            if let Some(name) = name.filter(|name| !name.is_empty()) {
                self.feat_of(visit, name.clone(), 1);
            }
        }
    }

    /// Somebody is on a piece of a rink.
    pub(super) fn begin_skating(&mut self, who: Who, id: ItemId, rink: Rink) {
        if let Who::Visitor(visit) = who
            && skating(rink).is_some()
        {
            let now = self.wired.seconds();
            self.tally
                .skaters
                .retain(|&(other, on, _)| other != visit || on != id);
            self.tally.skaters.push((visit, id, now));
        }
    }

    /// Somebody is off a piece of a rink, and the hotel hears for how many seconds they were on it.
    pub(super) fn end_skating(&mut self, who: Who, id: ItemId, rink: Rink) {
        let Who::Visitor(visit) = who else { return };
        let skaters = &mut self.tally.skaters;
        let place = skaters
            .iter()
            .position(|&(other, on, _)| other == visit && on == id);
        let Some((.., since)) = place.map(|place| skaters.remove(place)) else {
            return;
        };
        let seconds = self.wired.seconds().saturating_sub(since);
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        if let Some((user, name)) = user.zip(skating(rink)).filter(|_| seconds > 0) {
            self.ledger.enter(Entry::Skated(user, name, seconds));
        }
    }

    /// Somebody has left the room, and does nothing in it any more.
    pub(super) fn forget_feats(&mut self, visit: VisitId) {
        self.tally.workouts.retain(|&(other, ..)| other != visit);
        self.tally.skaters.retain(|&(other, ..)| other != visit);
    }
}
