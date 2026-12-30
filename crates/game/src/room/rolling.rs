//! Rollers, which take along whatever is on them, and the switch that says how fast they go.
//!
//! All the rollers of a room turn at once, every so many cycles. Each moves what is on it to the square in front,
//! people first, if there is room for it there. Which of them goes first shows: whoever is on a roller stays where
//! they are while somebody is still on the next.

use std::collections::BTreeSet;

use super::bot::{BotEntry, BotId};
use super::clock::Countdown;
use super::gate::gate;
use super::packet as room_packet;
use super::pet::PetEntry;
use super::visitor::Client;
use super::wired::Who;
use super::{Entry, Room};
use crate::floor::{Direction, Position, Tile, TileState};
use crate::furniture::{Conduct, FloorItem, Footing, Gate, Goods, ItemId, Nature, Tread};
use crate::walking::{IN_THE_SADDLE, Status, Unit};

/// How many cycles go by before what has been rolled somewhere is written down: half a minute.
const WRITE_DOWN_EVERY: u32 = 60;

/// How much higher somebody may come to stand without being lifted, and how much higher the floor may be beside the
/// square in front for something large.
const ABOUT_AS_HIGH: f64 = 0.01;

/// How much two things may differ in height and still be level.
const LEVEL: f64 = 0.1;

/// How many states the switch goes through at each speed, for its lights to run.
const LIGHTS: i32 = 3;

/// How many speeds the switch has.
const SPEEDS: i32 = 4;

/// How the rollers of a room run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollerRules {
    /// How many cycles they rest between two turns, or `-1` for them to stand still.
    pub speed: i32,
    /// How many people one takes along at a time.
    pub carries: usize,
}

impl Default for RollerRules {
    fn default() -> Self {
        Self {
            speed: 4,
            carries: 1,
        }
    }
}

/// Somebody who has been rolled somewhere, and is about to notice.
#[derive(Debug)]
struct Landing {
    who: Who,
    from: Position,
    to: Position,
    /// What was on top where they were.
    on: Option<ItemId>,
    due: Countdown,
}

/// The switch for how fast rollers go, with its lights running.
#[derive(Debug)]
struct Dial {
    id: ItemId,
    /// The first of its states at the speed it shows.
    mode: i32,
    /// The same of the speed somebody last chose, if wired has it show another since.
    held: Option<i32>,
    /// The state it is in next.
    next: i32,
    due: Countdown,
}

impl Dial {
    /// How many cycles rollers rest.
    fn speed(&self) -> i32 {
        speed_of(self.held.unwrap_or(self.mode))
    }
}

/// What the rollers of a room have done, and are to do.
#[derive(Debug)]
pub(super) struct Rollers {
    /// How many cycles it has been since they turned.
    waited: i32,
    /// What somebody has just put somewhere. It stays there for this cycle.
    resting: Vec<ItemId>,
    /// Who has been taken along by something already during this cycle.
    carried: Vec<Who>,
    landings: Vec<Landing>,
    dials: Vec<Dial>,
    /// What stands elsewhere than was last written down.
    moved: BTreeSet<ItemId>,
    moved_bots: BTreeSet<BotId>,
    write_down: Countdown,
}

impl Rollers {
    pub(super) const fn new() -> Self {
        Self {
            waited: 0,
            resting: Vec::new(),
            carried: Vec::new(),
            landings: Vec::new(),
            dials: Vec::new(),
            moved: BTreeSet::new(),
            moved_bots: BTreeSet::new(),
            write_down: Countdown::of(WRITE_DOWN_EVERY),
        }
    }

    /// Somebody has put something somewhere.
    pub(super) fn rest(&mut self, id: ItemId) {
        self.resting.push(id);
    }

    /// Somebody has been taken along by something.
    pub(super) fn carry(&mut self, who: Who) {
        self.carried.push(who);
    }

    /// Something is not in the room any more.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.dials.retain(|dial| dial.id != id);
        self.moved.remove(&id);
    }
}

/// What has been rolled already while all rollers turn once.
#[derive(Debug, Default)]
struct Turn {
    resting: Vec<ItemId>,
    items: Vec<ItemId>,
    people: Vec<Who>,
}

/// What the square in front of a roller lets onto it.
#[derive(Debug, Clone, Copy)]
struct Front {
    tile: Tile,
    /// What is on top there.
    top: Option<ItemId>,
    /// The roller there.
    roller: Option<ItemId>,
    takes_people: bool,
    takes_furniture: bool,
    /// How much higher things come to stand.
    rise: f64,
}

/// The first of the switch's states at the speed it shows in this one.
fn mode_of(state: &str) -> i32 {
    let state = state.parse::<i32>().unwrap_or(0);
    state.div_euclid(LIGHTS).clamp(0, SPEEDS - 1) * LIGHTS
}

const fn speed_of(mode: i32) -> i32 {
    mode.div_euclid(LIGHTS)
}

/// How many cycles go by from one turn to the next at some speed.
fn cycles_at(speed: i32) -> u32 {
    u32::try_from(speed).map_or(1, |speed| speed.saturating_add(1))
}

/// Puts rollers in the order the emulator goes through them in, which is that of a hash map: by what is left of
/// their numbers, divided by its size.
fn in_order(rollers: &mut [ItemId]) {
    let size = rollers.len().saturating_mul(4).div_ceil(3);
    let mask = u32::try_from(size.next_power_of_two() - 1).unwrap_or(u32::MAX);
    rollers.sort_by_key(|id| {
        let id = id.get().cast_unsigned();
        (id ^ (id >> 16)) & mask
    });
}

impl<C> Room<C> {
    /// Writes down where every bot has got to, and how it is.
    pub(super) fn write_down_bots(&self) {
        for resident in &self.residents {
            let lodger = Box::new(resident.lodger());
            self.ledger.enter(Entry::Bot(BotEntry::Changed(lodger)));
        }
    }

    /// The same for every pet, with whatever has become of how it feels.
    pub(super) fn write_down_pets(&self) {
        for companion in &self.companions {
            let lodging = Box::new(companion.lodging());
            self.ledger.enter(Entry::Pet(PetEntry::Changed(lodging)));
        }
    }

    /// Writes down where rollers have put things.
    pub(super) fn write_down_rolled(&mut self) {
        for id in std::mem::take(&mut self.rollers.moved) {
            if let Some(item) = self.ground.arrangement.floor_item(id) {
                self.ledger.enter(Entry::Changed(item.into()));
            }
        }
        for id in std::mem::take(&mut self.rollers.moved_bots) {
            if let Some(resident) = self.residents.iter().find(|r| r.bot.id == id) {
                let lodger = Box::new(resident.lodger());
                self.ledger.enter(Entry::Bot(BotEntry::Changed(lodger)));
            }
        }
    }
}

impl<C> Drop for Room<C> {
    /// A room can be taken away at any time.
    fn drop(&mut self) {
        self.rollers.moved_bots.clear();
        self.write_down_rolled();
        self.write_down_bots();
        self.write_down_pets();
        self.empty_the_broken();
        self.put_clocks_back();
        self.write_down_passes();
    }
}

impl<C: Client> Room<C> {
    /// The switch of the room for how fast rollers go, if it has one.
    fn dial(&self) -> Option<&FloorItem> {
        let mut items = self.ground.arrangement.floor_items();
        items.find(|item| item.item.definition.kind.conduct == Conduct::SetPace)
    }

    /// How many cycles rollers rest between two turns.
    fn roller_speed(&self) -> i32 {
        if self.load.hurries_rollers() {
            return 0;
        }
        let Some(dial) = self.dial() else {
            return self.settings.rollers.speed;
        };
        let known = self.rollers.dials.iter().find(|d| d.id == dial.item.id);
        known.map_or_else(|| speed_of(mode_of(&dial.item.state)), Dial::speed)
    }

    /// Has the lights of the switch run, if they do not yet.
    pub(super) fn light_dial(&mut self) {
        let Some(dial) = self.dial() else {
            return;
        };
        let (id, mode) = (dial.item.id, mode_of(&dial.item.state));
        let mut known = self.rollers.dials.iter();
        if !known.any(|known| known.id == id && known.mode == mode) {
            self.set_dial(id, mode, None);
        }
    }

    /// Puts the switch at another speed. Where wired does that, rollers go on as fast as somebody last chose.
    pub(super) fn turn_dial(&mut self, id: ItemId, backwards: bool, by_wired: bool) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let mode = mode_of(&item.state);
        let known = self.rollers.dials.iter().find(|dial| dial.id == id);
        let held = by_wired.then(|| known.and_then(|dial| dial.held).unwrap_or(mode));
        let step = if backwards { SPEEDS - 1 } else { 1 };
        let next = (speed_of(mode) + step).rem_euclid(SPEEDS) * LIGHTS;
        self.set_dial(id, next, held);
        self.save(id);
    }

    fn set_dial(&mut self, id: ItemId, mode: i32, held: Option<i32>) {
        self.ground.arrangement.set_state(id, mode.to_string());
        self.show_state(id);
        let mut dial = Dial {
            id,
            mode,
            held,
            next: mode + 1,
            due: Countdown::default(),
        };
        dial.due = Countdown::of(cycles_at(dial.speed()));
        self.rollers.dials.retain(|dial| dial.id != id);
        self.rollers.dials.push(dial);
    }

    /// Has the lights of every switch go on.
    fn run_dials(&mut self, cycles: u32) {
        let mut lit = Vec::new();
        for dial in &mut self.rollers.dials {
            if dial.due.pass(cycles) {
                lit.push((dial.id, dial.next));
                let is_last = dial.next + 1 >= dial.mode + LIGHTS;
                dial.next = if is_last { dial.mode } else { dial.next + 1 };
                dial.due = Countdown::of(cycles_at(dial.speed()));
            }
        }
        for (id, state) in lit {
            self.ground.arrangement.set_state(id, state.to_string());
            self.show_state(id);
        }
    }

    /// Has whoever was rolled somewhere step off what they were on, and onto what is there.
    fn finish_rolling(&mut self, cycles: u32) {
        if self.rollers.landings.is_empty() {
            return;
        }
        let landings = self.rollers.landings.extract_if(.., |l| l.due.pass(cycles));
        let landings: Vec<Landing> = landings.collect();
        for landing in landings {
            if self.unit_of(landing.who).is_none_or(Unit::is_walking) {
                continue;
            }
            let top = |at| self.ground.arrangement.top(at, None).map(|t| t.item.id);
            let (left, entered) = (top(landing.from), top(landing.to));
            // They may have been rolled along with what they are on.
            if landing.on != entered {
                self.cross(landing.who, landing.from, left, entered);
            }
        }
    }

    /// What goes on by itself between two turns.
    pub(super) fn run_rollers(&mut self, cycles: u32) {
        self.finish_rolling(cycles);
        self.run_dials(cycles);
        if self.rollers.write_down.pass(cycles) {
            self.rollers.write_down = Countdown::of(WRITE_DOWN_EVERY);
            self.write_down_rolled();
        }
    }

    /// Turns the rollers of the room once if it is time for that. Whoever is taken along is told of by that alone,
    /// and not where they were as well.
    pub(super) fn turn_rollers(&mut self, moved: &mut Vec<Who>) {
        let resting = std::mem::take(&mut self.rollers.resting);
        let carried = std::mem::take(&mut self.rollers.carried);
        if self.visitors.is_empty() {
            return;
        }
        self.light_dial();
        let speed = self.roller_speed();
        if speed == -1 || self.rollers.waited < speed {
            self.rollers.waited = self.rollers.waited.saturating_add(1);
            return;
        }
        self.rollers.waited = 0;

        let items = self.ground.arrangement.floor_items();
        let rollers = items.filter(|item| item.item.definition.kind.nature == Nature::Roller);
        let mut rollers: Vec<ItemId> = rollers.map(|roller| roller.item.id).collect();
        in_order(&mut rollers);
        let mut turn = Turn {
            resting,
            items: Vec::new(),
            people: carried,
        };
        for roller in rollers {
            if !turn.resting.contains(&roller) {
                self.turn_roller(roller, &mut turn, moved);
            }
        }
        // What has been told of them does not hold them up at the next turn.
        self.rollers.carried.clear();
        self.turn_pyramids();
    }

    fn turn_roller(&mut self, id: ItemId, turn: &mut Turn, moved: &mut Vec<Who>) {
        let arrangement = &self.ground.arrangement;
        let Some(roller) = arrangement.floor_item(id).cloned() else {
            return;
        };
        let from = roller.position;
        let is_on_it = |item: &&FloorItem| {
            let other = item.item.id;
            other != id && item.z >= roller.top() && !turn.resting.contains(&other)
        };
        let mut load: Vec<FloorItem> = arrangement.at(from).filter(is_on_it).cloned().collect();
        if load.is_empty() && !self.ground.occupied.contains(from) {
            return;
        }
        let Some(tile) = self.square_before(&roller) else {
            return;
        };
        let is_loaded = |item: &FloorItem| load.iter().any(|loaded| loaded.item.id == item.item.id);
        let there = arrangement.at(tile.position());
        let there: Vec<&FloorItem> = there.filter(|item| !is_loaded(item)).collect();
        let Some(front) = self.look_before(&roller, tile, &there) else {
            return;
        };
        load.retain(|item| item.position == from && !turn.items.contains(&item.item.id));

        if front.takes_people {
            self.roll_people(&roller, &front, &load, turn, moved);
        }
        let is_free = self.settings.furniture.rollers_are_free;
        let is_chain = front.roller.is_none() || front.roller == front.top;
        if (front.takes_furniture || front.roller.is_none() || is_free)
            && is_chain
            && front.rise <= 0.0
        {
            load.sort_by(|one, other| other.z.total_cmp(&one.z));
            load.retain(|item| self.fits_before(item, &front.tile));
            for item in load {
                self.roll_furniture(&item, id, &front);
                turn.items.push(item.item.id);
            }
        }
    }

    /// The square a roller moves things to, if anything can go there. A step in the floor is skipped by a roller that
    /// leads up it to the east or the south, or down it to the north or the west.
    fn square_before(&self, roller: &FloorItem) -> Option<Tile> {
        let layout = &self.ground.layout;
        let facing = roller.rotation;
        let mut tile = *layout.tile_in_front(roller.position, facing)?;
        let climbs = matches!(facing, Direction::East | Direction::South);
        let falls = matches!(facing, Direction::North | Direction::West);
        let is_roller =
            |item: &FloorItem| matches!(item.item.definition.kind.nature, Nature::Roller);
        if (climbs || falls)
            && layout.is_step(tile.position())
            && !self.ground.arrangement.at(tile.position()).any(is_roller)
            && let Some(next) = layout.tile_in_front(tile.position(), facing)
        {
            let here = layout.tile(roller.position)?.model_height();
            let there = next.model_height();
            if (climbs && there > here) || (falls && there < here) {
                tile = *next;
            }
        }
        let is_place = match tile.state() {
            TileState::Invalid => false,
            TileState::Open | TileState::Sit | TileState::Lay => true,
            TileState::Blocked => tile.allows_stacking(),
        };
        (is_place && !self.ground.occupied.contains(tile.position())).then_some(tile)
    }

    /// What the square in front of a roller lets onto it. `None` where another roller has a load of its own.
    fn look_before(&self, roller: &FloorItem, tile: Tile, there: &[&FloorItem]) -> Option<Front> {
        let at = tile.position();
        let is_free = self.settings.furniture.rollers_are_free;
        let top = self.ground.arrangement.top(at, None).map(|top| top.item.id);
        let floor = f64::from(self.ground.layout.tile(roller.position)?.model_height());
        let (mut takes_people, mut takes_furniture) = (true, true);
        let mut next: Option<&FloorItem> = None;
        for item in there {
            let definition = &item.item.definition;
            let is_open = definition.kind.footing == Footing::WhenOpen
                && definition.kind.tread == Tread::Plain
                && item.item.state == "1";
            takes_people &= definition.allows_walking || definition.allows_sitting || is_open;
            if definition.kind.nature != Nature::Roller {
                takes_furniture = false;
                continue;
            }
            next = Some(item);
            let is_level =
                ((roller.z - floor) - (item.z - f64::from(tile.model_height()))).abs() <= LEVEL;
            let is_under = there.len() > 1 && Some(item.item.id) != top;
            if is_free || (is_level && !is_under) {
                break;
            }
            takes_people = false;
            takes_furniture = false;
        }
        let rise = match next {
            Some(_) if there.len() > 1 && !is_free => return None,
            Some(next) => next.top() - roller.top(),
            None => tile.stack_height() - roller.item.height() - floor,
        };
        Some(Front {
            tile,
            top,
            roller: next.map(|next| next.item.id),
            takes_people,
            takes_furniture: takes_furniture && tile.allows_stacking(),
            rise,
        })
    }

    /// Takes along whoever stands on a roller.
    fn roll_people(
        &mut self,
        roller: &FloorItem,
        front: &Front,
        load: &[FloorItem],
        turn: &mut Turn,
        moved: &mut Vec<Who>,
    ) {
        let (from, to) = (roller.position, front.tile.position());
        let top = self.ground.arrangement.top(to, None).cloned();
        let is_walkable = top.as_ref().is_some_and(|top| top.item.is_walkable());
        if front.roller.is_some() && !front.takes_furniture && !is_walkable {
            return;
        }
        let is_onto_roller = front.roller.is_some() && front.roller == front.top;
        let is_loaded = |top: &&FloorItem| load.iter().any(|item| item.item.id == top.item.id);
        let height = match top.as_ref().filter(|top| !is_loaded(top)) {
            None => self.ground.layout.altitude(to),
            Some(top) if top.item.definition.allows_sitting => top.z,
            Some(top) if top.item.definition.allows_lying => top.z,
            Some(top) => top.top(),
        };
        let mut taken: usize = 0;
        for who in self.everybody_on(from) {
            if turn.people.contains(&who) || matches!(who, Who::Pet(id) if self.is_ridden(id)) {
                continue;
            }
            if taken >= self.settings.rollers.carries {
                break;
            }
            let Some(unit) = self.unit_of(who) else {
                continue;
            };
            let is_lifted = !is_onto_roller && height > unit.foot() + ABOUT_AS_HIGH;
            let is_kept_out = top.as_ref().is_some_and(|top| {
                self.passages
                    .iter()
                    .any(|passage| passage.gate == top.item.id)
                    || gate(top).is_some() && !self.caller(who).passes(top)
            });
            if unit.status(Status::Move).is_some()
                || is_kept_out
                || (is_lifted && !self.settings.furniture.rollers_are_free)
            {
                continue;
            }
            taken += 1;
            turn.people.push(who);
            let (id, was, is_walking) = (unit.id(), unit.height(), unit.is_walking());
            self.leave_untold(moved, who);
            if is_walking || self.ground.occupied.contains(to) {
                continue;
            }
            let height = self.roll_horse(who, roller.item.id, (from, to), height, moved);
            self.tell(room_packet::leapt(
                id,
                Some(roller.item.id),
                (from, was),
                (to, height),
            ));
            let on = self.ground.arrangement.top(from, None);
            let on = on.map(|top| top.item.id);
            let speed = self.roller_speed();
            self.ride(who, to, height);
            if let Who::Bot(bot) = who {
                self.rollers.moved_bots.insert(bot);
            }
            self.rollers.landings.push(Landing {
                who,
                from,
                to,
                on,
                due: Countdown::of(cycles_at(speed)),
            });
        }
    }

    /// Clients are not to hear where somebody has stepped, for they are about to hear of something else.
    fn leave_untold(&mut self, moved: &mut Vec<Who>, who: Who) {
        if let Some(place) = moved.iter().position(|&other| other == who) {
            moved.remove(place);
            if let Some(unit) = self.unit_of_mut(who) {
                unit.is_up_to_date();
            }
        }
    }

    /// Has the horse somebody is on go along before them. Gives back how high they are to come.
    fn roll_horse(
        &mut self,
        who: Who,
        roller: ItemId,
        (from, to): (Position, Position),
        height: f64,
        moved: &mut Vec<Who>,
    ) -> f64 {
        let Who::Visitor(visit) = who else {
            return height;
        };
        let horse = self.companions.iter().find(|c| c.rider == Some(visit));
        let Some((pet, id, was)) = horse.map(|c| (c.pet.id, c.unit.id(), c.unit.height())) else {
            return height;
        };
        self.leave_untold(moved, Who::Pet(pet));
        self.tell(room_packet::leapt(
            id,
            Some(roller),
            (from, was),
            (to, height),
        ));
        self.ride(Who::Pet(pet), to, height);
        height + IN_THE_SADDLE
    }

    /// Whether something on a roller can be on the square in front with all of it.
    fn fits_before(&self, item: &FloorItem, front: &Tile) -> bool {
        let layout = &self.ground.layout;
        let moved = FloorItem {
            position: front.position(),
            ..item.clone()
        };
        if item.footprint().count() <= 1 {
            return true;
        }
        moved.footprint().all(|square| {
            let Some(tile) = layout.tile(square) else {
                return false;
            };
            if tile.state() == TileState::Invalid {
                return false;
            }
            let is_free = square == front.position()
                || (tile.allows_stacking()
                    && tile.stack_height() <= front.stack_height() + ABOUT_AS_HIGH);
            item.footprint().any(|was| was == square)
                || (is_free && !self.ground.occupied.contains(square))
        })
    }

    /// Takes something along to the square in front of a roller.
    fn roll_furniture(&mut self, was: &FloorItem, roller: ItemId, front: &Front) {
        let id = was.item.id;
        let (from, to) = (
            (was.position, was.z),
            (front.tile.position(), was.z + front.rise),
        );
        self.free_fixture(id);
        self.roll_from_under(was);
        let Some(mut moved) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        (moved.position, moved.z) = to;
        let mut squares: Vec<Position> = was.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.ground.arrangement.put(moved.clone());
        self.stir(&moved.item);
        self.stack_totem(&moved, was.position);
        self.close_passage(id);
        self.close_area(was);
        self.tell_heights(&squares);
        self.tell(room_packet::rolled(id, from, to, Some(roller)));
        self.rollers.moved.insert(id);
    }

    /// Something is about to be rolled away. Whoever is still there comes to have its effect, oddly enough, and a
    /// plate goes by who is on it now.
    fn roll_from_under(&mut self, was: &FloorItem) {
        let id = was.item.id;
        let squares: Vec<Position> = was.footprint().collect();
        match was.item.definition.kind.tread {
            Tread::Gate(Gate::Guild) => {
                self.ground.arrangement.set_state(id, "0".to_owned());
                self.show_state(id);
                return;
            }
            Tread::Plate { .. } | Tread::Costume => self.press_down(id),
            Tread::Exercise => {
                for (who, _) in self.people_on(&squares) {
                    self.stop_working_out(who, id);
                }
                return;
            }
            _ => {}
        }
        let service = &was.item.definition.service;
        for (who, _) in self.people_on(&squares) {
            let effect = self.gender_of(who).map_or(0, |g| service.effect_on(g));
            if effect > 0 && self.effect_of(who) != effect {
                self.give(who, Goods::Effect, effect, None);
            }
        }
    }

    /// Everybody on a square: people, then bots, then pets.
    fn everybody_on(&self, at: Position) -> Vec<Who> {
        let people = self.visitors.iter();
        let people = people.map(|v| (Who::Visitor(v.visit), v.unit.position()));
        let bots = self.residents.iter();
        let bots = bots.map(|r| (Who::Bot(r.bot.id), r.unit.position()));
        let pets = self.companions.iter();
        let pets = pets.map(|c| (Who::Pet(c.pet.id), c.unit.position()));
        let all = people.chain(bots).chain(pets);
        all.filter(|(_, is_at)| *is_at == at)
            .map(|(who, _)| who)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{in_order, mode_of};
    use crate::ItemId;

    #[test]
    fn rollers_go_in_the_order_of_a_hash_map() {
        // As a HashMap with these keys, put in as they stand here, gives them back in Java.
        let mut ids = [100, 7, 65_540, 12, 23, 4].map(ItemId::new);
        in_order(&mut ids);
        assert_eq!(ids, [100, 12, 4, 65_540, 7, 23].map(ItemId::new));
    }

    #[test]
    fn a_switch_shows_its_speed_in_every_state() {
        let modes = ["", "x", "-4", "0", "2", "3", "8", "9", "11", "40"].map(mode_of);
        assert_eq!(modes, [0, 0, 0, 0, 0, 3, 6, 9, 9, 9]);
    }
}
