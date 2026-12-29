//! Windows that wired opens for people, and what they do in them.
//!
//! Whoever has one open sees it as it was when it was opened, whatever has become of it since, and all that they do in it is
//! held against that. There is only one of a group at a time on somebody's screen, which is for the room to see to: clients
//! know nothing of groups.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::Sway;
use super::event::{Cause, Detail, Event, Who};
use super::packet as wired_packet;
use super::stack::Scene;
use crate::furniture::window::{self, Body, Flaw, Order, SHUT, Window};
use crate::furniture::wired::{Happening, Setup, Trigger, WindowCheck, WindowDeed};
use crate::furniture::{ItemId, Nature, Rule};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// How much somebody can do in windows in a second. What goes beyond that is not even answered.
const MOST_IN_A_SECOND: u32 = 20;

/// How many pulses a second has.
const SECOND: u64 = 20;

/// The windows that people have open in a room.
#[derive(Debug, Default)]
pub(super) struct Windows {
    /// By whose they are, each as it was opened and in the order that was.
    open: BTreeMap<VisitId, Vec<(ItemId, Arc<Window>)>>,
    /// What they have done: the pulse a second began in, and how much it has been since.
    done: BTreeMap<VisitId, (u64, u32)>,
}

impl Windows {
    /// Somebody has left.
    pub(super) fn part_with(&mut self, visit: VisitId) {
        self.open.remove(&visit);
        self.done.remove(&visit);
    }

    /// The window of a piece as somebody has it open.
    fn of(&self, visit: VisitId, id: ItemId) -> Option<&Arc<Window>> {
        let open = self.open.get(&visit)?;
        open.iter().find(|(own, _)| *own == id).map(|(_, own)| own)
    }

    /// Closes all windows of somebody that `which` is true of, and says which those were.
    fn close(&mut self, visit: VisitId, which: impl Fn(ItemId, &Window) -> bool) -> Vec<ItemId> {
        let Some(open) = self.open.get_mut(&visit) else {
            return Vec::new();
        };
        let mut closed = Vec::new();
        open.retain(|(id, window)| {
            let is_one = which(*id, window);
            closed.extend(is_one.then_some(*id));
            !is_one
        });
        closed
    }

    /// Whether somebody may do one more thing in a pulse, which counts if they may. A second begins with the first thing.
    fn admits(&mut self, visit: VisitId, now: u64) -> bool {
        let (since, so_far) = self.done.entry(visit).or_insert((now, 0));
        if now.saturating_sub(*since) >= SECOND {
            (*since, *so_far) = (now, 0);
        }
        let may = *so_far < MOST_IN_A_SECOND;
        *so_far += u32::from(may);
        may
    }
}

impl<C: Client> Room<C> {
    /// The window of a piece in the room, if it has one.
    fn window_of(&self, id: ItemId) -> Option<Arc<Window>> {
        self.ground.arrangement.item(id)?.window()
    }

    /// Opens windows for people, or closes them.
    pub(super) fn open_or_close(&mut self, deed: &WindowDeed, scene: &Scene) {
        let windows = self.furniture_for(&deed.picks, scene).into_iter();
        let windows = windows.filter_map(|id| Some((id, self.window_of(id)?)));
        let windows: Vec<(ItemId, Arc<Window>)> = windows.collect();
        if windows.is_empty() {
            return;
        }
        let mut told = BTreeSet::new();
        for visit in self.players_for(deed.users, scene) {
            if !told.insert(visit) {
                continue;
            }
            if deed.opens {
                self.open_windows(visit, &windows, deed.reaches_group);
            } else {
                self.close_windows(visit, &windows, deed.reaches_group);
            }
        }
    }

    /// Opens windows for somebody. One is not opened while another of its group is, or it itself, unless that is closed
    /// first; and never two of a group at once.
    fn open_windows(
        &mut self,
        visit: VisitId,
        windows: &[(ItemId, Arc<Window>)],
        closes_others: bool,
    ) {
        let mut opened: Vec<&Window> = Vec::new();
        for (id, window) in windows.iter().filter(|(_, window)| window.can_be_shown()) {
            if opened.iter().any(|other| other.is_grouped_with(window)) {
                continue;
            }
            let open = &mut self.wired.windows;
            let is_in_the_way =
                |other: ItemId, own: &Window| other == *id || own.is_grouped_with(window);
            let mut others = open.open.get(&visit).into_iter().flatten();
            if !closes_others && others.any(|(other, own)| is_in_the_way(*other, own)) {
                continue;
            }
            let closed = open.close(visit, is_in_the_way);
            let own = open.open.entry(visit).or_default();
            own.push((*id, Arc::clone(window)));
            opened.push(window);
            for other in closed {
                self.tell_one(visit, window::closed(other));
            }
            self.tell_one(visit, window::shown(*id, window, false));
        }
    }

    /// Closes windows of somebody, and all of their groups if that is wanted. No trigger hears of it.
    fn close_windows(
        &mut self,
        visit: VisitId,
        windows: &[(ItemId, Arc<Window>)],
        closes_groups: bool,
    ) {
        let open = &mut self.wired.windows;
        // The group it was in when it was opened counts, if it is open.
        let own = windows.iter().map(|(id, window)| {
            let shown = open.of(visit, *id);
            (*id, Arc::clone(shown.unwrap_or(window)))
        });
        let own: Vec<(ItemId, Arc<Window>)> = own.collect();
        let closed = open.close(visit, |id, window| {
            own.iter().any(|(other, of_it)| {
                *other == id || (closes_groups && of_it.is_grouped_with(window))
            })
        });
        for id in closed {
            self.tell_one(visit, window::closed(id));
        }
    }

    /// Whether people have windows open, or not if that is wanted. Of nobody neither is so.
    pub(super) fn have_open(&self, check: &WindowCheck, scene: &Scene, wants: bool) -> bool {
        let players = self.players_for(check.users, scene);
        if players.is_empty() {
            return false;
        }
        let windows = self.furniture_for(&check.picks, scene).into_iter();
        let windows = windows.filter_map(|id| Some((id, self.window_of(id)?)));
        let windows: Vec<(ItemId, Arc<Window>)> = windows.collect();
        let has_open = |visit: VisitId| {
            let mut open = self.wired.windows.open.get(&visit).into_iter().flatten();
            open.any(|(id, own)| {
                windows.iter().any(|(other, window)| {
                    other == id || (check.by_group && window.is_grouped_with(own))
                })
            })
        };
        check.quantifier.holds(players, has_open) == wants
    }

    /// A piece has left the room. Whoever has its window open has not any more, and no trigger hears of that.
    pub(super) fn take_windows_away(&mut self, id: ItemId) {
        let owners: Vec<VisitId> = self.wired.windows.open.keys().copied().collect();
        for visit in owners {
            if !self
                .wired
                .windows
                .close(visit, |own, _| own == id)
                .is_empty()
            {
                self.tell_one(visit, window::closed(id));
            }
        }
    }

    /// Somebody uses a piece that has a window. Whoever may look into boxes is to open the form for it.
    pub(in crate::room) fn touch_window(&self, visit: VisitId, id: ItemId) {
        if self.visitor(visit).is_some_and(|v| v.wired.may_look) {
            self.tell_one(visit, window::open_form(id));
        }
    }

    /// Somebody wants to know what is in the window of a piece, to set it.
    pub(super) fn show_window_form(&self, visit: VisitId, id: ItemId) {
        if self.visitor(visit).is_some_and(|v| v.wired.may_look)
            && let Some(window) = self.window_of(id)
        {
            self.tell_one(visit, window::shown(id, &window, true));
        }
    }

    /// Somebody sets the window of a piece. It comes to be what is `clean`, which is the same without the words that nobody
    /// may be shown in this hotel. Without that nothing is set. Those who have it open see it as before.
    pub(super) fn set_window(&mut self, visit: VisitId, order: &Order, clean: Option<Window>) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let may_set = visitor.wired.may_set != Sway::Nothing;
        let id = order.item;
        let unread = clean.is_none().then_some(Flaw::NotAllowed);
        let flaw = self.flaw_of(order, may_set).or(unread);
        if let Some(clean) = clean.filter(|_| flaw.is_none()) {
            let is_clean = order.window.as_ref() == Some(&clean);
            let window = Arc::new(clean.settled());
            self.ground.arrangement.set_window(id, Arc::clone(&window));
            self.ledger.enter(Entry::WindowSet(id, window));
            if !is_clean {
                self.tell_one(visit, wired_packet::words_left_out());
            }
        }
        self.tell_one(visit, window::kept(id, flaw));
    }

    fn flaw_of(&self, order: &Order, may_set: bool) -> Option<Flaw> {
        let item = self.ground.arrangement.item(order.item);
        let Some(Nature::Window(kind)) = item.map(|item| item.definition.kind.nature) else {
            return Some(Flaw::Gone);
        };
        if !may_set {
            return Some(Flaw::NotAllowed);
        }
        if self.rules(Rule::WiredStop) {
            return Some(Flaw::Stopped);
        }
        order.flaw(kind, |name| {
            let others = self.ground.arrangement.floor_items();
            let mut others = others.filter(|other| other.item.id != order.item);
            others.any(|other| {
                let window = other.item.window();
                window.is_some_and(|window| {
                    matches!(&window.body, Body::Question(question) if question.name == name)
                })
            })
        })
    }

    /// Somebody has done something in a window, with a number and something else that their client wants to have back.
    pub(super) fn answer_window(
        &mut self,
        visit: VisitId,
        id: ItemId,
        (request, name, value): (i32, &str, &str),
    ) {
        if self.visitor(visit).is_none() {
            return;
        }
        let now = self.wired.clock.now();
        let window = self.window_of(id);
        let shown = self.wired.windows.of(visit, id).map(Arc::clone);
        let shown = shown.filter(|_| window.is_some());
        let takes = shown.as_ref().is_some_and(|shown| shown.takes(name));
        // What ends a window is done once for each time it is opened, and counts for nothing.
        let ends = takes && shown.as_ref().is_some_and(|shown| !shown.is_keyboard());
        if !ends && !self.wired.windows.admits(visit, now) {
            return;
        }
        let is_key = shown
            .as_ref()
            .or(window.as_ref())
            .is_some_and(|w| w.is_keyboard());
        if let Some(shown) = shown.filter(|_| takes) {
            if ends {
                self.wired.windows.close(visit, |own, _| own == id);
                self.tell_one(visit, window::answered(id, (request, name, value), true));
                self.end_window(visit, id, &shown, name);
            } else {
                self.has_answered(visit, id, shown.input(name));
            }
        } else if !is_key {
            // Clients wait for no answer to a key.
            self.tell_one(visit, window::answered(id, (request, name, value), false));
        }
    }

    /// Somebody has shut a dialog, as their client says by itself.
    pub(super) fn shut_window(&mut self, visit: VisitId, id: ItemId) {
        if self.window_of(id).is_none() {
            return;
        }
        let shown = self.wired.windows.of(visit, id).map(Arc::clone);
        let Some(shown) = shown.filter(|shown| shown.is_dialog()) else {
            return;
        };
        self.wired.windows.close(visit, |own, _| own == id);
        self.end_window(visit, id, &shown, SHUT);
    }

    /// Somebody is done with a window, which is closed already, by doing something in it.
    fn end_window(&mut self, visit: VisitId, id: ItemId, shown: &Window, name: &str) {
        let input = shown.input(name);
        // Their client leaves it open until it is told if a trigger waits for this.
        if self.awaited_inputs().contains(&input) {
            self.tell_one(visit, window::closed(id));
        }
        self.has_answered(visit, id, input);
        let event = Event::new(Cause::EndedWindow, Some(Who::Visitor(visit)));
        self.happen(event.with(id));
    }

    fn has_answered(&mut self, visit: VisitId, id: ItemId, input: String) {
        let event = Event::new(Cause::Answered, Some(Who::Visitor(visit))).with(id);
        self.happen(event.detailed(Detail::Input(input.into())));
    }

    /// What triggers wait for that people do in windows, each once.
    pub(super) fn awaited_inputs(&self) -> Vec<String> {
        let mut inputs: Vec<String> = Vec::new();
        for placed in self.wired.boxes.values() {
            if let Setup::Trigger(Trigger::Happens(Happening::AnswersWindow(answers))) =
                &*placed.setup
            {
                for input in &answers.inputs {
                    if !inputs.contains(input) {
                        inputs.push(input.clone());
                    }
                }
            }
        }
        inputs
    }

    /// Whether anything in the room has a window.
    pub(super) fn has_windows(&self) -> bool {
        let mut items = self.ground.arrangement.floor_items();
        items.any(|item| matches!(item.item.definition.kind.nature, Nature::Window(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_IN_A_SECOND, Windows};
    use crate::room::visitor::VisitId;

    #[test]
    fn there_is_only_so_much_to_do_in_a_second_that_begins_with_the_first() {
        let mut windows = Windows::default();
        let (one, other) = (VisitId::new(1), VisitId::new(2));
        for _ in 0..MOST_IN_A_SECOND {
            assert!(windows.admits(one, 5));
        }
        assert!(!windows.admits(one, 24));
        assert!(windows.admits(other, 24), "each has their own");
        assert!(windows.admits(one, 25));
    }
}
