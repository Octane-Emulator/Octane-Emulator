//! The clocks that begin and end the games of a room.
//!
//! Whoever has rights starts a clock, has it stand still and go on, and sets it to another time. One counts down from
//! what it is set to and ends the games when it is through; another counts up for as long as nobody stops it.

use crate::furniture::{Clock, Dial, Item, ItemId, Nature, packet};
use crate::room::Room;
use crate::room::games::Task;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// How long a clock counts a second, in thousandths of one.
const SECOND: u64 = 1000;

/// What people ask of a clock that is not to be started or stopped.
const ANOTHER_TIME: i32 = 2;

/// A clock that has been started.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Running {
    /// Whether it goes, be it that it stands still for now.
    is_on: bool,
    is_paused: bool,
    /// What tells the next second it counts from what was planned for it before it was picked up. `None` while nothing
    /// is. A clock that has been stopped and started again counts what was planned for it as its first second.
    next: Option<u64>,
}

/// Has a clock that somebody puts down be set to some time, and have that on it.
pub(super) fn set_up(item: &mut Item, clock: Clock) {
    let dial = Dial::read(&item.state);
    item.state = dial.put_down(clock, &item.definition.service.times).text();
}

impl<C: Client> Room<C> {
    /// The clock this is, and what is on it.
    fn clock(&self, id: ItemId) -> Option<(Clock, Dial)> {
        let item = self.ground.arrangement.item(id)?;
        match item.definition.kind.nature {
            Nature::Clock(clock) => Some((clock, Dial::read(&item.state))),
            _ => None,
        }
    }

    fn keep_dial(&mut self, id: ItemId, dial: Dial) {
        self.ground.arrangement.set_state(id, dial.text());
    }

    /// Somebody uses a clock, and says what it is to do.
    pub(in crate::room) fn use_clock(&mut self, visit: VisitId, id: ItemId, what: i32) {
        let Some((clock, dial)) = self.clock(id) else {
            return;
        };
        if self.check_rights(visit).is_err() {
            return;
        }
        let running = self.running(id);
        match (running, what) {
            (None, ANOTHER_TIME) => self.set_to_another_time(id, clock, dial),
            (Some(running), ANOTHER_TIME) => {
                if running.is_paused {
                    self.stop_clock(id);
                    self.end_games();
                    self.set_to_another_time(id, clock, dial);
                }
            }
            (None, _) => {
                self.keep_dial(id, dial.reset(clock));
                self.show_anew(id);
                self.start_clock(id);
            }
            (Some(running), _) => self.pause_clock(id, !running.is_paused),
        }
        self.notice_change(visit, id);
    }

    /// Wired starts a clock, anew if it was standing still. One that goes is left alone.
    pub(in crate::room) fn start_clock_by_wired(&mut self, id: ItemId) {
        let Some((clock, dial)) = self.clock(id) else {
            return;
        };
        if self.running(id).is_some_and(|running| !running.is_paused) {
            return;
        }
        self.end_games();
        self.keep_dial(id, dial.reset(clock));
        self.start_clock(id);
        self.show_anew(id);
    }

    fn start_clock(&mut self, id: ItemId) {
        let clock = self.games.clocks.entry(id).or_default();
        clock.is_on = true;
        clock.is_paused = false;
        self.begin_games();
        self.plan_second(id, SECOND);
    }

    fn pause_clock(&mut self, id: ItemId, is_paused: bool) {
        if let Some(running) = self.games.clocks.get_mut(&id) {
            running.is_paused = is_paused;
        }
        self.pause_games(is_paused);
        if !is_paused {
            let is_up = matches!(self.clock(id), Some((Clock::Up, _)));
            self.plan_second(id, if is_up { SECOND } else { 0 });
        }
    }

    /// Has a clock count its next second after a while, unless it is about to do so already.
    fn plan_second(&mut self, id: ItemId, after: u64) {
        let serial = self.games.next_serial();
        if let Some(running) = self.games.clocks.get_mut(&id)
            && running.next.is_none()
        {
            running.next = Some(serial);
            self.timetable.plan(after, Task::Count(id, serial));
        }
    }

    /// A second has gone by on a clock.
    pub(super) fn count_second(&mut self, id: ItemId, serial: u64) {
        let Some(running) = self.games.clocks.get_mut(&id) else {
            return;
        };
        if running.next != Some(serial) {
            return;
        }
        running.next = None;
        let goes = running.is_on && !running.is_paused;
        let Some((clock, mut dial)) = self.clock(id).filter(|_| goes) else {
            return;
        };
        let is_over = match clock {
            Clock::Down => {
                dial.now = dial.now.saturating_sub(1).max(0);
                dial.now == 0
            }
            Clock::Up => {
                dial.now = dial.now.saturating_add(1);
                dial.now == i32::MAX
            }
        };
        self.keep_dial(id, dial);
        if is_over {
            self.stop_clock(id);
            self.end_games();
        } else {
            self.plan_second(id, SECOND);
        }
        self.show_anew(id);
    }

    /// Sets a clock that stands still to its next time.
    fn set_to_another_time(&mut self, id: ItemId, clock: Clock, dial: Dial) {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let turned = dial.turned(clock, &item.item.definition.service.times);
        self.keep_dial(id, turned);
        if clock == Clock::Up {
            if let Some(item) = self.ground.arrangement.item(id) {
                self.tell(packet::item_data(item));
            }
        } else {
            self.show_anew(id);
        }
        self.save(id);
    }

    /// The clock, if it goes, be it that it stands still for now.
    fn running(&self, id: ItemId) -> Option<Running> {
        let running = self.games.clocks.get(&id).copied();
        running.filter(|running| running.is_on)
    }

    fn stop_clock(&mut self, id: ItemId) {
        if let Some(running) = self.games.clocks.get_mut(&id) {
            running.is_on = false;
            running.is_paused = false;
        }
    }

    /// Stops every clock that goes. Says whether there was one.
    pub(super) fn stop_clocks(&mut self) -> bool {
        let ids: Vec<ItemId> = self.games.clocks.keys().copied().collect();
        let is_any = ids.iter().any(|&id| self.running(id).is_some());
        for id in ids {
            self.stop_clock(id);
        }
        is_any
    }

    /// A clock is about to be taken off the floor, which ends the games.
    pub(super) fn take_clock(&mut self, id: ItemId, clock: Clock) {
        self.games.clocks.remove(&id);
        self.end_games();
        if let Some((_, dial)) = self.clock(id) {
            self.keep_dial(id, dial.reset(clock));
        }
    }

    /// The room closes, and the clocks that count up have nothing on them when it opens again.
    pub(super) fn put_clocks_back(&mut self) {
        for id in self.pieces(|nature| nature == Nature::Clock(Clock::Up)) {
            if let Some((clock, dial)) = self.clock(id)
                && dial.now != 0
            {
                self.keep_dial(id, dial.reset(clock));
                if let Some(item) = self.ground.arrangement.floor_item(id) {
                    self.ledger.enter(Entry::Changed(item.into()));
                }
            }
        }
    }
}
