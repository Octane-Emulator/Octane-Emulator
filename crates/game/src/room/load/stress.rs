//! A room that a program has filled, to see how it does with more than people would ever put in it.
//!
//! It is filled at once, before anything else happens in it, and is emptied the same way: when its time is over, when
//! the program has had enough, or when the room closes. As long as it is full the room stays open though nobody is in it.
//!
//! What is where follows from a number the program gives, and is the same each time for the same room.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Instant;

use super::shuffle::shuffle;
use super::tally::{LOOSELY, Phase, Tally};
use crate::floor::{Direction, Position, Tile, TileState};
use crate::furniture::{Definition, FloorItem, Item, ItemId, packet as furniture_packet};
use crate::room::Room;
use crate::room::bot::{Bot, BotId, Patter, Trade};
use crate::room::games::Task;
use crate::room::packet;
use crate::room::profile::Gender;
use crate::room::visitor::Client;

const FIGURE: &str = "hr-100-61.hd-180-1.ch-210-66.lg-270-82.sh-290-80.ha-1002-63";
const BUBBLE: i32 = 31;

/// The numbers of the first bot and the first piece of furniture. The others count down from them.
const FIRST_BOT: i32 = i32::MAX - 10_000;

/// How long it is between two times that bots talk or wired is set off, in thousandths of a second.
const EVERY: u64 = 100;
/// How many times that is in a second.
const A_SECOND: u64 = 10;

/// How high things are piled up at most.
const HIGHEST: f64 = 9000.0;
/// How much higher a thing is than the one below it, at least.
const THINNEST: f64 = 0.01;

/// What becomes of the number a program gives for the order of the squares of each kind.
const FOR_ITEMS: i64 = 0x5_DEEC_E66D;
const FOR_LANES: i64 = 0x6A09_E667_F3BC_C909;
const FOR_WIRED: i64 = 0xBB67_AE85_84CA_A73B_u64.cast_signed();

/// With what a room is to be filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Scenario {
    /// Which room.
    pub room: i32,
    /// How many bots.
    pub bots: u32,
    /// How much furniture that does nothing.
    pub items: u32,
    /// How many rollers.
    pub rollers: u32,
    /// How many triggers of wired.
    pub stacks: u32,
    /// How often wired is set off in a second.
    pub events: u32,
    /// Which furniture it is, or zero for any.
    pub item: i32,
    /// How many things bots say in a second.
    pub lines: u32,
    /// For how many seconds, or zero for as long as nobody stops it.
    pub seconds: u32,
    /// What the places of things follow from.
    pub seed: i64,
    /// Whether the bots walk about.
    pub movement: bool,
}

/// A piece of furniture of the hotel to fill the room with, or why there is none.
pub type Piece = Result<Arc<Definition>, &'static str>;

/// What the hotel has to fill a room with.
#[derive(Debug, Clone)]
pub struct Fitting {
    /// Furniture that does nothing.
    pub item: Piece,
    /// A roller.
    pub roller: Piece,
    /// A box that goes off when a game begins.
    pub trigger: Piece,
    /// A box that does something.
    pub effect: Piece,
    /// The first letters of the name this goes by, which bots say.
    pub tag: String,
}

/// A room that is to be filled. If it never is, whoever asks is told so.
#[derive(Debug)]
pub struct Stress {
    /// With what.
    pub scenario: Scenario,
    /// Out of what.
    pub fitting: Fitting,
    /// Where it is counted.
    pub tally: Arc<Tally>,
}

impl Drop for Stress {
    fn drop(&mut self) {
        if self.tally.phase() != Phase::Starting {
            return;
        }
        if self.tally.is_stopped() {
            self.tally.finish();
        } else {
            self.tally.fail("room did not finish loading");
        }
    }
}

/// What it does over and over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room) enum Beat {
    /// Bots talk.
    Talk,
    /// Wired is set off.
    SetOff,
    /// Its time is over.
    End,
}

/// What a room is filled with.
#[derive(Debug)]
struct Filled {
    scenario: Scenario,
    tag: String,
    tally: Arc<Tally>,
    bots: Vec<BotId>,
    items: Vec<ItemId>,
    /// The boxes that do something, which is to be counted.
    effects: BTreeSet<ItemId>,
    /// What there is to say, and to be set off, that does not come to a whole one yet.
    lines_due: u64,
    events_due: u64,
}

impl Drop for Filled {
    fn drop(&mut self) {
        // The room is emptied, or has closed.
        let tally = &self.tally;
        for count in [&tally.bots, &tally.items, &tally.rollers, &tally.stacks] {
            count.store(0, LOOSELY);
        }
        tally.finish();
    }
}

/// Whether a room is filled, and with what.
#[derive(Debug, Default)]
pub(in crate::room) struct Run {
    filled: Option<Box<Filled>>,
    /// How often it was.
    serial: u64,
    /// How many numbers have been given out.
    bots_named: i32,
    items_named: i32,
}

impl Run {
    pub(in crate::room) const fn is_on(&self) -> bool {
        self.filled.is_some()
    }

    /// Whether the rollers of the room turn all the time.
    pub(in crate::room) fn hurries_rollers(&self) -> bool {
        let filled = self.filled.as_ref();
        filled.is_some_and(|filled| filled.scenario.rollers > 0)
    }

    /// A box does something. Says whether it is one of those that are only there to be counted.
    pub(in crate::room) fn counts(&self, id: ItemId) -> bool {
        let filled = self.filled.as_ref();
        let filled = filled.filter(|filled| filled.effects.contains(&id));
        filled.is_some_and(|filled| {
            filled.tally.effects.fetch_add(1, LOOSELY);
            true
        })
    }

    /// A cycle of the room begins, and it is to be known how long that takes.
    pub(in crate::room) fn clock(&self) -> Option<(Arc<Tally>, Instant)> {
        let tally = self.filled.as_ref().map(|filled| &filled.tally)?;
        Some((Arc::clone(tally), Instant::now()))
    }
}

/// The cycle is over.
pub(in crate::room) fn stop_clock(clock: Option<(Arc<Tally>, Instant)>) {
    if let Some((tally, began)) = clock {
        tally.note_cycle(began.elapsed().as_secs_f64() * 1000.0);
    }
}

/// How high the so manieth thing in a pile is.
fn layer(piece: &Definition, layer: usize) -> f64 {
    let layer = u32::try_from(layer).map_or(HIGHEST, f64::from);
    (layer * piece.height.max(THINNEST)).min(HIGHEST)
}

/// The place in a list that is gone through over and over, and which time it is.
fn round(index: usize, count: usize) -> (usize, usize) {
    let round = index.checked_div(count).unwrap_or_default();
    (index.checked_rem(count).unwrap_or_default(), round)
}

/// So many as a program has asked for.
fn many(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

impl<C: Client> Room<C> {
    /// Fills the room, or says why that is not possible.
    pub(super) fn fill_up(&mut self, stress: &Stress) {
        if self.load.is_on() || stress.tally.is_stopped() {
            return;
        }
        let (scenario, tally) = (stress.scenario, Arc::clone(&stress.tally));
        self.load.serial += 1;
        self.load.filled = Some(Box::new(Filled {
            scenario,
            tag: stress.fitting.tag.clone(),
            tally: Arc::clone(&tally),
            bots: Vec::new(),
            items: Vec::new(),
            effects: BTreeSet::new(),
            lines_due: 0,
            events_due: 0,
        }));
        if let Err(why) = self.fill_with(&scenario, &stress.fitting) {
            tally.fail(why);
            self.clear_load();
            return;
        }
        tally.begin();
        self.show_load();
        if scenario.lines > 0 {
            self.plan_beat(EVERY, Beat::Talk);
        }
        if scenario.events > 0 {
            self.plan_beat(EVERY, Beat::SetOff);
        }
        if scenario.seconds > 0 {
            self.plan_beat(u64::from(scenario.seconds) * 1000, Beat::End);
        }
    }

    fn plan_beat(&mut self, after: u64, beat: Beat) {
        let beat = super::Beat::Stress(beat, self.load.serial);
        self.timetable.plan(after, Task::Load(beat));
    }

    fn fill_with(&mut self, scenario: &Scenario, with: &Fitting) -> Result<(), &'static str> {
        let mut squares = Vec::new();
        let mut item = None;
        if scenario.items > 0 || scenario.rollers > 0 {
            let piece = with.item.clone()?;
            squares = self.squares_for(&[&piece]);
            shuffle(&mut squares, scenario.seed ^ FOR_ITEMS);
            if squares.is_empty() {
                return Err("room has no tiles that fit the selected item");
            }
            if scenario.rollers > 0 {
                self.lay_rollers(scenario, with, &piece)?;
            }
            item = Some(piece);
        }
        self.bring_bots(scenario, with)?;
        if let Some(piece) = item {
            for index in 0..many(scenario.items) {
                let (at, round) = round(index, squares.len());
                let Some(&at) = squares.get(at) else {
                    break;
                };
                let facing = i32::try_from(index % 4).unwrap_or_default() * 2;
                self.add(&piece, at, facing, layer(&piece, round));
                self.count_one(|tally| tally.items.fetch_add(1, LOOSELY));
            }
        }
        if scenario.stacks > 0 {
            self.lay_stacks(scenario, with)?;
        }
        Ok(())
    }

    fn count_one(&self, what: impl FnOnce(&Tally) -> u32) {
        if let Some(filled) = &self.load.filled {
            what(&filled.tally);
        }
    }

    /// The squares with all of these on the floor, row by row.
    fn squares_for(&self, pieces: &[&Definition]) -> Vec<Position> {
        let layout = &self.ground.layout;
        let is_floor = |x: u16, y: u16| {
            let tile = layout.tile(Position::new(x, y));
            tile.is_some_and(|tile| tile.state() != TileState::Invalid)
        };
        let fits = |at: Position, piece: &Definition| {
            (0..piece.length.max(1)).all(|down| {
                (0..piece.width.max(1))
                    .all(|over| is_floor(at.x.saturating_add(over), at.y.saturating_add(down)))
            })
        };
        self.squares_by_row(|at| pieces.iter().all(|piece| fits(at, piece)))
    }

    fn squares_by_row(&self, is_one: impl Fn(Position) -> bool) -> Vec<Position> {
        let (width, length) = (self.ground.layout.width(), self.ground.layout.length());
        let all = (0..length).flat_map(|y| (0..width).map(move |x| Position::new(x, y)));
        all.filter(|&at| is_one(at)).collect()
    }

    fn is_empty_square(&self, tile: &Tile) -> bool {
        let at = tile.position();
        !self.ground.occupied.contains(at) && self.ground.arrangement.at(at).next().is_none()
    }

    /// Where a roller can take something somewhere, and which way.
    fn lanes(&self) -> Vec<(Position, i32)> {
        let layout = &self.ground.layout;
        let squares = self.squares_by_row(|at| {
            let tile = layout.tile(at);
            tile.is_some_and(|t| t.state() == TileState::Open && self.is_empty_square(t))
        });
        let lanes = squares.into_iter().filter_map(|at| {
            let way = [0, 2, 4, 6].into_iter().find(|&way| {
                let front = layout.tile_in_front(at, Direction::from_rotation(way));
                front.is_some_and(|t| t.state() != TileState::Invalid && self.is_empty_square(t))
            });
            way.map(|way| (at, way))
        });
        lanes.collect()
    }

    fn lay_rollers(
        &mut self,
        scenario: &Scenario,
        with: &Fitting,
        cargo: &Arc<Definition>,
    ) -> Result<(), &'static str> {
        let mut lanes = self.lanes();
        let roller = with.roller.clone()?;
        shuffle(&mut lanes, scenario.seed ^ FOR_LANES);
        if lanes.is_empty() {
            return Err("room has no usable roller lanes");
        }
        for index in 0..many(scenario.rollers) {
            let (at, round) = round(index, lanes.len());
            if let Some(&(at, way)) = lanes.get(at) {
                self.add(&roller, at, way, layer(&roller, round));
                self.count_one(|tally| tally.rollers.fetch_add(1, LOOSELY));
            }
        }
        for &(at, _) in lanes.iter().take(many(scenario.rollers)) {
            self.add(cargo, at, 0, roller.height.max(THINNEST));
        }
        Ok(())
    }

    fn bring_bots(&mut self, scenario: &Scenario, with: &Fitting) -> Result<(), &'static str> {
        let layout = &self.ground.layout;
        let is_open = |at| {
            layout
                .tile(at)
                .is_some_and(|t| t.state() == TileState::Open)
        };
        let mut squares = self.squares_by_row(is_open);
        shuffle(&mut squares, scenario.seed);
        if scenario.bots > 0 && squares.is_empty() {
            return Err("room has no open tiles for bots");
        }
        for index in 0..many(scenario.bots) {
            let (at, _) = round(index, squares.len());
            let Some(&at) = squares.get(at) else {
                break;
            };
            let id = BotId::new(FIRST_BOT.saturating_sub(self.load.bots_named));
            self.load.bots_named = self.load.bots_named.saturating_add(1);
            let bot = Bot {
                id,
                name: format!("LoadBot-{}", index + 1),
                motto: format!("Polaris stress run {}", with.tag),
                figure: FIGURE.to_owned(),
                gender: if index % 2 == 0 {
                    Gender::Male
                } else {
                    Gender::Female
                },
                owner: self.settings.owner.clone(),
                trade: Trade::None,
                dance: 0,
                effect: 0,
                bubble: BUBBLE,
                roams: scenario.movement,
                patter: Patter::default(),
            };
            let height = self.ground.layout.tile(at).map(|tile| tile.stack_height());
            let facing = i32::try_from(index % 8).unwrap_or_default();
            let facing = Direction::from_rotation(facing);
            self.install(bot, at, height.unwrap_or_default(), facing);
            if let Some(filled) = &mut self.load.filled {
                filled.bots.push(id);
                filled.tally.bots.fetch_add(1, LOOSELY);
            }
        }
        Ok(())
    }

    fn lay_stacks(&mut self, scenario: &Scenario, with: &Fitting) -> Result<(), &'static str> {
        let (trigger, effect) = (with.trigger.clone()?, with.effect.clone()?);
        let mut squares = self.squares_for(&[&trigger, &effect]);
        shuffle(&mut squares, scenario.seed ^ FOR_WIRED);
        if squares.is_empty() {
            return Err("room has no tiles that fit wired furniture");
        }
        squares.truncate(many(scenario.stacks));
        for &at in &squares {
            let id = self.add(&effect, at, 0, 0.0);
            self.wire(id, None);
            if let Some(filled) = &mut self.load.filled {
                filled.effects.insert(id);
            }
        }
        for index in 0..many(scenario.stacks) {
            let (at, round) = round(index, squares.len());
            if let Some(&at) = squares.get(at) {
                let id = self.add(&trigger, at, 0, layer(&trigger, round));
                self.wire(id, None);
                self.count_one(|tally| tally.stacks.fetch_add(1, LOOSELY));
            }
        }
        Ok(())
    }

    /// Puts a piece so far above the floor. What the square is like for those who walk is not worked out until something
    /// is moved there.
    fn add(&mut self, piece: &Arc<Definition>, at: Position, facing: i32, above: f64) -> ItemId {
        let id = ItemId::for_load(self.load.items_named);
        self.load.items_named = self.load.items_named.saturating_add(1);
        let floor = self.ground.layout.tile(at);
        let floor = floor.map_or(0.0, |tile| f64::from(tile.model_height()));
        let owner = self.settings.owner.clone();
        self.ground.arrangement.put(FloorItem {
            item: Item::plain(id, Arc::clone(piece), owner, "0".to_owned()),
            position: at,
            rotation: Direction::from_rotation(facing),
            z: floor + above,
        });
        if let Some(filled) = &mut self.load.filled {
            filled.items.push(id);
        }
        id
    }

    /// Everybody sees what there is now.
    fn show_load(&self) {
        let Some(filled) = &self.load.filled else {
            return;
        };
        if !filled.bots.is_empty() {
            let here: HashSet<_> = filled.bots.iter().collect();
            let bots = self.residents.iter().filter(|r| here.contains(&r.bot.id));
            let bots: Vec<_> = bots.map(|r| (&r.bot, &r.unit)).collect();
            self.tell(packet::bots(bots));
        }
        if !filled.items.is_empty() {
            self.show_all_furniture();
        }
    }

    fn show_all_furniture(&self) {
        let items = self.ground.arrangement.floor_items();
        match furniture_packet::floor_items(items) {
            Ok(pages) => pages.into_iter().for_each(|page| self.tell(Ok(page))),
            Err(error) => self.tell(Err(error)),
        }
    }

    pub(super) fn go_on_with_load(&mut self, beat: Beat, serial: u64) {
        if serial != self.load.serial {
            return;
        }
        let Some(filled) = &mut self.load.filled else {
            return;
        };
        let scenario = filled.scenario;
        match beat {
            Beat::End => return self.clear_load(),
            Beat::Talk => {
                filled.lines_due += u64::from(scenario.lines);
                let count = filled.lines_due.div_euclid(A_SECOND);
                filled.lines_due %= A_SECOND;
                for _ in 0..count {
                    self.say_next();
                }
            }
            Beat::SetOff => {
                filled.events_due += u64::from(scenario.events);
                let count = filled.events_due.div_euclid(A_SECOND);
                filled.events_due %= A_SECOND;
                for _ in 0..count {
                    self.tell_of_beginning();
                    if let Some(filled) = &self.load.filled {
                        filled.tally.events.fetch_add(1, LOOSELY);
                    }
                }
            }
        }
        self.plan_beat(EVERY, beat);
    }

    fn say_next(&mut self) {
        let Some(filled) = &self.load.filled else {
            return;
        };
        let number = filled.tally.lines.fetch_add(1, LOOSELY) + 1;
        let count = u64::try_from(filled.bots.len()).unwrap_or(1);
        let index = usize::try_from(number.checked_rem(count).unwrap_or_default());
        let bot = index.ok().and_then(|index| filled.bots.get(index)).copied();
        let line = format!("Stress message {number} [{}]", filled.tag);
        if let Some(bot) = bot {
            self.speak(bot, line);
        }
    }

    /// Takes everything out that the room was filled with.
    pub(super) fn clear_load(&mut self) {
        let Some(mut filled) = self.load.filled.take() else {
            return;
        };
        for bot in std::mem::take(&mut filled.bots) {
            self.dismiss(bot);
        }
        let items = std::mem::take(&mut filled.items);
        self.wired.forget_all(&items);
        let mut squares = Vec::new();
        for &id in &items {
            self.drop_variables(id);
            self.unwire(id);
            self.rollers.forget(id);
            if let Some(item) = self.ground.arrangement.take(id) {
                squares.extend(item.footprint());
            }
        }
        squares.sort_unstable();
        squares.dedup();
        self.tell_heights(&squares);
        self.settle_people(&squares);
        if !items.is_empty() {
            self.show_all_furniture();
        }
    }
}
