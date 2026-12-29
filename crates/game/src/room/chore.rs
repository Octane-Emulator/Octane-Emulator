//! Furniture at work: dice that roll, wheels that spin, machines that hand something out.
//!
//! What takes a while is a chore, and is done some cycles later. A piece that has been picked up in the
//! meantime is not at work any more.

use super::Room;
use super::adorning::Objection;
use super::clock::{Countdown, seconds};
use super::curios::LOADED;
use super::goal::Goal;
use super::intent::Act;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use super::wired::{Cause, Event, Who};
use crate::floor::{Direction, Position};
use crate::furniture::{
    Conduct, FloorItem, Gate, Goods, ItemId, Nature, Reach, Stage, WallItem, packet,
};
use crate::walking::Status;

/// The state of a dice that rolls and of a wheel that spins.
const ROLLING: &str = "-1";
/// The state of something that is at rest, and of something that is at work.
const RESTING: &str = "0";
const WORKING: &str = "1";

/// How many thousandths of a second a cycle takes.
const CYCLE: u32 = 500;

/// How long dice roll, and wheels spin.
const ROLLS_FOR: u32 = cycles(1500);
const SPINS_FOR: u32 = cycles(3000);
/// How long a machine takes to hand something out, how long one that is empty takes to find out, and how long
/// it is at work altogether.
const HANDS_OUT_AFTER: u32 = cycles(1250);
const IS_EMPTY_AFTER: u32 = cycles(1000);
const VENDS_FOR: u32 = cycles(1500);
/// How long something that hands things out at once is shown to be at work.
const SERVES_FOR: u32 = cycles(500);
/// How long an effect from a machine lasts.
const GLOWS_FOR: u32 = seconds(31);

/// Whoever wears this and sits on the floor has the colour behind the room run through all there are.
const ENCHANTED: i32 = 1337;
/// How many colours follow the first.
const COLOURS: u16 = 1000;

/// So many thousandths of a second in cycles: as many as begin in them.
pub(super) const fn cycles(thousandths: u32) -> u32 {
    thousandths.div_ceil(CYCLE)
}

/// Something that somebody does with a piece of furniture other than using it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handling {
    /// They roll a dice.
    Roll,
    /// They put a dice back.
    PutBack,
    /// They spin a wheel.
    Spin,
    /// They have it come to be in any of its states.
    Shuffle,
    /// They want to be let through a gate.
    PassThrough,
}

/// Something a piece of furniture is busy with.
#[derive(Debug)]
pub(super) struct Chore {
    item: ItemId,
    task: Task,
    left: Countdown,
}

/// What there is to do once the time is up.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Task {
    /// It comes to rest with one of its sides up.
    ComeToRest,
    /// It comes to be in this state.
    Become(String),
    /// It goes out.
    GoOut,
    /// It has said what it had to say.
    FallSilent,
    /// It is loaded again.
    Reload,
    /// It is empty, and goes.
    ClearAway,
    /// It hands something out to whom has asked for it.
    HandOut(VisitId),
    /// It is done.
    Finish,
    /// It is a teleporter, and its door shuts.
    Shut,
    /// It is a gate, and shuts if nobody is on it.
    ShutGate,
    /// It gives something to somebody, if they are still on it.
    Offer(Who),
    /// It takes the next colour, and so many others after it.
    Colour(u8, u16),
}

impl<C: Client> Room<C> {
    /// Somebody does something with a piece of furniture.
    pub(super) fn handle(&mut self, visit: VisitId, id: ItemId, handling: Handling) {
        match handling {
            Handling::Roll => self.roll(visit, id),
            Handling::PutBack => self.put_back(visit, id),
            Handling::Spin => {
                self.spin(visit, id);
            }
            Handling::Shuffle => self.shuffle(visit, id),
            Handling::PassThrough => self.pass_through(visit, id),
        }
    }

    /// Whether a piece is busy with something.
    fn is_at_work(&self, id: ItemId) -> bool {
        self.wired.is_rolling(id) || self.chores.iter().any(|chore| chore.item == id)
    }

    fn plan(&mut self, item: ItemId, task: Task, cycles: u32) {
        self.chores.push(Chore {
            item,
            task,
            left: Countdown::of(cycles),
        });
    }

    /// A piece is gone from where it was, and leaves whatever it was busy with.
    pub(super) fn stop_work(&mut self, id: ItemId) {
        let is_talking = |chore: &Chore| chore.item == id && chore.task == Task::FallSilent;
        if self.chores.iter().any(is_talking) {
            self.ground.arrangement.set_state(id, RESTING.to_owned());
        }
        self.chores.retain(|chore| chore.item != id);
        self.locks.remove(&id);
        self.close_passage(id);
        if self.teleporter_of(id).is_some() {
            self.ground.arrangement.set_stage(id, Stage::Untouched);
        }
    }

    /// Whether somebody is to have more of the colour behind the room than others.
    pub(super) fn is_enchanted(&self, visit: VisitId) -> bool {
        self.visitor(visit).is_some_and(|visitor| {
            visitor.unit.rests_by_choice() && visitor.bearing.effect() == ENCHANTED
        })
    }

    /// The colour behind the room begins to change, and goes on for some eight minutes.
    pub(super) fn run_through_colours(&mut self, id: ItemId) {
        self.take_colour(id, 0, COLOURS);
    }

    fn take_colour(&mut self, id: ItemId, hue: u8, left: u16) {
        let arrangement = &mut self.ground.arrangement;
        arrangement.set_state(id, format!("1:{hue}:126:126"));
        self.show_anew(id);
        if let Some(item) = self.ground.arrangement.item(id).cloned() {
            self.heed(&item);
        }
        if let Some(left) = left.checked_sub(1) {
            self.plan(id, Task::Colour(hue.wrapping_add(1), left), cycles(500));
        }
    }

    /// A tile that has given an effect goes out in a moment.
    pub(super) fn go_out_later(&mut self, id: ItemId) {
        self.plan(id, Task::GoOut, cycles(500));
    }

    /// Something that has begun to talk is done with it in two seconds.
    pub(super) fn fall_silent_later(&mut self, id: ItemId) {
        self.plan(id, Task::FallSilent, cycles(2000));
    }

    /// Fireworks are ready to go off again after so many milliseconds.
    pub(super) fn reload_later(&mut self, id: ItemId, after: u32) {
        self.plan(id, Task::Reload, cycles(after));
    }

    /// An empty box goes in a moment.
    pub(super) fn clear_away_later(&mut self, id: ItemId) {
        self.plan(id, Task::ClearAway, cycles(500));
    }

    /// The door of a teleporter shuts after some cycles.
    pub(super) fn shut_later(&mut self, id: ItemId, cycles: u32) {
        self.plan(id, Task::Shut, cycles);
    }

    /// A gate shuts a while after somebody has stepped off it.
    pub(super) fn shut_gate_later(&mut self, id: ItemId, gate: Gate) {
        let after = match gate {
            Gate::Guild => cycles(500),
            Gate::Club | Gate::Costume => cycles(1000),
        };
        self.plan(id, Task::ShutGate, after);
    }

    /// Whether somebody is on the square a piece has its corner on, or on one beside it.
    pub(super) fn is_near(&self, visit: VisitId, id: ItemId) -> bool {
        let item = self.ground.arrangement.floor_item(id);
        item.zip(self.visitor(visit))
            .is_some_and(|(item, visitor)| {
                let (one, other) = (item.position, visitor.unit.position());
                one.x.abs_diff(other.x) <= 1 && one.y.abs_diff(other.y) <= 1
            })
    }

    /// A dice that somebody may touch: they are beside it, and nothing in the room forbids it.
    fn dice(&self, visit: VisitId, id: ItemId) -> Option<&FloorItem> {
        let arrangement = &self.ground.arrangement;
        let dice = arrangement.floor_item(id)?;
        let is_dice = dice.item.definition.kind.conduct == Conduct::Roll;
        let may_touch =
            is_dice && self.is_near(visit, id) && !arrangement.stops_dice() && !self.is_at_work(id);
        may_touch.then_some(dice)
    }

    fn roll(&mut self, visit: VisitId, id: ItemId) {
        if self.dice(visit, id).is_none() {
            return;
        }
        self.ground.arrangement.set_state(id, ROLLING.to_owned());
        self.show_state(id);
        self.plan(id, Task::ComeToRest, ROLLS_FOR);
        self.notice_change(visit, id);
    }

    /// Has a dice roll that wired throws. Nobody has to be near it, and wired sees to it that it comes to rest, for what
    /// goes off at the very moment it does may throw it again.
    pub(super) fn roll_by_wired(&mut self, id: ItemId) {
        let arrangement = &self.ground.arrangement;
        let dice = arrangement.floor_item(id);
        let dice = dice.filter(|dice| dice.item.definition.kind.conduct == Conduct::Roll);
        let Some(dice) = dice else {
            return;
        };
        let is_limited = dice.item.limited.is_some();
        let squares: Vec<Position> = dice.footprint().collect();
        if arrangement.stops_dice() || self.is_at_work(id) {
            return;
        }
        self.ground.arrangement.set_state(id, ROLLING.to_owned());
        if is_limited {
            self.show_state(id);
        } else {
            self.show_by_wired(id);
            self.tell_heights(&squares);
        }
        self.wired.roll(id);
    }

    fn put_back(&mut self, visit: VisitId, id: ItemId) {
        if self.dice(visit, id).is_some() {
            self.ground.arrangement.set_state(id, RESTING.to_owned());
            self.save(id);
            self.show_anew(id);
            return;
        }
        let arrangement = &self.ground.arrangement;
        if let Some(item) = arrangement.item(id).filter(|_| !arrangement.stops_dice())
            && item.definition.kind.conduct != Conduct::Roll
        {
            let name = item.definition.name.as_str().into();
            self.object(visit, Objection::IsNoDice(id, name));
        }
    }

    /// Has a wheel spin, for whoever has rights.
    pub(super) fn spin(&mut self, visit: VisitId, id: ItemId) {
        let states = self
            .ground
            .arrangement
            .item(id)
            .filter(|wheel| wheel.definition.kind.conduct == Conduct::Spin)
            .map(|wheel| wheel.definition.states);
        let Some(states) = states else {
            return;
        };
        if self.check_rights(visit).is_err() || self.is_at_work(id) {
            return;
        }
        self.ground.arrangement.set_state(id, ROLLING.to_owned());
        self.show_anew(id);
        self.plan(id, Task::ComeToRest, SPINS_FOR);
        if states > 1 {
            self.notice_change(visit, id);
        }
    }

    /// Has something come to be in any of its states. It is not saved.
    fn shuffle(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let shuffle = item
            .filter(|item| item.definition.kind.nature == Nature::Shuffled)
            .and_then(|item| item.definition.service.shuffle);
        let Some(shuffle) = shuffle else {
            return;
        };
        if self.visitor(visit).is_none() || self.is_at_work(id) {
            return;
        }
        self.ground.arrangement.set_state(id, String::new());
        self.show_state(id);
        let states = usize::try_from(shuffle.states).unwrap_or(usize::MAX);
        let state = (self.chance.below(states) + 1).to_string();
        self.plan(id, Task::Become(state), cycles(shuffle.takes));
        self.notice_change(visit, id);
    }

    /// Somebody uses a machine. If they are not where it can be used from, they walk there first.
    pub(super) fn vend(&mut self, visit: VisitId, id: ItemId) {
        let Some(machine) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let Conduct::Vend(_, reach) = machine.item.definition.kind.conduct else {
            return;
        };
        let (corner, facing) = (machine.position, machine.rotation);
        let Some(from) = self.visitor(visit).map(|visitor| visitor.unit.position()) else {
            return;
        };
        let squares = self.squares_to_use(corner, facing, reach);
        if squares.contains(&from) {
            self.set_to_work(visit, id);
        } else {
            let nearest = squares
                .into_iter()
                .filter(|&square| self.ground.may_stand_or_sit(square))
                .min_by(|&one, &other| from.distance(one).total_cmp(&from.distance(other)));
            if let Some(goal) = nearest {
                self.go_and(visit, goal, Act::Vend(id));
            }
        }
    }

    /// From where a machine can be used.
    fn squares_to_use(&self, corner: Position, facing: Direction, reach: Reach) -> Vec<Position> {
        let beside = |side| self.ground.layout.step(corner, side, 0);
        let mut squares = vec![corner];
        match reach {
            Reach::Front => squares.extend(beside(facing)),
            Reach::Around => {
                squares.extend((0..8).filter_map(|side| beside(Direction::from_rotation(side))));
            }
        }
        squares
    }

    fn set_to_work(&mut self, visit: VisitId, id: ItemId) {
        let Some(machine) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        if self.is_at_work(id) {
            return;
        }
        let corner = machine.position;
        let is_empty = machine.item.definition.service.hands_out.is_empty();
        self.ground.arrangement.set_state(id, WORKING.to_owned());
        self.show_anew(id);
        self.notice_change(visit, id);
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            let unit = &mut visitor.unit;
            let rests = [Status::Sit, Status::Lay]
                .iter()
                .any(|&how| unit.status(how).is_some());
            let towards = Direction::towards(unit.position(), corner).unwrap_or(Direction::North);
            let turn = unit.body().rotation().abs_diff(towards.rotation());
            if !unit.is_walking() && !rests && turn > 1 {
                unit.turn_to(towards);
            }
        }
        let after = if is_empty {
            IS_EMPTY_AFTER
        } else {
            HANDS_OUT_AFTER
        };
        self.plan(id, Task::HandOut(visit), after);
        self.plan(id, Task::Finish, VENDS_FOR);
    }

    /// A machine hands something out to whom has asked for it, if they are still there.
    fn hand_out(&mut self, visit: VisitId, id: ItemId) {
        let Some(machine) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let service = &machine.item.definition.service;
        let Conduct::Vend(goods, _) = machine.item.definition.kind.conduct else {
            return;
        };
        let what = self.chance.pick(&service.hands_out).copied().unwrap_or(0);
        let gender = self.visitor(visit).map(|visitor| visitor.profile.gender);
        let effect = gender.map_or(0, |gender| service.effect_on(gender));
        self.give(Who::Visitor(visit), goods, what, Some(GLOWS_FOR));
        if effect > 0 {
            self.give(Who::Visitor(visit), Goods::Effect, effect, None);
        }
    }

    /// Somebody uses something that gives them something, if they are beside it.
    pub(super) fn ask_for(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let has_states = item.is_some_and(|item| item.definition.states > 1);
        if has_states && self.check_rights(visit).is_ok() {
            self.notice_change(visit, id);
        }
        if self.is_near(visit, id) {
            self.serve(Who::Visitor(visit), id);
        }
    }

    /// Somebody has stepped onto something that gives them something if they stay.
    pub(super) fn offer_later(&mut self, who: Who, id: ItemId) {
        self.plan(id, Task::Offer(who), cycles(3000));
    }

    fn serve(&mut self, who: Who, id: ItemId) {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let definition = &item.item.definition;
        let Conduct::Serve(goods) = definition.kind.conduct else {
            return;
        };
        if !matches!(item.item.state.as_str(), "" | RESTING) {
            return;
        }
        let has_states = definition.states > 1;
        let hands_out = &definition.service.hands_out;
        let what = self.chance.pick(hands_out).copied().unwrap_or(0);
        self.give(who, goods, what, None);
        if goods == Goods::Held {
            self.strive_as(who, Goal::GrabHandItem);
        }
        if has_states {
            self.ground.arrangement.set_state(id, WORKING.to_owned());
            self.show_anew(id);
            self.plan(id, Task::Finish, SERVES_FOR);
        }
    }

    /// Lets time go by for furniture at work.
    pub(super) fn run_chores(&mut self, cycles: u32) {
        let mut due = Vec::new();
        self.chores.retain_mut(|chore| {
            let is_due = chore.left.pass(cycles);
            if is_due {
                due.push((chore.item, chore.task.clone()));
            }
            !is_due
        });
        for (id, task) in due {
            match task {
                Task::ComeToRest => self.come_to_rest(id),
                Task::Become(state) => {
                    self.ground.arrangement.set_state(id, state);
                    self.show_state(id);
                }
                Task::GoOut => self.show_lit(id, "0"),
                Task::Colour(hue, left) => self.take_colour(id, hue, left),
                Task::FallSilent => self.show_talking(id, false),
                Task::Reload => {
                    self.ground.arrangement.set_state(id, LOADED.to_owned());
                    self.save(id);
                    self.show_state(id);
                }
                Task::ClearAway => {
                    self.do_away_with(id);
                }
                Task::HandOut(visit) => self.hand_out(visit, id),
                Task::Shut => self.shut_door(id),
                Task::ShutGate => self.shut_gate(id),
                Task::Finish => {
                    self.ground.arrangement.set_state(id, RESTING.to_owned());
                    self.show_anew(id);
                }
                Task::Offer(who) => {
                    let at = self.ground.arrangement.floor_item(id).map(|i| i.position);
                    if at.is_some() && self.unit_of(who).map(crate::walking::Unit::position) == at {
                        self.serve(who, id);
                    }
                }
            }
        }
    }

    pub(super) fn come_to_rest(&mut self, id: ItemId) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let is_dice = item.definition.kind.conduct == Conduct::Roll;
        let sides = usize::try_from(item.definition.states).unwrap_or(0).max(1);
        let state = (self.chance.below(sides) + 1).to_string();
        self.ground.arrangement.set_state(id, state);
        self.save(id);
        self.show_anew(id);
        self.happen(Event::new(Cause::Changed, None).with(id));
        if is_dice {
            self.happen(Event::new(Cause::Rolled, None).with(id));
        }
    }

    /// Enters something in the ledger as it is now.
    pub(super) fn save(&self, id: ItemId) {
        let arrangement = &self.ground.arrangement;
        let floor = arrangement.floor_item(id).map(Into::into);
        let record = floor.or_else(|| arrangement.wall_item(id).map(Into::into));
        if let Some(record) = record {
            self.ledger.enter(Entry::Changed(record));
        }
    }

    /// Shows everybody the state something is in.
    pub(super) fn show_state(&mut self, id: ItemId) {
        let arrangement = &self.ground.arrangement;
        if let Some(item) = arrangement.floor_item(id) {
            let squares: Vec<Position> = item.footprint().collect();
            self.tell(if item.item.limited.is_some() {
                packet::floor_item_changed(item)
            } else {
                packet::item_state(id, &item.item.state)
            });
            self.tell_heights(&squares);
        } else if let Some(WallItem { item, .. }) = arrangement.wall_item(id) {
            self.tell(packet::item_state(id, &item.state));
        }
    }

    /// Shows everybody something as if it were new.
    pub(super) fn show_anew(&mut self, id: ItemId) {
        let arrangement = &self.ground.arrangement;
        if let Some(item) = arrangement.floor_item(id) {
            let squares: Vec<Position> = item.footprint().collect();
            self.tell(packet::floor_item_changed(item));
            self.tell_heights(&squares);
        } else if let Some(item) = arrangement.wall_item(id) {
            self.tell(packet::wall_item_changed(item));
        }
    }
}
