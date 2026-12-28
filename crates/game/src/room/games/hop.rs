//! Teleporters of Battle Banzai, which take whoever steps onto one to any other in the room.

use super::Task;
use crate::floor::{Direction, Position};
use crate::furniture::{Banzai, ItemId, Nature};
use crate::room::visitor::Client;
use crate::room::wired::{Cause, Event, Who};
use crate::room::{Room, packet};

/// How long somebody stands on a teleporter until it takes them, in thousandths of a second. Counted from then: how long
/// until they are at the other, until the first is dark again, and until they may walk on.
const WAITS: u64 = 500;
const ARRIVES: u64 = 250;
const GOES_DARK: u64 = 500;
const WALKS_ON: u64 = 750;

const DARK: &str = "0";
const LIT: &str = "1";

/// Somebody on their way from one teleporter to another.
#[derive(Debug, Clone, Copy)]
pub(in crate::room) struct Hop {
    who: Who,
    from: ItemId,
    to: ItemId,
    step: Step,
}

#[derive(Debug, Clone, Copy)]
enum Step {
    /// They leave the first.
    Leave,
    /// They are at the other.
    Arrive,
    /// The first goes dark.
    GoDark,
    /// They may go on.
    WalkOn,
}

fn is_teleporter(nature: Nature) -> bool {
    nature == Nature::Banzai(Banzai::Teleporter)
}

impl<C: Client> Room<C> {
    /// Somebody has stepped onto a teleporter.
    pub(super) fn hop(&mut self, who: Who, from: ItemId) {
        let mut others = self.pieces(is_teleporter);
        others.retain(|&id| id != from);
        let Some(&to) = self.chance.pick(&others) else {
            return;
        };
        self.put_in(from, LIT);
        if let Some(unit) = self.unit_of_mut(who) {
            unit.stop();
            unit.allow_walking(false);
        }
        self.plan_hop(WAITS, who, (from, to), Step::Leave);
    }

    fn plan_hop(&mut self, after: u64, who: Who, (from, to): (ItemId, ItemId), step: Step) {
        let hop = Hop {
            who,
            from,
            to,
            step,
        };
        self.timetable.plan(after, Task::Hop(hop));
    }

    /// What reaches highest where somebody is, and where that is.
    fn is_on(&self, who: Who) -> Option<(ItemId, Position)> {
        let at = self.unit_of(who)?.position();
        let top = self.ground.arrangement.top(at, None)?;
        Some((top.item.id, at))
    }

    fn go_dark(&mut self, teleporter: ItemId) {
        let item = self.ground.arrangement.item(teleporter);
        if item.is_some_and(|item| item.state == LIT) {
            self.put_in(teleporter, DARK);
        }
    }

    /// Somebody gets further on their way.
    pub(super) fn hop_further(&mut self, hop: Hop) {
        let Hop {
            who,
            from,
            to,
            step,
        } = hop;
        let other = self.ground.arrangement.floor_item(to);
        let other = other.map(|item| (item.position, item.item.state == LIT));
        let is_there = self.unit_of(who).is_some();
        match (step, other.filter(|_| is_there)) {
            (Step::GoDark, _) => self.go_dark(from),
            (Step::Leave, None) => self.let_walk(who),
            (Step::Leave, Some((_, is_lit))) => {
                if let Some((left, at)) = self.is_on(who) {
                    self.happen(Event::new(Cause::WalkedOff, Some(who)).with(left));
                    self.step_off(who, left, at);
                }
                if !is_lit {
                    self.put_in(to, LIT);
                }
                self.plan_hop(ARRIVES, who, (from, to), Step::Arrive);
                self.plan_hop(GOES_DARK, who, (from, to), Step::GoDark);
                self.plan_hop(WALKS_ON, who, (from, to), Step::WalkOn);
            }
            (Step::Arrive, Some((at, _))) => self.come_to(who, at),
            (Step::Arrive, None) => {}
            (Step::WalkOn, other) => {
                self.let_walk(who);
                if other.is_none() {
                    return;
                }
                if let Some((entered, _)) = self.is_on(who) {
                    self.happen(Event::new(Cause::WalkedOn, Some(who)).with(entered));
                    let item = self.ground.arrangement.item(entered);
                    // It does not take them any further.
                    if !item.is_some_and(|item| is_teleporter(item.definition.kind.nature)) {
                        self.step_on(who, entered);
                    }
                }
                self.go_dark(to);
            }
        }
    }

    /// Puts somebody on a square, facing any way.
    fn come_to(&mut self, who: Who, at: Position) {
        let rotation = i32::try_from(self.chance.below(8)).unwrap_or_default();
        if let Some(unit) = self.unit_of_mut(who) {
            unit.turn_to(Direction::from_rotation(rotation));
        }
        let height = self.ground.layout.tile(at).map(|tile| tile.stack_height());
        self.bring_somebody_to(who, at, height.unwrap_or_default());
    }

    /// Has somebody be on a square at once, this high.
    pub(super) fn bring_somebody_to(&mut self, who: Who, at: Position, height: f64) {
        let now = self.wired.now();
        self.thaw_elsewhere(who);
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        let from = unit.position();
        unit.place(at, height);
        let record = unit.report(now);
        self.ground.occupied.remove(from);
        self.ground.occupied.insert(at);
        self.free_to_walk(who);
        if let Some(record) = record {
            self.tell(packet::user_status(&[record]));
        }
        self.bring_horses_at_once();
    }
}
