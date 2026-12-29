//! The clocks that begin and end the games of a room.
//!
//! Whoever has rights starts a clock, has it stand still and go on, and sets it to another time, and so does wired. One
//! counts down from what it is set to and ends the games when it is through. Another counts up for as long as nobody stops
//! it, and wired can put any time on it, to the half second.
//!
//! Whichever clock is started begins a round of every game there is, and whichever is stopped ends all that go on, even
//! those that another has begun, and even if it was not going itself.

use super::{Room, Task};
use crate::furniture::wired::{ClockOrder, ClockShift};
use crate::furniture::{Clock, Dial, Item, ItemId, Nature, packet};
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::{Cause, Event, Who};

/// How long a clock counts a second, in thousandths of one.
const SECOND: u64 = 1000;

/// How long it counts half of one.
const HALF: u64 = 500;

/// What people ask of a clock that is not to be started or stopped.
const ANOTHER_TIME: i32 = 2;

/// The most half seconds there can be on a clock.
const MOST_HALVES: i64 = i32::MAX as i64 * 2;

/// How a clock does since it was put down.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Running {
    /// Whether it goes, be it that it stands still for now.
    is_on: bool,
    is_paused: bool,
    /// What tells the next second it counts from what was planned for it before it was picked up. `None` while nothing
    /// is. A clock that has been stopped and started again counts what was planned for it as its first second.
    next: Option<u64>,
    /// How long its first second is if wired has started it. That is kept for the next time if it counts what was planned.
    first: Option<u64>,
    /// Whether there is half a second more on it than it shows.
    has_half: bool,
    history: History,
}

/// What a clock that counts up remembers of how it came by the time on it.
#[derive(Debug, Clone, Copy, Default)]
struct History {
    /// Whether wired has put some time on it that it is to start from.
    was_set: bool,
    /// Whether it has gone since it was last set back.
    has_run: bool,
}

/// What a clock is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room) enum Pace {
    /// Nothing.
    Stopped,
    /// It goes.
    Going,
    /// It would, but stands still for now.
    Paused,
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

    /// What a clock is doing, if it is one.
    pub(in crate::room) fn pace(&self, id: ItemId) -> Option<Pace> {
        self.clock(id)?;
        Some(match self.running(id) {
            None => Pace::Stopped,
            Some(running) if running.is_paused => Pace::Paused,
            Some(_) => Pace::Going,
        })
    }

    /// How many half seconds there are on a clock, if it is one: those that are left on one that counts down.
    pub(in crate::room) fn halves_on(&self, id: ItemId) -> Option<i32> {
        let (clock, dial) = self.clock(id)?;
        let has_half = self
            .games
            .clocks
            .get(&id)
            .is_some_and(|running| running.has_half);
        let halves = dial.now.max(0).saturating_mul(2);
        Some(match clock {
            Clock::Down => halves,
            Clock::Up => halves.saturating_add(has_half.into()),
        })
    }

    /// The same for one that counts up, which is the only one that some boxes know.
    pub(in crate::room) fn halves_counted(&self, id: ItemId) -> Option<i32> {
        let (clock, _) = self.clock(id)?;
        self.halves_on(id).filter(|_| clock == Clock::Up)
    }

    fn keep_dial(&mut self, id: ItemId, dial: Dial) {
        self.ground.arrangement.set_state(id, dial.text());
    }

    /// How a clock does, which has to be remembered from now on.
    fn running_mut(&mut self, id: ItemId, dial: Dial) -> &mut Running {
        self.games.clocks.entry(id).or_insert_with(|| Running {
            history: History {
                has_run: dial.now > 0,
                ..History::default()
            },
            ..Running::default()
        })
    }

    /// Has a clock have the time on it that it starts from.
    fn set_back(&mut self, id: ItemId, clock: Clock, dial: Dial) {
        self.keep_dial(id, dial.reset(clock));
        self.running_mut(id, dial).has_half = false;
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
                    self.end_games(false);
                    // It may go again, if wired has seen to that because somebody has won.
                    if let (Some((clock, dial)), None) = (self.clock(id), self.running(id)) {
                        self.set_to_another_time(id, clock, dial);
                    }
                    self.tell_of_round(Cause::Over);
                }
            }
            (None, _) => {
                self.set_back(id, clock, dial);
                self.show_anew(id);
                self.start_clock(id);
            }
            (Some(running), _) => self.pause_clock(id, !running.is_paused, clock),
        }
        self.notice_change(visit, id);
    }

    /// Wired has a round begin or end, or a clock has.
    /// A game begins, as far as wired knows.
    pub(in crate::room) fn tell_of_beginning(&mut self) {
        self.tell_of_round(Cause::Began);
    }

    fn tell_of_round(&mut self, cause: Cause) {
        self.happen_at_once(Event::new(cause, None));
    }

    /// Wired puts a clock in its next state, or the one before. One that counts up is started if it does not go already. Of
    /// those that count down only one goes that has several states, and none of those in the catalogue does.
    pub(in crate::room) fn toggle_clock(&mut self, id: ItemId, backwards: bool) {
        let Some((clock, dial)) = self.clock(id) else {
            return;
        };
        let item = self.ground.arrangement.item(id);
        let states = item.map_or(0, |item| item.definition.states);
        let pace = self.pace(id);
        if clock == Clock::Up {
            if pace == Some(Pace::Stopped) {
                self.start_counting(id);
            }
            return;
        }
        if states <= 1 || backwards || pace == Some(Pace::Going) {
            return;
        }
        // The game of wired only begins anew, and nobody hears how it stood.
        self.stop_clock(id);
        self.end_games(true);
        if pace == Some(Pace::Paused) {
            self.tell_of_round(Cause::Over);
        }
        self.begin_games();
        self.set_back(id, clock, dial);
        self.show_anew(id);
        self.get_clock_going(id);
    }

    /// Wired has a clock do something.
    pub(in crate::room) fn order_clock(&mut self, id: ItemId, order: ClockOrder, by: Option<Who>) {
        let Some((clock, dial)) = self.clock(id) else {
            return;
        };
        if clock == Clock::Down {
            self.order_countdown(id, order, dial);
            return;
        }
        let pace = self.pace(id);
        match order {
            ClockOrder::Start => self.start_counting(id),
            ClockOrder::Stop => self.end_round(id, pace, |room| room.show_time(id)),
            ClockOrder::Reset => self.end_round(id, pace, |room| {
                room.set_back(id, clock, dial);
                room.running_mut(id, dial).history = History::default();
                room.show_time(id);
            }),
            ClockOrder::Pause if pace == Some(Pace::Going) => {
                self.pause_clock(id, true, clock);
                self.show_time(id);
            }
            ClockOrder::Resume if pace == Some(Pace::Paused) => {
                self.running_mut(id, dial).history.has_run = true;
                self.pause_clock(id, false, clock);
                self.show_time(id);
            }
            ClockOrder::Pause | ClockOrder::Resume => {}
        }
        if matches!(
            order,
            ClockOrder::Start | ClockOrder::Stop | ClockOrder::Reset
        ) {
            self.happen(Event::new(Cause::Changed, by).with(id).by_wired());
        }
    }

    /// The same for one that counts down. It goes on from what is on it, unless that is nothing.
    fn order_countdown(&mut self, id: ItemId, order: ClockOrder, dial: Dial) {
        let pace = self.pace(id);
        match (order, pace) {
            (ClockOrder::Start | ClockOrder::Resume, Some(Pace::Stopped)) => {
                if dial.now <= 0 {
                    self.keep_dial(id, dial.reset(Clock::Down));
                    self.show_anew(id);
                }
                self.start_clock(id);
            }
            (ClockOrder::Stop, _) => self.end_round(id, pace, |room| {
                room.show_anew(id);
                room.save(id);
            }),
            (ClockOrder::Reset, _) => self.end_round(id, pace, |room| {
                room.keep_dial(id, dial.reset(Clock::Down));
                room.show_anew(id);
                room.save(id);
            }),
            (ClockOrder::Pause, Some(Pace::Going)) => self.pause_clock(id, true, Clock::Down),
            (ClockOrder::Resume, Some(Pace::Paused)) => self.pause_clock(id, false, Clock::Down),
            _ => {}
        }
    }

    /// Stops a clock and ends the games, and has the clock show what is on it. Wired only hears of it if the clock went.
    fn end_round(&mut self, id: ItemId, pace: Option<Pace>, show: impl FnOnce(&mut Self)) {
        self.stop_clock(id);
        self.end_games(false);
        show(self);
        if pace != Some(Pace::Stopped) {
            self.tell_of_round(Cause::Over);
        }
    }

    /// Wired starts a clock that counts up, anew if it goes: from what wired has put on it, or from nothing. Its first
    /// second is over with the second cycle that begins after this.
    fn start_counting(&mut self, id: ItemId) {
        if self.running(id).is_some() {
            self.stop_clock(id);
            self.end_games(false);
            self.tell_of_round(Cause::Over);
        }
        let Some((clock, dial)) = self.clock(id) else {
            return;
        };
        let history = &mut self.running_mut(id, dial).history;
        if !std::mem::take(&mut history.was_set) {
            self.set_back(id, clock, dial);
        }
        self.show_time(id);
        let first = self.timetable.until_second_cycle();
        self.running_mut(id, dial).first = Some(first);
        self.start_clock(id);
        if let Some(running) = self.games.clocks.get_mut(&id) {
            running.history.has_run = true;
        }
    }

    /// Wired puts another time on a clock that counts up. One that goes counts a whole second from then on if it was set,
    /// and goes on as it did if it was moved.
    pub(in crate::room) fn shift_clock(&mut self, id: ItemId, shift: ClockShift, by: i32) {
        let Some((Clock::Up, dial)) = self.clock(id) else {
            return;
        };
        let is_half_more = self.running_mut(id, dial).has_half;
        let halves = i64::from(dial.now.max(0)) * 2 + i64::from(is_half_more);
        let halves = match shift {
            ClockShift::More => halves + i64::from(by),
            ClockShift::Less => halves - i64::from(by),
            ClockShift::To => i64::from(by),
        };
        let halves = halves.clamp(0, MOST_HALVES);
        let is_going = self.pace(id) == Some(Pace::Going);
        let running = self.running_mut(id, dial);
        running.has_half = halves.rem_euclid(2) == 1;
        if !running.is_on && !running.history.has_run {
            running.history.was_set = true;
        }
        let now = i32::try_from(halves.div_euclid(2)).unwrap_or(i32::MAX);
        self.keep_dial(id, Dial { now, ..dial });
        if is_going && shift == ClockShift::To {
            self.running_mut(id, dial).next = None;
            self.plan_second(id, None);
        }
        self.show_time(id);
        self.tell_of_time(id);
    }

    /// Has a clock have so many half seconds on it, or left on it.
    pub(in crate::room) fn set_halves(&mut self, id: ItemId, halves: i32) {
        let halves = halves.max(0);
        match self.clock(id) {
            Some((Clock::Up, _)) => self.shift_clock(id, ClockShift::To, halves),
            Some((Clock::Down, dial)) => {
                let now = halves.div_euclid(2);
                self.keep_dial(id, Dial { now, ..dial });
                self.show_anew(id);
                self.save(id);
            }
            None => {}
        }
    }

    /// Has everybody see the time that wired has put on a clock, and has that be written down.
    fn show_time(&mut self, id: ItemId) {
        self.show_by_wired(id);
        self.save(id);
    }

    /// There is another time on a clock that counts up. Nothing is made of it that no trigger waits for that.
    fn tell_of_time(&mut self, id: ItemId) {
        let event = Event::new(Cause::Ticked, None).with(id);
        if self.is_anybody_waiting_for(&event) {
            self.happen_at_once(event);
        }
    }

    /// Starts a clock, unless it goes already: wired may have seen to that when the games before this ended.
    fn start_clock(&mut self, id: ItemId) {
        if self.running(id).is_some() {
            return;
        }
        self.begin_games();
        self.get_clock_going(id);
    }

    /// A clock goes from now on, and wired hears that a round has begun.
    fn get_clock_going(&mut self, id: ItemId) {
        let clock = self.games.clocks.entry(id).or_default();
        clock.is_on = true;
        clock.is_paused = false;
        self.tell_of_round(Cause::Began);
        if let Some(clock) = self.games.clocks.get_mut(&id)
            && clock.next.is_none()
        {
            let first = clock.first.take();
            self.plan_second(id, first);
        }
    }

    fn pause_clock(&mut self, id: ItemId, is_paused: bool, clock: Clock) {
        if let Some(running) = self.games.clocks.get_mut(&id) {
            running.is_paused = is_paused;
        }
        self.pause_games(is_paused);
        if !is_paused {
            self.plan_second(id, (clock == Clock::Down).then_some(0));
        }
    }

    /// Has a clock count its next second after a while, unless it is about to do so already. It is as long as there is until
    /// the second is full if nothing else is said.
    fn plan_second(&mut self, id: ItemId, after: Option<u64>) {
        let serial = self.games.next_serial();
        if let Some(running) = self.games.clocks.get_mut(&id)
            && running.next.is_none()
        {
            running.next = Some(serial);
            let after = after.unwrap_or(if running.has_half { HALF } else { SECOND });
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
        // If there was half a second on it, the other half makes a whole one.
        running.has_half &= !goes;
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
        if clock == Clock::Up {
            self.tell_of_time(id);
        }
        if is_over {
            self.stop_clock(id);
            self.end_games(false);
            self.tell_of_round(Cause::Over);
        } else {
            self.plan_second(id, None);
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
            let running = self.running_mut(id, dial);
            running.has_half = false;
            running.history.has_run = false;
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

    /// A clock is about to be taken off the floor.
    pub(super) fn take_clock(&mut self, id: ItemId, clock: Clock) {
        self.games.clocks.remove(&id);
        if let Some((_, dial)) = self.clock(id) {
            self.keep_dial(id, dial.reset(clock));
        }
    }
}

impl<C> Room<C> {
    /// The room closes. The clocks that count up have nothing on them when it opens again, and where there is one, what has
    /// been scored so far is written down.
    pub(in crate::room) fn put_clocks_back(&mut self) {
        let counters = self.pieces(|nature| nature == Nature::Clock(Clock::Up));
        if !counters.is_empty() {
            self.enter_results_so_far();
        }
        for id in counters {
            if let Some(item) = self.ground.arrangement.item(id) {
                let dial = Dial::read(&item.state);
                if dial.now != 0 {
                    let state = dial.reset(Clock::Up).text();
                    self.ground.arrangement.set_state(id, state);
                    if let Some(item) = self.ground.arrangement.floor_item(id) {
                        self.ledger.enter(Entry::Changed(item.into()));
                    }
                }
            }
        }
    }
}
