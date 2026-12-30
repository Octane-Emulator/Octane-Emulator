//! What a box remembers for as long as the room is open.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::clock::{Clock, MOMENTS, pulses};
use super::event::Who;
use super::links::Errand;
use super::passes::Passes;
use crate::floor::Direction;
use crate::furniture::wired::{Beat, Course, Setup, Sport, Trigger};
use crate::furniture::{ItemId, TeamColour};
use crate::room::chance::Chance;

/// How many effects an extra remembers to have had their turn.
const MOST_SEEN: usize = 1_000;

/// How many pulses an effect rests at least for whoever it has done something for.
const REST_OF_EACH: u64 = 2;

/// What a box remembers.
#[derive(Debug, Default)]
pub(super) struct Memory {
    /// The moment from which it may light up or go out again.
    rests_until: u64,
    /// The occasion it last did something on, and the pulse that was in.
    acted_for: Option<(Errand, u64)>,
    /// When it last did something for whom, where it rests for each of them.
    acted_by: BTreeMap<Who, u64>,
    timer: Timer,
    /// The effects that have had their turn, oldest first.
    seen: Vec<ItemId>,
    /// The effects chance chose the last few times.
    choices: VecDeque<Vec<ItemId>>,
    /// The pulses the stack has gone off in.
    runs: VecDeque<u64>,
    /// What it has moved, and the cycle that was in.
    moved: (u64, BTreeSet<ItemId>),
    /// Which way furniture went last that goes after people.
    ways: BTreeMap<ItemId, Direction>,
    /// Where furniture is going that goes on in one direction.
    courses: BTreeMap<ItemId, Course>,
    /// Which way furniture is to go, where that was settled before the conditions were met, and the cycle that was in.
    foreseen: (u64, BTreeMap<ItemId, Direction>),
    /// How far away from each piece another was put last.
    gaps: BTreeMap<ItemId, u32>,
    /// The occasion on which it last had somebody turn to where they throw something.
    aimed_on: Option<u64>,
    /// What the variables were that it goes by, and which time it was that a stack went off for that.
    numbers: Option<(u64, Numbers)>,
    /// Which of its furniture is the first to look for its way, for that had its turn last.
    first: usize,
    /// How often it has given points to whom, and in which round of which game.
    given: BTreeMap<(Sport, Receiver), (i32, u8)>,
    /// The round in which it has last seen that somebody has scored enough.
    spent_on: Option<(Sport, i32)>,
    /// Whom it has let by.
    pub(super) passes: Passes,
}

/// What the variables are that say how something moves, for as many as there are.
pub(super) type Numbers = [Option<i32>; 2];

/// Who gets points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Receiver {
    /// Somebody, by their number.
    User(i32),
    /// A team.
    Team(TeamColour),
}

/// When a trigger that waits for a time is due.
#[derive(Debug, Clone, Copy, Default)]
struct Timer {
    /// The pulse its time is counted from.
    start: u64,
    /// It has gone off, and waits for the clocks to be started again.
    is_spent: bool,
}

impl Memory {
    /// Whether the box may light up or go out. It does so twice in a second at most.
    pub(super) fn may_flash(&mut self, clock: &Clock) -> bool {
        let moment = clock.moment();
        let is_rested = moment >= self.rests_until;
        if is_rested {
            self.rests_until = moment + MOMENTS;
        }
        is_rested
    }

    /// Whether an effect may act: once for each thing that happens, and not until it has rested for so many pulses.
    pub(super) fn may_act(&mut self, errand: Errand, now: u64, rest: u64) -> bool {
        let has_rested = self
            .acted_for
            .is_none_or(|(last, pulse)| last != errand && now >= pulse + rest);
        if has_rested {
            self.acted_for = Some((errand, now));
        }
        has_rested
    }

    /// The same for an effect that rests, but not for somebody it has done nothing for that recently.
    pub(super) fn may_act_for(&mut self, who: Who, errand: Errand, now: u64, rest: u64) -> bool {
        let rest = rest.max(REST_OF_EACH);
        self.acted_by.retain(|_, pulse| now < *pulse + rest);
        let is_other_errand = self.acted_for.is_none_or(|(last, _)| last != errand);
        let may = is_other_errand && !self.acted_by.contains_key(&who);
        if may {
            self.acted_for = Some((errand, now));
        }
        may
    }

    /// It does something because of somebody.
    pub(super) fn act_for(&mut self, who: Who, now: u64) {
        self.acted_by.insert(who, now);
    }

    /// Forgets where furniture was going, for the box has been set anew.
    pub(super) fn set_out_anew(&mut self) {
        self.courses.clear();
        self.gaps.clear();
    }

    /// Which of its furniture goes first, and which does the next time.
    pub(super) const fn go_on_with(&mut self, next: usize) -> usize {
        std::mem::replace(&mut self.first, next)
    }

    /// Whether it has moved a piece in this cycle already.
    pub(super) fn has_moved(&self, id: ItemId, cycle: u64) -> bool {
        self.moved.0 == cycle && self.moved.1.contains(&id)
    }

    /// It moves a piece.
    pub(super) fn move_piece(&mut self, id: ItemId, cycle: u64) {
        if self.moved.0 != cycle {
            self.moved = (cycle, BTreeSet::new());
        }
        self.moved.1.insert(id);
    }

    /// It is settled which ways these are to go in this cycle.
    pub(super) fn foresee(&mut self, ways: BTreeMap<ItemId, Direction>, cycle: u64) {
        self.foreseen = (cycle, ways);
    }

    /// Which way a piece is to go in this cycle, if that is settled. It is not any more after that.
    pub(super) fn take_foreseen(&mut self, id: ItemId, cycle: u64) -> Option<Direction> {
        let (settled_in, ways) = &mut self.foreseen;
        (*settled_in == cycle).then(|| ways.remove(&id)).flatten()
    }

    /// The way a piece went last that goes after people.
    pub(super) fn way(&self, id: ItemId) -> Option<Direction> {
        self.ways.get(&id).copied()
    }

    /// A piece sets out some way.
    pub(super) fn set_out(&mut self, id: ItemId, way: Direction) {
        self.ways.insert(id, way);
    }

    /// Where a piece is going.
    pub(super) fn course(&self, id: ItemId) -> Option<Course> {
        self.courses.get(&id).copied()
    }

    /// Remembers where these are going.
    pub(super) fn keep_courses(&mut self, courses: &[Course]) {
        self.courses
            .extend(courses.iter().map(|course| (course.id, *course)));
    }

    /// How far away from a piece another was put last.
    pub(super) fn gap(&self, id: ItemId) -> Option<u32> {
        self.gaps.get(&id).copied()
    }

    /// Remembers how far away from a piece another has been put.
    pub(super) fn keep_gap(&mut self, id: ItemId, gap: u32) {
        self.gaps.insert(id, gap);
    }

    /// Whether somebody may turn to where they throw something. They do once for each time a stack goes off.
    pub(super) fn may_aim(&mut self, firing: u64) -> bool {
        self.aimed_on.replace(firing) != Some(firing)
    }

    /// What its variables were when it first went by them since a stack went off. They are looked up once for all that moves.
    pub(super) fn numbers(&self, firing: u64) -> Option<Numbers> {
        let (when, numbers) = self.numbers?;
        (when == firing).then_some(numbers)
    }

    pub(super) const fn keep_numbers(&mut self, firing: u64, numbers: Numbers) {
        self.numbers = Some((firing, numbers));
    }

    /// Whether it gives somebody points once more in a round, which it does so many times, or for ever if that is 0. It
    /// counts that it does.
    pub(super) fn may_give(
        &mut self,
        to: Receiver,
        (sport, began): (Sport, i32),
        times: u8,
    ) -> bool {
        if times == 0 {
            return true;
        }
        let (round, count) = self.given.entry((sport, to)).or_insert((began, 0));
        if *round != began {
            (*round, *count) = (began, 0);
        }
        let may = *count < times;
        *count += u8::from(may);
        may
    }

    /// Whether it sees for the first time in a round that somebody has scored enough. It has from then on.
    pub(super) fn spend(&mut self, round: (Sport, i32)) -> bool {
        self.spent_on.replace(round) != Some(round)
    }

    /// It waits for another score.
    pub(super) const fn await_anew(&mut self) {
        self.spent_on = None;
    }

    /// Something has left the room.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.ways.remove(&id);
        self.courses.remove(&id);
        self.gaps.remove(&id);
    }

    /// Starts the timer of a box that has just been set, or put in the room. It goes by the clocks of the
    /// room, and has missed its time if that is past; a long one starts anew.
    pub(super) fn wind(&mut self, setup: &Setup, clock: &Clock) {
        self.timer = match setup {
            Setup::Trigger(Trigger::At(Beat::Long, _)) => Timer {
                start: clock.next_cycle(),
                is_spent: false,
            },
            Setup::Trigger(Trigger::At(_, time)) => Timer {
                start: clock.start(),
                is_spent: *time == 0 || clock.now() >= clock.start() + pulses(*time),
            },
            _ => Timer::default(),
        };
    }

    /// Starts it again at some pulse.
    pub(super) const fn rewind(&mut self, start: u64) {
        self.timer = Timer {
            start,
            is_spent: false,
        };
    }

    /// Whether a trigger that waits for a time goes off at the pulse it is.
    pub(super) fn is_due(&mut self, trigger: &Trigger, clock: &Clock) -> bool {
        match *trigger {
            Trigger::Every(_, time) => clock
                .now()
                .checked_sub(clock.start())
                .is_some_and(|elapsed| elapsed.is_multiple_of(pulses(time))),
            Trigger::At(_, time) => {
                let time = if time == 0 { 0 } else { pulses(time) };
                let is_due = !self.timer.is_spent && clock.now() >= self.timer.start + time;
                self.timer.is_spent |= is_due;
                is_due
            }
            _ => false,
        }
    }

    /// Whether the stack may go off again, which it may so many times in so many thousandths of a second.
    pub(super) fn may_run(&mut self, now: u64, times: u8, window: u32) -> bool {
        while let Some(&first) = self.runs.front()
            && now >= first + pulses(window)
        {
            self.runs.pop_front();
        }
        self.runs.len() < usize::from(times)
    }

    /// The stack goes off.
    pub(super) fn run(&mut self, now: u64) {
        self.runs.push_back(now);
    }

    /// The next of some effects that has not had its turn yet.
    pub(super) fn next_unseen(&mut self, effects: &[ItemId]) -> Option<ItemId> {
        let unseen = effects.iter().find(|effect| !self.seen.contains(effect));
        let next = if let Some(next) = unseen {
            next
        } else {
            self.seen.clear();
            effects.first()?
        };
        if self.seen.len() >= MOST_SEEN {
            self.seen.remove(0);
        }
        self.seen.push(*next);
        Some(*next)
    }

    /// So many of some effects, by chance. Those that were chosen in the last few times are passed over, as
    /// long as there are others.
    pub(super) fn choose(
        &mut self,
        effects: &[ItemId],
        pick: usize,
        skip: usize,
        chance: &mut Chance,
    ) -> Vec<ItemId> {
        let mut shuffled = effects.to_vec();
        chance.shuffle(&mut shuffled);
        let pick = pick.min(shuffled.len());
        while self.choices.len() > skip {
            self.choices.pop_front();
        }

        let after = |forgotten: usize| {
            let is_new = |effect: &ItemId| {
                let remembered = self.choices.iter().skip(forgotten);
                !remembered.flatten().any(|chosen| chosen == effect)
            };
            shuffled
                .iter()
                .copied()
                .filter(is_new)
                .take(pick)
                .collect::<Vec<_>>()
        };
        let chosen = (0..=self.choices.len())
            .map(after)
            .find(|chosen| chosen.len() == pick)
            .unwrap_or_default();

        if skip > 0 {
            self.choices.push_back(chosen.clone());
            while self.choices.len() > skip {
                self.choices.pop_front();
            }
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::Memory;
    use crate::furniture::ItemId;
    use crate::room::chance::Chance;

    fn effects(count: i32) -> Vec<ItemId> {
        (1..=count).map(ItemId::new).collect()
    }

    #[test]
    fn every_effect_has_its_turn_before_any_has_another() {
        let (mut memory, effects) = (Memory::default(), effects(3));
        let turns = [(); 7].map(|()| memory.next_unseen(&effects).map(ItemId::get));
        assert_eq!(turns, [1, 2, 3, 1, 2, 3, 1].map(Some));
        assert_eq!(memory.next_unseen(&[]), None);
    }

    #[test]
    fn what_was_chosen_is_passed_over_for_a_while() {
        let (mut memory, effects) = (Memory::default(), effects(3));
        let mut chance = Chance::from_seed(3);
        let mut last = [None; 2];
        for _ in 0..200 {
            let chosen = memory.choose(&effects, 1, 2, &mut chance);
            assert_eq!(chosen.len(), 1);
            let chosen = chosen.first().copied();
            assert!(!last.contains(&chosen), "{chosen:?} after {last:?}");
            last = [last[1], chosen];
        }
    }

    #[test]
    fn as_many_are_chosen_as_there_are_to_be_even_if_they_were_before() {
        let (mut memory, effects) = (Memory::default(), effects(3));
        let mut chance = Chance::from_seed(3);
        for _ in 0..50 {
            let mut chosen = memory.choose(&effects, 2, 5, &mut chance);
            chosen.sort_unstable();
            chosen.dedup();
            assert_eq!(chosen.len(), 2);
        }
        assert_eq!(memory.choose(&effects, 9, 5, &mut chance).len(), 3);
    }

    #[test]
    fn a_stack_goes_off_only_so_often() {
        let mut memory = Memory::default();
        for now in [0, 3] {
            assert!(memory.may_run(now, 2, 500));
            memory.run(now);
        }
        assert!(!memory.may_run(9, 2, 500));
        assert!(memory.may_run(10, 2, 500), "the first is half a second old");
        memory.run(10);
        assert!(!memory.may_run(12, 2, 500));
        assert!(memory.may_run(13, 2, 500));
    }
}
