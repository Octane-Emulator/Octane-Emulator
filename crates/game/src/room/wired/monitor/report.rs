//! The room telling of what comes up, and showing it to whoever asks.

use std::time::Duration;

use super::{About, LogLevel, MonitorRules, Trouble, Unmet};
use crate::furniture::chest::Refusal;
use crate::furniture::wired::{Beat, Holder, Setup, Trigger};
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::event::{Cause, Event, Who};
use crate::room::wired::meter::{Admission, End, Excess, STACKS_IN_A_CHAIN, TARGETS_IN_A_CHAIN};
use crate::room::wired::run::CALLED;
use crate::room::wired::stack::{self, Scene, Stack};
use crate::room::wired::variables::Keeper;
use crate::room::wired::{Late, Sway, Wired, clock};

/// How many thousandths of a second there are in a minute.
const MINUTE: u32 = 60_000;

/// What somebody who builds with wired wants to see of how it gets on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorWish {
    /// How much there is of what a room can only have so much of.
    Stats,
    /// How often each thing has come up.
    Troubles,
    /// The same, and all of it is to be forgotten first.
    Clear,
    /// Everything there is to know, which may be forgotten first.
    Everything {
        /// Whether it is.
        clears: bool,
    },
    /// A page of what has come up.
    Page(LogQuery),
}

/// What of the log somebody wants to see. A number below zero is for any.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogQuery {
    /// Which page, counted from one.
    pub page: i32,
    /// How many lines there are on one.
    pub size: i32,
    /// How grave it is to be, by the client's number.
    pub level: i32,
    /// Where it is to come from: `0` is the room, and `1` its boxes.
    pub source: i32,
    /// What there is to be in it.
    pub text: String,
}

impl Wired {
    /// Something has come up.
    pub(in crate::room::wired) fn note(&mut self, trouble: Trouble, why: &str, about: About) {
        let now = self.time();
        self.monitor.report(trouble, now, why, about);
    }

    /// A box writes something down.
    pub(in crate::room::wired) fn write_log(&mut self, level: LogLevel, text: &str, about: About) {
        let now = self.time();
        self.monitor.write(level, now, text, about);
    }

    /// A stack has looked for furniture somewhere, and there was none.
    pub(in crate::room::wired) fn miss(&self, what: impl FnOnce(&mut Unmet)) {
        if let Ok(mut unmet) = self.unmet.try_borrow_mut()
            && let Some(unmet) = unmet.last_mut()
        {
            what(unmet);
        }
    }

    /// A stack begins to look for things, or something does that no stack is to be blamed for.
    pub(in crate::room::wired) fn begin_looking(&self) {
        if let Ok(mut unmet) = self.unmet.try_borrow_mut() {
            unmet.push(Unmet::default());
        }
    }

    /// It is done, and this is what it has not found.
    pub(in crate::room::wired) fn end_looking(&self) -> Unmet {
        let unmet = self.unmet.try_borrow_mut();
        unmet
            .ok()
            .and_then(|mut unmet| unmet.pop())
            .unwrap_or_default()
    }

    /// How long it has been since something, if anybody can tell.
    pub(in crate::room::wired) fn stopwatch(&self) -> Duration {
        self.stopwatch.map(|read| read()).unwrap_or_default()
    }

    /// Whether wired has been stopped in the room for a while.
    pub(in crate::room::wired) fn is_stopped(&self) -> bool {
        let now = self.time();
        self.monitor.is_stopped(now)
    }

    /// How many cycles things of one sort are counted for.
    fn cycles_for_events(&self) -> u64 {
        clock::pulses(self.monitor.rules().events_window).div_ceil(clock::PULSES)
    }

    /// Lets the meter know what cycle it is.
    pub(in crate::room::wired) fn come_to_cycle(&mut self) {
        let (cycle, cycles) = (self.clock.cycle(), self.cycles_for_events());
        self.meter.come_to(cycle, cycles);
    }
}

impl<C: Client> Room<C> {
    /// The room with something to tell how long stacks take: it says how much time there has been since some moment that
    /// does not change. Nothing is decided by that.
    #[must_use]
    pub fn with_stopwatch(mut self, read: fn() -> Duration) -> Self {
        self.wired.stopwatch = Some(read);
        self
    }

    /// Whether something that has happened may set wired off. The first time it may not, that is noted.
    pub(in crate::room::wired) fn admits(&mut self, event: &Event) -> bool {
        if self.wired.is_stopped() {
            return false;
        }
        // What comes of what wired does is nobody's fault but that of whoever has built it.
        let is_by_somebody = matches!(event.who, Some(Who::Visitor(_)))
            && !event.is_by_wired
            && self.wired.nesting <= 1;
        let by = (event.is_by_wired, is_by_somebody);
        let admission = self
            .wired
            .meter
            .admits(event.cause, by, self.wired.monitor.rules());
        self.see_admission(event.cause, admission)
    }

    /// The same for a stack that another calls.
    pub(in crate::room::wired) fn admits_call(&mut self) -> bool {
        if self.wired.is_stopped() {
            return false;
        }
        let admission = self.wired.meter.admits_call(self.wired.monitor.rules());
        self.see_admission(Cause::Signalled, admission)
    }

    fn see_admission(&mut self, cause: Cause, admission: Admission) -> bool {
        let Admission::Refused(excess) = admission else {
            return admission.is_granted();
        };
        let skipped = "in one second; the rest of this second is skipped";
        let MonitorRules {
            timers, signals, ..
        } = *self.wired.monitor.rules();
        let (why, name) = match excess {
            Excess::ByWired => (
                format!("More than {signals} signals or stack calls {skipped}"),
                "signals",
            ),
            Excess::ByTime => (
                format!("More than {timers} timer firings {skipped}"),
                "timers",
            ),
            Excess::OfOneSort(events) => {
                let (name, rules) = (cause.name(), *self.wired.monitor.rules());
                let window = rules.events_window;
                let why =
                    format!("Rate limit exceeded for {name} with {events} event(s) in {window}ms");
                if rules.stops_for > 0 {
                    self.stop_wired(&why, name);
                    return false;
                }
                (format!("{why}; the rest of this window is skipped"), name)
            }
        };
        self.wired
            .note(Trouble::TooMuchWork, &why, About::named(name));
        false
    }

    /// Has wired do nothing in the room for a while, as there is too much of it. The hotel tells everybody.
    fn stop_wired(&mut self, why: &str, name: &str) {
        let now = self.wired.time();
        self.wired.monitor.stop(now, why, About::named(name));
        let minutes = self.wired.monitor.rules().stops_for.div_euclid(MINUTE);
        self.ledger.enter(Entry::WiredStopped(minutes));
    }

    /// Something was to happen in the middle of too many others.
    pub(in crate::room::wired) fn note_depth(&mut self, depth: u32, most: u32, name: &str) {
        let why = format!("Recursion depth {depth}/{most} while handling {name}");
        self.wired.note(Trouble::TooDeep, &why, About::named(name));
    }

    /// What a piece of furniture is called, for whatever is about it.
    pub(in crate::room::wired) fn about(&self, id: ItemId) -> About {
        let item = self.ground.arrangement.item(id);
        let name = item.map_or("", |item| item.definition.name.as_str());
        About::new(name, id.get())
    }

    /// What has set a stack off, as the creator tools call it.
    fn what_set_off(&self, scene: &Scene) -> &'static str {
        if scene.is_called {
            return CALLED;
        }
        let setup = self.wired.setup(scene.trigger);
        match setup.and_then(|setup| stack::trigger(setup)) {
            Some(Trigger::Every(Beat::Short, _)) => "TIMER_REPEAT_SHORT",
            Some(Trigger::Every(Beat::Long, _)) => "TIMER_REPEAT_LONG",
            Some(Trigger::At(Beat::Long, _)) => "TIMER_TICK_LONG",
            Some(Trigger::At(..)) => "TIMER_TICK",
            _ => scene.event.cause.name(),
        }
    }

    /// Whether there is time left for a stack that is so much work. If it `counts`, that is done from now on.
    pub(in crate::room::wired) fn has_time_for(
        &mut self,
        (scene, stack): (&Scene, &Stack),
        work: u32,
        counts: bool,
    ) -> bool {
        let now = self.wired.time();
        if !counts && self.wired.monitor.has_time_for(work, now) {
            return true;
        }
        let (name, about) = (self.what_set_off(scene), self.about(scene.trigger));
        self.wired.monitor.admits(work, now, || {
            let [conditions, effects, selectors, waiting] = stack.sizes();
            let all = effects + selectors;
            let why = format!(
                "Trigger {name} with {conditions} condition(s), {all} effect(s), {selectors} selector(s), \
                 {waiting} delayed effect(s) and estimated cost {work}"
            );
            (why, about)
        })
    }

    /// Whether there is time left for so much work that is no stack's.
    pub(in crate::room::wired) fn admits_work(
        &mut self,
        work: u32,
        why: &str,
        about: About,
    ) -> bool {
        let now = self.wired.time();
        let why = || (why.to_owned(), about);
        self.wired.monitor.admits(work, now, why)
    }

    /// Whether effects may wait for a while, `lot` being all of them that go off together.
    pub(in crate::room::wired) fn may_wait(&mut self, lot: &Late, delay: i32) -> bool {
        let now = self.wired.time();
        let about = self.about(lot.scene.trigger);
        let only = lot.effects.first().filter(|_| lot.is_alone);
        let only = only.map(|&effect| self.about(effect).name);
        self.wired.monitor.admits_wait(now, || {
            let what = match only {
                Some(name) => format!("delayed effect {name}"),
                None => format!("ordered batch with {} effect(s)", lot.effects.len()),
            };
            let why = format!("Scheduling {what} with delay {delay} tick(s)");
            (why, about)
        })
    }

    /// A chain of stacks has come to its end.
    pub(in crate::room::wired) fn note_end(&mut self, scene: &Scene, end: End) {
        let more = match end {
            End::Stacks => format!("{STACKS_IN_A_CHAIN} stacks"),
            End::Targets => format!("{TARGETS_IN_A_CHAIN} selected furni and users"),
        };
        let why = format!("Wired chain stopped: it ran more than {more}");
        let about = self.about(scene.trigger);
        self.wired.note(Trouble::TooDeep, &why, about);
    }

    /// A stack has gone off, `since` this moment, and has not found some of what it was to be about.
    pub(in crate::room::wired) fn note_run(
        &mut self,
        (scene, stack): (&Scene, &Stack),
        since: Duration,
        unmet: &Unmet,
    ) {
        if let Some(why) = unmet.text() {
            let about = self.about(scene.trigger);
            self.wired.note(Trouble::NothingThere, &why, about);
        }
        let took = self.wired.stopwatch().saturating_sub(since).as_millis();
        let took = u32::try_from(took).unwrap_or(u32::MAX);
        let (now, about) = (self.wired.time(), self.about(scene.trigger));
        self.wired.monitor.has_run(took, now, || {
            let [conditions, effects, selectors, _] = stack.sizes();
            let effects = effects + selectors;
            let why = format!(
                "Stack with {conditions} condition(s) and {effects} effect(s) completed in {took}ms"
            );
            (why, about)
        });
    }

    /// Something could not be given a variable, as it has too many.
    pub(in crate::room::wired) fn note_full(&mut self, keeper: Keeper, variable: ItemId) {
        let (sort, number) = keeper.sort();
        let maker = self.wired.maker(variable, keeper.holder());
        let name = maker.map_or_else(String::new, |maker| maker.name.clone());
        let most = self.settings.wired.held;
        let what = if name.is_empty() { "a variable" } else { &name };
        let why =
            format!("The {sort} #{number} already holds {most} variables; {what} was not given");
        let about = About::new(&name, variable.get());
        self.wired.note(Trouble::TooManyVariables, &why, about);
    }

    /// Nothing has come of a deal. What people do themselves is part of dealing, and is not noted.
    pub(in crate::room::wired) fn note_no_deal(&mut self, why: Refusal, name: &str, item: ItemId) {
        let Some(what) = blame(why) else {
            return;
        };
        let why = format!("Transaction failed: {what} ({})", why.number());
        let about = About::new(name, item.get());
        self.wired.note(Trouble::DealFailed, &why, about);
    }

    /// More extras are to show variables than may.
    pub(in crate::room::wired) fn note_gauges(&mut self, all: usize, most: usize, first: i32) {
        let why = format!("The room holds {all} variable fx boxes; only {most} are shown");
        let about = About::new("variable_fx", first);
        self.wired.note(Trouble::TooManyGauges, &why, about);
    }

    /// Something has been put down. A board for the best scores waits for the end of a game, and there is none in a room
    /// without a clock.
    pub(in crate::room) fn note_placed(&mut self, id: ItemId) {
        let arrangement = &self.ground.arrangement;
        let is_board = arrangement
            .item(id)
            .is_some_and(|item| item.definition.kind.nature == Nature::HighScores);
        let is_clock = |nature: Nature| matches!(nature, Nature::Clock(_));
        let mut furniture = arrangement.floor_items();
        if is_board && !furniture.any(|item| is_clock(item.item.definition.kind.nature)) {
            let why =
                "A highscore board only fills when a game ends, and this room has no game timer";
            let about = self.about(id);
            self.wired.note(Trouble::OutOfReach, why, about);
        }
    }

    /// Somebody wants to see how wired gets on.
    pub(in crate::room) fn show_monitor(&mut self, visit: VisitId, wish: &MonitorWish) {
        let Some(pass) = self.visitor(visit).map(|visitor| visitor.wired) else {
            return;
        };
        let may_clear = pass.may_set != Sway::Nothing;
        if !pass.may_look || (*wish == MonitorWish::Clear && !may_clear) {
            return;
        }
        let now = self.wired.time();
        let monitor = &mut self.wired.monitor;
        monitor.come_to(now);
        if matches!(
            wish,
            MonitorWish::Clear | MonitorWish::Everything { clears: true }
        ) && may_clear
        {
            monitor.clear();
        }
        let packet = match wish {
            MonitorWish::Stats => {
                let counts = self.counts();
                self.wired.monitor.stats(counts)
            }
            MonitorWish::Troubles | MonitorWish::Clear => monitor.troubles(now),
            MonitorWish::Everything { .. } => monitor.everything(now),
            MonitorWish::Page(query) => monitor.page(query, &self.settings.zone),
        };
        self.tell_one(visit, packet);
    }

    /// How much there is of what a room can only have so much of, and how much there may be.
    fn counts(&self) -> [super::packet::OfAll; 5] {
        let arrangement = &self.ground.arrangement;
        let limits = self.settings.furniture;
        let lasting = self.settings.wired.limits.lasting;
        let kept = |holder: Holder| {
            let boxes = self.wired.boxes.values();
            let is_one = |setup: &Setup| matches!(setup, Setup::Maker(maker) if maker.of == holder && maker.lasts.is_kept());
            boxes.filter(|placed| is_one(&placed.setup)).count()
        };
        [
            (
                arrangement.floor_items().count(),
                limits.floor.min(limits.total),
            ),
            (arrangement.wall_items().len(), limits.walls),
            (kept(Holder::Furni), lasting.furni),
            (kept(Holder::User), lasting.users),
            (kept(Holder::Room), lasting.room),
        ]
    }
}

/// What is to blame for nothing having come of a deal, if it is the room or the hotel.
const fn blame(why: Refusal) -> Option<&'static str> {
    Some(match why {
        Refusal::Misconfigured => "misconfigured",
        Refusal::FundsGone => "the chests no longer hold the reward",
        Refusal::OwnerMayNotTrade => "a chest owner may not trade",
        Refusal::Full => "the chests are full",
        Refusal::NoChest => "not a wired chest",
        Refusal::ChestGone => "the chest is not in the room",
        Refusal::Forbidden => "no usable chest",
        Refusal::AllForMany => "everything cannot go to several users",
        Refusal::NotOneContract => "not exactly one contract",
        Refusal::NotAgreed
        | Refusal::TooLate
        | Refusal::CalledOff
        | Refusal::Busy
        | Refusal::TooLittle
        | Refusal::MayNotTrade
        | Refusal::Empty
        | Refusal::TooFast => return None,
    })
}
