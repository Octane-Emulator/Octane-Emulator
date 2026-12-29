//! Teleporters, and the people who go through them.
//!
//! Two of them belong together. Whoever uses a booth steps into it, its door shuts, and they step out of the other
//! one. A tile takes whoever steps onto it, and an arrow whoever walks no further than that. The other one may be in
//! another room: where, the hotel finds out, and it is the hotel that has them go there.

mod hopper;

use self::hopper::Hop;
use super::Room;
use super::clock::Countdown;
use super::goal::Goal;
use super::ledger::Entry;
use super::visitor::{Client, VisitId, Visitor};
use super::wired::Who;
use crate::floor::{Direction, Position};
use crate::furniture::{FloorItem, ItemId, Nature, Stage, Teleporter, packet};
use crate::room::intent::Act;
use crate::walking::Status;

/// How many cycles a door shuts after somebody is in, a tile takes who has stepped on it, and an arrow does.
const DOOR_SHUTS_AFTER: u32 = 2;
const TILE_TAKES_AFTER: u32 = 2;
const ARROW_TAKES_AFTER: u32 = 1;
/// How long it takes from one booth to the other.
const IS_AWAY_FOR: u32 = 1;
/// How long until whoever has got somewhere steps out of a booth, and off a tile.
const LEAVES_BOOTH_AFTER: u32 = 2;
const LEAVES_TILE_AFTER: u32 = 1;
/// How long a teleporter flashes, and how long its door stays open.
pub(super) const FLASHES_FOR: u32 = 2;

/// Where a teleporter leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    /// Nowhere that whoever has asked may go.
    Nowhere,
    /// Somewhere that they may not go. It takes a hopper a while to find out.
    Barred,
    /// To another in the room.
    Here(ItemId),
    /// To another room, where the hotel has them go once they set off.
    Away,
}

/// Whoever is on their way through a teleporter.
#[derive(Debug)]
pub(super) struct Journey {
    visit: VisitId,
    /// The teleporter they are in, or are to step into.
    by: ItemId,
    step: Step,
    left: Countdown,
}

/// How far they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// They step into a booth that is open.
    Entering(Position),
    /// They are in.
    Inside,
    /// They are about to be away. `None` as long as it is not known where to.
    Leaving(Option<Lead>),
    /// They are at the other one, and have not stepped out.
    Arrived,
    /// They step out.
    SteppingOut(Position),
    /// They are in a hopper, or before it.
    Hop(Hop),
    /// The hotel has them go to another room.
    Gone,
}

fn teleporter(item: &FloorItem) -> Option<Teleporter> {
    match item.item.definition.kind.nature {
        Nature::Teleporter(which) => Some(which),
        _ => None,
    }
}

/// How high somebody stands who comes out of a teleporter, and which way they face, given how high the square is.
fn stance(item: &FloorItem, square: f64) -> (f64, Direction) {
    if teleporter(item) == Some(Teleporter::Arrow) {
        // It points the other way than it is turned.
        (item.top(), item.rotation.opposite())
    } else if teleporter(item).is_some_and(Teleporter::is_hopper) {
        (item.z, item.rotation)
    } else {
        (square, item.rotation)
    }
}

impl<C: Client> Room<C> {
    fn traveller(&mut self, visit: VisitId) -> Option<&mut Visitor<C>> {
        self.visitors.iter_mut().find(|v| v.visit == visit)
    }

    pub(super) fn teleporter_of(&self, id: ItemId) -> Option<Teleporter> {
        self.ground.arrangement.floor_item(id).and_then(teleporter)
    }

    /// Somebody uses a booth. If they are not before it they walk there first.
    pub(super) fn board(&mut self, visit: VisitId, id: ItemId) {
        if self.rides(visit) {
            return;
        }
        if let Some(which) = self.teleporter_of(id).filter(|which| which.is_hopper()) {
            return self.use_hopper(visit, id, which);
        }
        let Some(booth) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let has_door = match teleporter(booth) {
            Some(Teleporter::Booth | Teleporter::Tile) => true,
            Some(Teleporter::ClubTile) => self.is_in_club(visit),
            _ => false,
        };
        let at = booth.position;
        let before = self.ground.layout.step(at, booth.rotation, 0);
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let from = visitor.unit.position();
        let may_go =
            visitor.unit.may_walk() && visitor.cycles_to_go.is_none() && !visitor.is_travelling;
        if !has_door || !may_go {
            return;
        }
        if from != at && Some(from) != before {
            if let Some(before) = before {
                self.go_and(visit, before, Act::Board(id));
            }
            return;
        }
        let is_entered =
            |journey: &Journey| journey.by == id && matches!(journey.step, Step::Entering(_));
        let is_taken = from != at && self.ground.occupied.contains(at);
        if is_taken || self.journeys.iter().any(is_entered) {
            return;
        }
        self.give_up_journey(visit);
        self.show_door(id, Stage::Open);
        if from != at
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.unit.let_across(Some(at));
            self.ground.drive(&mut visitor.unit, at);
        }
        self.set_out(visit, id, Step::Entering(at), 0);
    }

    fn set_out(&mut self, visit: VisitId, by: ItemId, step: Step, cycles: u32) {
        self.journeys.push(Journey {
            visit,
            by,
            step,
            left: Countdown::of(cycles),
        });
    }

    /// Somebody who is not in a teleporter yet lets it be.
    fn give_up_journey(&mut self, visit: VisitId) {
        while let Some(index) = self.journeys.iter().position(|j| j.visit == visit) {
            let journey = self.journeys.remove(index);
            if let Step::Entering(_) = journey.step {
                self.stay_out(&journey);
            }
        }
    }

    /// Somebody has stepped onto a teleporter, which takes them if it is one that does.
    pub(super) fn step_onto_teleporter(&mut self, who: Who, id: ItemId) {
        let (Who::Visitor(visit), Some(item)) = (who, self.ground.arrangement.floor_item(id))
        else {
            return;
        };
        let (which, at) = (teleporter(item), item.position);
        if self.rides(visit) {
            return;
        }
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if visitor.is_travelling {
            return;
        }
        let after = match which {
            Some(Teleporter::ClubTile) if !visitor.keys.is_in_club => return,
            Some(Teleporter::Tile | Teleporter::ClubTile) => {
                visitor.unit.halt();
                TILE_TAKES_AFTER
            }
            // Walking over it is not enough.
            Some(Teleporter::Arrow) if visitor.unit.goal() == at => ARROW_TAKES_AFTER,
            _ => return,
        };
        visitor.is_travelling = true;
        let had_clicked = self
            .journeys
            .iter()
            .any(|j| j.visit == visit && j.by == id && matches!(j.step, Step::Entering(_)));
        self.journeys.retain(|journey| journey.visit != visit);
        if let Some(visitor) = self.traveller(visit) {
            visitor.unit.let_across(None);
        }
        self.set_out(visit, id, Step::Inside, after);
        if had_clicked {
            self.notice_change(visit, id);
        }
    }

    /// Whether somebody is on their way into a teleporter or out of it. They do not leave by the door then.
    pub(super) fn is_in_doorway(journeys: &[Journey], visit: VisitId) -> bool {
        journeys.iter().any(|journey| journey.visit == visit)
    }

    /// Whether somebody is about to step out of a teleporter. Wired takes them nowhere then.
    pub(super) fn is_stepping_out(&self, who: Who) -> bool {
        self.journeys.iter().any(|journey| {
            Who::Visitor(journey.visit) == who
                && matches!(journey.step, Step::Arrived | Step::SteppingOut(_))
        })
    }

    /// Whether somebody is on their way through a teleporter.
    pub(super) fn is_in_use(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.floor_item(id);
        item.is_some_and(|item| item.item.stage != Stage::Untouched)
            || self.journeys.iter().any(|journey| journey.by == id)
    }

    /// Where somebody comes in who comes by a teleporter: on it, if it is here.
    pub(super) fn landing_on(&self, id: ItemId) -> Option<(Position, f64, Direction)> {
        let item = self.ground.arrangement.floor_item(id)?;
        teleporter(item)?;
        let square = self.ground.layout.tile(item.position)?.stack_height();
        let (height, facing) = stance(item, square);
        Some((item.position, height, facing))
    }

    /// Where somebody stands who comes to be where a teleporter is without coming out of it.
    pub(super) fn landing_at(&self, id: ItemId) -> Option<(Position, f64, Direction)> {
        let item = self.ground.arrangement.floor_item(id)?;
        teleporter(item)?;
        let height = self.ground.layout.tile(item.position)?.stack_height();
        Some((item.position, height, item.rotation))
    }

    /// A teleporter flashes, for somebody comes in by it. They step out of it if it is no arrow.
    pub(super) fn come_out(&mut self, visit: VisitId, id: ItemId) {
        if self.is_hopper(id) {
            return self.come_out_of_hopper(visit, id);
        }
        self.flare(id, false);
        let item = self.ground.arrangement.floor_item(id);
        let after = match item.and_then(teleporter) {
            Some(Teleporter::Booth) => LEAVES_BOOTH_AFTER,
            Some(Teleporter::Tile | Teleporter::ClubTile) => LEAVES_TILE_AFTER,
            _ => {
                self.shut_later(id, FLASHES_FOR);
                return;
            }
        };
        if let Some(visitor) = self.traveller(visit) {
            visitor.is_travelling = true;
        }
        self.set_out(visit, id, Step::Arrived, after);
    }

    /// Lets time go by for everybody on their way through a teleporter.
    pub(super) fn run_journeys(&mut self, cycles: u32) {
        let mut under_way = Vec::new();
        for journey in std::mem::take(&mut self.journeys) {
            under_way.extend(self.travel_on(journey, cycles));
        }
        // Whoever has set out meanwhile, because of what wired made of this.
        under_way.append(&mut self.journeys);
        self.journeys = under_way;
    }

    fn travel_on(&mut self, mut journey: Journey, cycles: u32) -> Option<Journey> {
        let is_due = journey.left.pass(cycles);
        if self.visitor(journey.visit).is_none() {
            if self.is_hopper(journey.by) && journey.step != Step::Gone {
                // It only sees that when it is its turn.
                if !is_due {
                    return Some(journey);
                }
                self.reset_hopper(journey.by);
                return None;
            }
            // They have left. Behind whoever has gone where it leads it shuts by itself.
            if journey.step != Step::Gone {
                self.shut_door(journey.by);
            }
            return None;
        }
        match journey.step {
            Step::Entering(at) => return self.step_in(journey, at),
            Step::Inside if is_due => return self.take_in(journey),
            Step::Leaving(Some(lead)) if is_due => return self.take_off(journey, lead),
            Step::Arrived if is_due => return self.step_out(journey),
            Step::Hop(hop) if is_due => return self.hop_on(journey, hop),
            Step::SteppingOut(to) => {
                let unit = &self.visitor(journey.visit)?.unit;
                let is_moving = unit.path().next().is_some() || unit.status(Status::Move).is_some();
                if unit.position() == to || unit.goal() != to || !is_moving {
                    return None;
                }
            }
            Step::Inside | Step::Leaving(_) | Step::Arrived | Step::Hop(_) | Step::Gone => {}
        }
        Some(journey)
    }

    fn step_in(&mut self, mut journey: Journey, at: Position) -> Option<Journey> {
        let booth = self.ground.arrangement.floor_item(journey.by);
        let is_there = booth.is_some_and(|booth| booth.position == at);
        let visit = journey.visit;
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit)?;
        let unit = &mut visitor.unit;
        let is_moving = unit.path().next().is_some() || unit.status(Status::Move).is_some();
        if is_there && unit.position() == at {
            unit.let_across(None);
            visitor.is_travelling = true;
            journey.step = Step::Inside;
            journey.left = Countdown::of(DOOR_SHUTS_AFTER);
            self.notice_change(visit, journey.by);
            Some(journey)
        } else if is_there && unit.goal() == at && is_moving {
            Some(journey)
        } else {
            self.stay_out(&journey);
            None
        }
    }

    /// Somebody has not got into a booth.
    fn stay_out(&mut self, journey: &Journey) {
        if let Some(visitor) = self.traveller(journey.visit) {
            visitor.unit.let_across(None);
        }
        self.shut_door(journey.by);
    }

    /// Somebody has been in long enough: the door shuts, and it is looked up where they go.
    fn take_in(&mut self, mut journey: Journey) -> Option<Journey> {
        let Some(item) = self.ground.arrangement.floor_item(journey.by).cloned() else {
            self.let_go(journey.visit);
            return None;
        };
        let which = teleporter(&item);
        let visitor = self
            .visitors
            .iter_mut()
            .find(|v| v.visit == journey.visit)?;
        let is_on_it = visitor.unit.position() == item.position;
        if which == Some(Teleporter::Arrow) {
            if !is_on_it {
                visitor.is_travelling = false;
                return None;
            }
        } else {
            if !is_on_it {
                self.put(
                    journey.visit,
                    item.position,
                    item.z,
                    item.rotation.opposite(),
                );
            }
            let now = self.wired.now();
            let record = self.traveller(journey.visit).and_then(|visitor| {
                visitor.unit.clear_status(Status::Move);
                visitor.unit.report(now)
            });
            if let Some(record) = record {
                self.tell(super::packet::user_status(&[record]));
            }
            self.ground
                .arrangement
                .set_stage(journey.by, Stage::Untouched);
            self.show_anew(journey.by);
        }
        let Some(other) = item.item.leads_to else {
            return self.go_nowhere(journey);
        };
        let is_here = self.ground.arrangement.floor_item(other).is_some();
        if !is_here {
            self.ledger.enter(Entry::Boarded(journey.visit, journey.by));
        }
        let lead = is_here.then_some(Lead::Here(other));
        journey.step = Step::Leaving(lead);
        if which != Some(Teleporter::Booth) {
            // These take no time over it.
            return match lead {
                Some(lead) => self.take_off(journey, lead),
                None => Some(journey),
            };
        }
        journey.left = Countdown::of(IS_AWAY_FOR);
        Some(journey)
    }

    /// The hotel has found out where a teleporter leads that somebody is in.
    pub(super) fn lead(&mut self, visit: VisitId, lead: Lead) {
        let Some(index) = self.journeys.iter().position(|j| j.visit == visit) else {
            return;
        };
        let is_awaited = |step| matches!(step, Step::Leaving(None) | Step::Gone);
        if self.journeys.get(index).is_none_or(|j| !is_awaited(j.step)) {
            return;
        }
        let mut journey = self.journeys.remove(index);
        if self.is_hopper(journey.by) {
            let journey = self.lead_hopper(journey, lead);
            self.journeys.push(journey);
        } else if matches!(lead, Lead::Nowhere | Lead::Barred) {
            let stepping_out = self.go_nowhere(journey);
            self.journeys.extend(stepping_out);
        } else {
            journey.step = Step::Leaving(Some(lead));
            self.journeys.push(journey);
        }
    }

    /// There is nowhere to go: whoever is in a booth steps out again.
    fn go_nowhere(&mut self, journey: Journey) -> Option<Journey> {
        let item = self.ground.arrangement.floor_item(journey.by);
        if item.and_then(teleporter) == Some(Teleporter::Arrow) {
            self.let_go(journey.visit);
            return None;
        }
        self.step_out(journey)
    }

    fn take_off(&mut self, mut journey: Journey, lead: Lead) -> Option<Journey> {
        if self.is_hopper(journey.by) {
            return Some(self.leave_hopper(journey, lead));
        }
        let to = match lead {
            Lead::Nowhere | Lead::Barred => return self.go_nowhere(journey),
            Lead::Away => {
                self.flare(journey.by, false);
                self.shut_later(journey.by, FLASHES_FOR);
                self.ledger.enter(Entry::Departed(journey.visit));
                journey.step = Step::Gone;
                return Some(journey);
            }
            Lead::Here(to) => to,
        };
        let from = self.ground.arrangement.floor_item(journey.by);
        let from = from.and_then(teleporter);
        let Some((at, height, facing)) = self.landing_on(to) else {
            return self.go_nowhere(journey);
        };
        self.flare(journey.by, false);
        self.shut_later(journey.by, FLASHES_FOR);
        self.put(journey.visit, at, height, facing);
        self.flare(to, from != Some(Teleporter::Arrow));
        // An arrow only counts that leads to another room.
        if from != Some(Teleporter::Arrow) {
            self.strive(journey.visit, Goal::UseTeleporter);
        }
        if from == Some(Teleporter::Arrow) {
            self.shut_later(to, FLASHES_FOR);
            self.let_go(journey.visit);
            return None;
        }
        journey.by = to;
        journey.step = Step::Arrived;
        journey.left = Countdown::of(
            if matches!(from, Some(Teleporter::Tile | Teleporter::ClubTile)) {
                LEAVES_TILE_AFTER
            } else {
                LEAVES_BOOTH_AFTER
            },
        );
        Some(journey)
    }

    /// The door opens, and whoever is in steps out. They are free to go anywhere from now on.
    fn step_out(&mut self, mut journey: Journey) -> Option<Journey> {
        self.let_go(journey.visit);
        let item = self.ground.arrangement.floor_item(journey.by)?;
        let before = self.ground.layout.step(item.position, item.rotation, 0);
        if let Some(before) = before {
            let visit = journey.visit;
            let visitor = self.visitors.iter_mut().find(|v| v.visit == visit)?;
            self.ground.drive(&mut visitor.unit, before);
        }
        self.ground.arrangement.set_stage(journey.by, Stage::Open);
        self.show_anew(journey.by);
        self.shut_later(journey.by, FLASHES_FOR);
        journey.step = Step::SteppingOut(before?);
        Some(journey)
    }

    fn let_go(&mut self, visit: VisitId) {
        if let Some(visitor) = self.traveller(visit) {
            visitor.is_travelling = false;
        }
    }

    /// Puts somebody on a square. Nobody counts that as a step.
    fn put(&mut self, visit: VisitId, at: Position, height: f64, facing: Direction) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let from = visitor.unit.position();
        visitor.unit.place(at, height);
        visitor.unit.turn_to(facing);
        self.ground.occupied.remove(from);
        self.ground.occupied.insert(at);
    }

    /// A teleporter flashes. It is told of as if it were new, or just its state.
    fn flare(&mut self, id: ItemId, is_anew: bool) {
        if is_anew {
            self.ground.arrangement.set_stage(id, Stage::Busy);
            self.show_anew(id);
        } else {
            self.show_door(id, Stage::Busy);
        }
    }

    /// The door of a teleporter shuts, or it flashes no more.
    pub(super) fn shut_door(&mut self, id: ItemId) {
        self.show_door(id, Stage::Untouched);
    }

    fn show_door(&mut self, id: ItemId, stage: Stage) {
        self.ground.arrangement.set_stage(id, stage);
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let shown = match stage {
            Stage::Open => "1",
            Stage::Busy => "2",
            _ => "0",
        };
        self.tell(if item.item.limited.is_some() {
            packet::floor_item_changed(item)
        } else {
            packet::item_state(id, shown)
        });
    }

    /// These teleporters lead nowhere from now on.
    pub(super) fn unlink(&mut self, items: &[ItemId]) {
        for &item in items {
            self.ground.arrangement.link(item, None);
        }
    }

    /// Somebody has two teleporters lead to each other, which have to be theirs. What is only there for as long as the
    /// room is open leads nowhere.
    pub(super) fn relink(&mut self, visit: VisitId, one: ItemId, other: ItemId) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let may_link = |id| {
            let item = self.ground.arrangement.floor_item(id);
            item.is_some_and(|item| {
                let is_one = teleporter(item).is_some_and(|which| {
                    !matches!(which, Teleporter::Arrow | Teleporter::Linker) && !which.is_hopper()
                });
                is_one && item.item.owner.id == user && !id.is_passing() && !self.is_in_use(id)
            })
        };
        if one != other && may_link(one) && may_link(other) {
            self.ledger.enter(Entry::Relinked(visit, one, other));
        } else {
            self.tell_one(visit, packet::relinked(false));
        }
    }

    /// Two teleporters lead to each other from now on, as somebody has asked.
    pub(super) fn link(&mut self, visit: VisitId, one: ItemId, other: ItemId) {
        self.tell_one(visit, packet::relinked(true));
        for (id, to) in [(one, other), (other, one)] {
            self.ground.arrangement.link(id, Some(to));
            if let Some(item) = self.ground.arrangement.floor_item(id) {
                self.tell(packet::floor_item_changed(item));
            }
        }
    }
}
