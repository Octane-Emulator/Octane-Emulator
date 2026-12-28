//! Whoever goes along with furniture.
//!
//! What only goes up or down takes along whoever it holds up, and so does everything that stands on it.
//! What goes elsewhere leaves them where they are, unless there is an extra to say otherwise.
//!
//! Clients see them slide along with the piece. Until that is over they are not told where anybody is who
//! does: they would have them jump there.

use super::clock::pulses;
use super::event::Who;
use super::moves::{Manner, is_as_high};
use super::news::{Bent, Ride};
use crate::floor::Position;
use crate::furniture::FloorItem;
use crate::furniture::wired::{Bend, Extra, Shape};
use crate::room::visitor::Client;
use crate::room::{Room, packet};
use crate::walking::{IN_THE_SADDLE, Status, Unit};

/// How far above or below a piece somebody may be who is said to be on it.
const REACH: f64 = 0.1;

/// How many thousandths of a second longer than they slide clients are not told where people are.
const GRACE: u32 = 250;

/// Somebody who goes along with a piece.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rider {
    pub(super) who: Who,
    /// Where they were.
    pub(super) from: (Position, f64),
    place: Place,
}

/// Where somebody is who goes along with a piece.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// On it: so far above its surface, and so many squares from its corner.
    On { above: f64, corner: (i32, i32) },
    /// On the square they are on, whatever the piece does: so far above its foot.
    Over { above: f64 },
    /// The same, on the way there. They are to come to stand at this height so far.
    Stepping { above: f64, z: f64 },
}

/// How high the surface of a piece is for somebody at some height: one that people sit or lie in has two.
fn surface(piece: &FloorItem, unit: &Unit, z: f64) -> f64 {
    if is_down(unit) {
        return piece.z;
    }
    let is_nearer_the_foot = (z - piece.z).abs() <= (z - piece.top()).abs();
    if is_for_rest(piece) && is_nearer_the_foot {
        piece.z
    } else {
        piece.top()
    }
}

fn is_down(unit: &Unit) -> bool {
    unit.status(Status::Sit).is_some() || unit.status(Status::Lay).is_some()
}

fn is_for_rest(piece: &FloorItem) -> bool {
    piece.item.definition.allows_sitting || piece.item.definition.allows_lying
}

fn covers(piece: &FloorItem, unit: &Unit) -> bool {
    piece.footprint().any(|square| square == unit.position())
}

impl Rider {
    /// Somebody who goes along on top of a piece wherever it goes.
    fn on(piece: &FloorItem, who: Who, unit: &Unit) -> Self {
        let at = unit.position();
        let from = |square: u16, corner: u16| i32::from(square) - i32::from(corner);
        Self {
            who,
            from: (at, unit.height()),
            place: Place::On {
                above: unit.height() - surface(piece, unit, unit.height()),
                corner: (from(at.x, piece.position.x), from(at.y, piece.position.y)),
            },
        }
    }

    /// Somebody who goes up and down with a piece.
    fn over(piece: &FloorItem, who: Who, unit: &Unit) -> Self {
        Self {
            who,
            from: (unit.position(), unit.height()),
            place: Place::Over {
                above: unit.height() - piece.z,
            },
        }
    }

    /// Where they come to that goes along with a piece which is here now, if they do.
    fn goes_to(&self, piece: &FloorItem, unit: &Unit) -> Option<(Position, f64)> {
        let (above, corner) = match self.place {
            Place::Over { above } => return Some((unit.position(), piece.z + above)),
            Place::Stepping { above, z } => {
                let to = piece.z + above;
                return (!is_as_high(to, z)).then_some((unit.position(), to));
            }
            Place::On { above, corner } => (above, corner),
        };
        if unit.is_walking() {
            return None;
        }
        let square = |corner: u16, by: i32| u16::try_from(i32::from(corner) + by).ok();
        let same = square(piece.position.x, corner.0)
            .zip(square(piece.position.y, corner.1))
            .map(|(x, y)| Position::new(x, y));
        // Where it has turned from under them they come to its corner.
        let to = same.filter(|&same| piece.footprint().any(|square| square == same));
        let to = to.unwrap_or(piece.position);
        Some((to, surface(piece, unit, self.from.1) + above))
    }
}

impl<C: Client> Room<C> {
    /// Everybody in the room: people, then bots, then pets.
    pub(super) fn everybody(&self) -> impl Iterator<Item = (Who, &Unit)> {
        let people = self.visitors.iter();
        let people = people.map(|v| (Who::Visitor(v.visit), &v.unit));
        let bots = self.residents.iter();
        let bots = bots.map(|r| (Who::Bot(r.bot.id), &r.unit));
        let pets = self.companions.iter();
        let pets = pets.map(|c| (Who::Pet(c.pet.id), &c.unit));
        people.chain(bots).chain(pets)
    }

    /// Whether somebody is on a piece, and not on something that lies on it.
    fn is_right_on(&self, piece: &FloorItem, unit: &Unit) -> bool {
        let top = self.ground.arrangement.top(unit.position(), None);
        let z = unit.foot();
        top.is_some_and(|top| top.item.id == piece.item.id)
            || (z - surface(piece, unit, z)).abs() <= REACH
    }

    /// Whoever an extra has go along with a piece. No pet does.
    pub(super) fn passengers(&self, manner: &Manner, piece: &FloorItem) -> Vec<Rider> {
        let Some(carries) = &manner.carries else {
            return Vec::new();
        };
        let is_taken = |who: Who, unit: &Unit| {
            !matches!(who, Who::Pet(_))
                && carries.who.has(who)
                && !unit.is_walking()
                && covers(piece, unit)
                && (carries.by_square || self.is_right_on(piece, unit))
        };
        self.everybody()
            .filter(|&(who, unit)| is_taken(who, unit))
            .map(|(who, unit)| Rider::on(piece, who, unit))
            .collect()
    }

    /// Whoever has a piece right under them, be they pets.
    pub(super) fn right_above(&self, piece: &FloorItem) -> Vec<Rider> {
        let is_above = |unit: &Unit| {
            let top = self.ground.arrangement.top(unit.position(), None);
            covers(piece, unit) && top.is_some_and(|top| top.item.id == piece.item.id)
        };
        self.everybody()
            .filter(|(_, unit)| is_above(unit))
            .map(|(who, unit)| Rider::on(piece, who, unit))
            .collect()
    }

    /// The people and bots that sit or lie in a piece.
    fn resting_in<'a>(&'a self, piece: &'a FloorItem) -> impl Iterator<Item = (Who, &'a Unit)> {
        self.everybody().filter(|(who, unit)| {
            is_for_rest(piece)
                && !matches!(who, Who::Pet(_))
                && is_down(unit)
                && !unit.is_walking()
                && covers(piece, unit)
                && self.is_right_on(piece, unit)
        })
    }

    /// Whoever else is on a piece, be they about to go or about to get there. `foot` is what they go up and
    /// down with.
    fn standing_on(&self, piece: &FloorItem, foot: &FloorItem) -> Vec<Rider> {
        let is_held_up = |who: Who, unit: &Unit| match who {
            // It goes along with whoever is on it.
            Who::Pet(_) if unit.is_ridden() => false,
            Who::Pet(_) => {
                let top = self.ground.arrangement.top(unit.position(), None);
                top.is_some_and(|top| top.item.id == piece.item.id)
            }
            Who::Visitor(_) | Who::Bot(_) => {
                !(is_for_rest(piece) && is_down(unit)) && self.is_right_on(piece, unit)
            }
        };
        let rider = |(who, unit): (Who, &Unit)| {
            let rider = Rider::over(foot, who, unit);
            if unit.status(Status::Move).is_none() {
                return rider;
            }
            let left = unit.announced_position();
            let tile = self.ground.layout.tile(left);
            Rider {
                from: (left, tile.map_or(unit.height(), |tile| tile.stack_height())),
                place: Place::Stepping {
                    above: unit.height() - foot.z,
                    z: unit.height(),
                },
                ..rider
            }
        };
        self.everybody()
            .filter(|&(who, unit)| covers(piece, unit) && is_held_up(who, unit))
            .map(rider)
            .collect()
    }

    /// Whoever goes along with a piece that stays on its square, and with what stands on it.
    ///
    /// Those who sit are told of first, unless clients know already: for as long as they go along with it
    /// nobody would learn that they do.
    pub(super) fn holds_up(&mut self, piece: &FloorItem, pile: &[FloorItem]) -> Vec<Rider> {
        let on_it = self.resting_in(piece);
        let mut riders: Vec<Rider> = on_it
            .map(|(who, unit)| Rider::on(piece, who, unit))
            .collect();
        let mut resting: Vec<Who> = riders.iter().map(|rider| rider.who).collect();
        let mut others = self.standing_on(piece, piece);
        for upper in pile {
            for (who, unit) in self.resting_in(upper) {
                resting.push(who);
                others.push(Rider::over(piece, who, unit));
            }
            others.extend(self.standing_on(upper, piece));
        }
        for other in others {
            if riders.iter().all(|rider| rider.who != other.who) {
                riders.push(other);
            }
        }

        let now = self.wired.seen();
        let mut records = Vec::new();
        for who in resting {
            records.extend(self.unit_of_mut(who).and_then(|unit| unit.report(now)));
        }
        if !records.is_empty() {
            self.tell(packet::user_status(&records));
        }
        riders
    }

    /// Takes everybody along with a piece that has got where it goes, in so many thousandths of a second.
    /// If it jumps they do too.
    pub(super) fn take_along(
        &mut self,
        riders: &[Rider],
        piece: &FloorItem,
        manner: &Manner,
        pace: u16,
        jump: i16,
    ) {
        let goes = |rider: &Rider| {
            let unit = self.unit_of(rider.who)?;
            Some((*rider, rider.goes_to(piece, unit)?))
        };
        let along: Vec<_> = riders.iter().filter_map(goes).collect();
        for (rider, (to, z)) in along {
            if manner.is_still {
                self.put_along(&rider, to, z);
            } else {
                if jump != 0
                    && let Some(unit) = self.unit_of(rider.who)
                {
                    let bend = Bend {
                        shape: Shape::Jump,
                        amount: jump,
                        beyond: 0,
                    };
                    let unit = unit.id();
                    self.wired.news.bend(Bent::Somebody(unit), bend);
                }
                self.slide_along(&rider, to, z, pace);
            }
        }
    }

    /// Has somebody slide along with a piece.
    fn slide_along(&mut self, rider: &Rider, to: Position, z: f64, pace: u16) {
        let least = u32::from(pace.max(Extra::USUAL_PACE));
        let until = self.wired.seen() + pulses(least + GRACE);
        let is_stepping = matches!(rider.place, Place::Stepping { .. });
        let Some(unit) = self.unit_of_mut(rider.who) else {
            return;
        };
        let ride = Ride {
            unit: unit.id(),
            from: rider.from,
            to: (to, z),
            body: unit.body(),
            head: unit.head(),
            walks: is_stepping,
            pace,
        };
        if is_stepping {
            unit.step_higher(z);
        } else {
            unit.hold_back(until);
            self.ride(rider.who, to, z);
        }
        let horse = match rider.who {
            Who::Visitor(visit) => self.horse_of(visit),
            _ => None,
        };
        if let Some(horse) = horse {
            let under = |(at, z): (Position, f64)| (at, z - IN_THE_SADDLE);
            let (from, to) = (under(ride.from), under(ride.to));
            let unit = horse.unit.id();
            self.wired.news.ride(Ride {
                unit,
                from,
                to,
                ..ride
            });
        }
        self.wired.news.ride(ride);
    }

    /// Has somebody be where a piece has gone, without anything sliding.
    fn put_along(&mut self, rider: &Rider, to: Position, z: f64) {
        let now = self.wired.seen();
        let is_stepping = matches!(rider.place, Place::Stepping { .. });
        if is_stepping {
            if let Some(unit) = self.unit_of_mut(rider.who) {
                unit.step_higher(z);
                unit.tell_again();
            }
        } else {
            self.ride(rider.who, to, z);
            if let Some(unit) = self.unit_of_mut(rider.who) {
                unit.is_up_to_date();
            }
        }

        let mut records = Vec::new();
        if let Who::Visitor(visit) = rider.who
            && !is_stepping
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
            && is_down(&visitor.unit)
        {
            // It is the seat they are in that says how they sit.
            self.ground.settle(&mut visitor.unit);
            records.push(visitor.unit.report(now));
        }
        records.push(
            self.unit_of_mut(rider.who)
                .and_then(|unit| unit.report(now)),
        );
        for record in records.into_iter().flatten() {
            self.tell(packet::user_status(&[record]));
        }
    }

    /// Puts somebody somewhere with what they are on.
    pub(in crate::room) fn ride(&mut self, who: Who, to: Position, z: f64) {
        self.rollers.carry(who);
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        let from = unit.position();
        unit.ride(to, z);
        self.ground.occupied.remove(from);
        self.ground.occupied.insert(to);
        if let Who::Bot(id) = who
            && let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == id)
        {
            resident.home = to;
        }
    }
}
