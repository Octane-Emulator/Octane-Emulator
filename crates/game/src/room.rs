//! A room with people in it, running.
//!
//! [`Room`] puts the floor, the units and the rules together and is what the runtime cycles. It is
//! driven by [`Command`]s from outside and by its own clock, and answers by sending packets to the
//! [`Client`]s of the people in it. It never waits, locks or reads the time.
//!
//! # One cycle
//!
//! 1. Whoever stepped onto the door in the last cycle leaves. That is the half second the client
//!    needs to draw the step.
//! 2. Everybody is taken in turn, in the order they came in: they grow idle, and take a step. The
//!    others move out of the way or into it as it happens, so somebody may step where the one before
//!    them has just left.
//! 3. Whoever has been idle for too long leaves.
//! 4. Everybody hears, in one packet, of all who moved.
//!
//! The order in the second step is where this is stricter than the reference implementation, which
//! goes by a hash map's.
//!
//! # What a room does not decide
//!
//! Who may come in. Passwords, bans, full rooms and doorbells are settled before
//! [`Command::Enter`] is sent.

use polaris_protocol::WriteError;
use polaris_runtime::{Next, RoomId, Tick};
use tracing::error;

use crate::idle::{IdleRules, Idleness};
use crate::layout::Layout;
use crate::packet::{self, Packet};
use crate::path::{Floor, Occupied, Rules, Search};
use crate::profile::Profile;
use crate::status::Status;
use crate::tile::Position;
use crate::unit::{StatusRecord, Unit};
use crate::visitor::{Clicks, Client, Departure, VisitId, Visitor};

/// How many cycles a room stays open with nobody in it: half a minute.
const EMPTY_CYCLES: u32 = 60;

/// How a room is set up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How its people may walk. The room fills in where the door is.
    pub walking: Rules,
    /// Whether stepping onto the door leaves the room.
    pub leave_by_door: bool,
    /// How long people may do nothing, or `None` to let them.
    pub idling: Option<IdleRules>,
    /// How high the walls are, or `-1` for as high as the floor makes them.
    pub wall_height: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            walking: Rules::default(),
            leave_by_door: true,
            idling: Some(IdleRules::default()),
            wall_height: -1,
        }
    }
}

/// Somebody about to come in.
#[derive(Debug)]
pub struct Arrival<C> {
    /// The visit, by which they are known from now on.
    pub visit: VisitId,
    /// What the others see of them.
    pub profile: Profile,
    /// Whether the room is theirs.
    pub is_owner: bool,
    /// How to reach them.
    pub client: C,
}

/// What can be asked of a room. One that names a visit that is over is ignored.
#[derive(Debug)]
pub enum Command<C> {
    /// Somebody comes in, at the door.
    Enter(Box<Arrival<C>>),
    /// Somebody goes, to another room or out of the hotel. Their client is not shown the hotel view:
    /// whoever asks knows where they are going.
    Leave(VisitId),
    /// Somebody clicked a square to walk there.
    Walk(VisitId, Position),
    /// Somebody clicked a square to look at it.
    Look(VisitId, Position),
}

/// A room with people in it.
#[derive(Debug)]
pub struct Room<C> {
    id: RoomId,
    settings: Settings,
    ground: Ground,
    /// In the order they came in.
    visitors: Vec<Visitor<C>>,
    /// The number the next unit gets. Never given out twice while the room is open, so that a client
    /// cannot take somebody new for somebody who has left.
    next_unit: i32,
    empty_cycles: u32,
}

impl<C: Client> Room<C> {
    /// A room with nobody in it yet.
    #[must_use]
    pub fn new(id: RoomId, layout: Layout, settings: Settings) -> Self {
        Self {
            id,
            settings,
            ground: Ground::new(layout, settings.walking),
            visitors: Vec::new(),
            next_unit: 0,
            empty_cycles: 0,
        }
    }

    fn enter(&mut self, arrival: Arrival<C>) {
        // Nobody is in a room twice.
        let user = arrival.profile.id;
        self.show_out(Departure::Replaced, |visitor| visitor.profile.id == user);

        let door = self.ground.layout.door();
        let height = self
            .ground
            .layout
            .tile(door)
            .map(|tile| tile.stack_height());
        let mut visitor = Visitor {
            visit: arrival.visit,
            profile: arrival.profile,
            is_owner: arrival.is_owner,
            client: arrival.client,
            unit: Unit::new(
                self.next_unit,
                door,
                height.unwrap_or_default(),
                self.ground.layout.door_direction(),
            ),
            idleness: Idleness::default(),
            clicks: Clicks::default(),
            is_leaving: false,
        };

        // Put together before they are in: were they in a room that cannot describe them, nobody who
        // came in after them could be told who is there.
        let introduction = packet::users([(&visitor.profile, &visitor.unit)]);
        let Some(introduction) = self.sound(introduction) else {
            visitor.client.left(Departure::Unpresentable);
            return;
        };
        let status = self.sound(packet::user_status(&[visitor.unit.announce()]));

        self.broadcast(&introduction);
        if let Some(status) = status {
            self.broadcast(&status);
        }

        self.next_unit = self.next_unit.wrapping_add(1);
        self.ground.occupied.insert(door);
        self.visitors.push(visitor);
        self.empty_cycles = 0;
        self.describe_to_newcomer();
    }

    /// Tells the last to come in what the room looks like and who is in it, themselves included.
    fn describe_to_newcomer(&mut self) {
        let layout = &self.ground.layout;
        let mut packets = vec![
            packet::height_map(layout),
            packet::floor_model(layout, self.settings.wall_height),
            packet::users(self.visitors.iter().map(|v| (&v.profile, &v.unit))),
        ];

        // Between cycles nobody is on their way from one square to the next, so telling one client
        // about a unit takes nothing away from what the others hear of it at the next cycle.
        let records: Vec<StatusRecord> = self
            .visitors
            .iter_mut()
            .map(|visitor| visitor.unit.announce())
            .collect();
        packets.push(packet::user_status(&records));
        packets.extend(
            self.visitors
                .iter()
                .filter(|visitor| visitor.idleness.is_asleep())
                .map(|visitor| packet::user_idle(visitor.unit.id(), true)),
        );

        let Some(newcomer) = self.visitors.last() else {
            return;
        };
        for packet in packets {
            if let Some(packet) = self.sound(packet) {
                newcomer.client.send(&packet);
            }
        }
    }

    fn walk(&mut self, visit: VisitId, to: Position) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if visitor.clicks.admit(to) && visitor.walk(&mut self.ground, to) {
            let unit = visitor.unit.id();
            self.tell_idle(unit, false);
        }
    }

    fn look(&mut self, visit: VisitId, at: Position) {
        if self.ground.layout.holds(at)
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.look(at);
        }
    }

    /// Everybody's turn: they grow idle, then take a step. Gives back what the clients have to hear.
    fn take_turns(&mut self, cycles: u32) -> Vec<StatusRecord> {
        let mut dozing = Vec::new();
        let mut records = Vec::new();

        for visitor in &mut self.visitors {
            let unit = visitor.unit.id();
            if let Some(rules) = self.settings.idling
                && visitor.idleness.pass(cycles, rules)
            {
                dozing.push((unit, true));
            }
            if let Some(to) = visitor.clicks.renew()
                && visitor.walk(&mut self.ground, to)
            {
                dozing.push((unit, false));
            }

            let from = visitor.unit.position();
            if self.ground.step(&mut visitor.unit) {
                records.push(visitor.unit.announce());
            }
            let now_at = visitor.unit.position();
            if now_at != from {
                if visitor.idleness.stir() {
                    dozing.push((unit, false));
                }
                visitor.is_leaving |=
                    self.settings.leave_by_door && now_at == self.ground.layout.door();
            }
        }

        for (unit, asleep) in dozing {
            self.tell_idle(unit, asleep);
        }
        records
    }

    /// Ends the visits of everybody `whom` is true of.
    fn show_out(&mut self, why: Departure, whom: impl Fn(&Visitor<C>) -> bool) {
        while let Some(index) = self.visitors.iter().position(&whom) {
            let visitor = self.visitors.remove(index);
            self.ground.occupied.remove(visitor.unit.position());
            if let Some(packet) = self.sound(packet::user_removed(visitor.unit.id())) {
                self.broadcast(&packet);
            }
            if why.shows_hotel_view()
                && let Some(packet) = self.sound(packet::hotel_view())
            {
                visitor.client.send(&packet);
            }
            visitor.client.left(why);
        }
    }

    fn tell_idle(&self, unit: i32, asleep: bool) {
        if let Some(packet) = self.sound(packet::user_idle(unit, asleep)) {
            self.broadcast(&packet);
        }
    }

    fn broadcast(&self, packet: &Packet) {
        for visitor in &self.visitors {
            visitor.client.send(packet);
        }
    }

    /// A packet, if it could be put together. One that could not is a fault of ours, and is
    /// reported; the room goes on without it.
    fn sound(&self, packet: Result<Packet, WriteError>) -> Option<Packet> {
        packet
            .inspect_err(|error| error!(room = %self.id, %error, "a packet could not be written"))
            .ok()
    }
}

impl<C: Client> polaris_runtime::Room for Room<C> {
    type Command = Command<C>;

    fn id(&self) -> RoomId {
        self.id
    }

    fn apply(&mut self, command: Self::Command) {
        match command {
            Command::Enter(arrival) => self.enter(*arrival),
            Command::Leave(visit) => {
                self.show_out(Departure::Asked, |visitor| visitor.visit == visit);
            }
            Command::Walk(visit, to) => self.walk(visit, to),
            Command::Look(visit, at) => self.look(visit, at),
        }
    }

    fn tick(&mut self, tick: Tick) -> Next {
        // Dropped cycles took no steps, but the time they stood for went by.
        let cycles = tick.skipped.saturating_add(1);

        self.show_out(Departure::Door, |visitor| visitor.is_leaving);

        let records = self.take_turns(cycles);
        if let Some(rules) = self.settings.idling {
            self.show_out(Departure::Idle, |visitor| {
                !visitor.is_owner && visitor.idleness.has_outstayed(rules)
            });
        }
        if !records.is_empty()
            && let Some(packet) = self.sound(packet::user_status(&records))
        {
            self.broadcast(&packet);
        }

        if !self.visitors.is_empty() {
            return Next::Run;
        }
        self.empty_cycles = self.empty_cycles.saturating_add(cycles);
        if self.empty_cycles > EMPTY_CYCLES {
            Next::Close
        } else {
            Next::Run
        }
    }
}

impl<C> Visitor<C> {
    /// Sends them to a square, and says whether they were asleep and are not any more.
    fn walk(&mut self, ground: &mut Ground, to: Position) -> bool {
        if to == self.unit.position() {
            return false;
        }
        let woke = self.idleness.stir();
        ground.send(&mut self.unit, to);
        woke
    }

    /// Turns them towards a square, unless they are asleep or on their way somewhere.
    fn look(&mut self, at: Position) {
        let is_moving = self.unit.is_walking() || self.unit.status(Status::Move).is_some();
        if !is_moving && !self.idleness.is_asleep() {
            self.unit.look_at(at);
        }
    }
}

/// What units walk on, and what finding their way takes.
///
/// A unit is no obstacle to itself, so it is lifted off the floor for as long as it is thinking or
/// stepping.
#[derive(Debug)]
struct Ground {
    layout: Layout,
    rules: Rules,
    occupied: Occupied,
    search: Search,
}

impl Ground {
    fn new(layout: Layout, rules: Rules) -> Self {
        Self {
            rules: Rules {
                door: Some(layout.door()),
                ..rules
            },
            occupied: Occupied::for_floor(layout.width(), layout.length()),
            search: Search::new(),
            layout,
        }
    }

    /// Sends a unit somewhere. A square nobody can stand on is no destination, and leaves the unit
    /// going where it was going.
    fn send(&mut self, unit: &mut Unit, to: Position) {
        if !self.layout.tile(to).is_some_and(|tile| tile.is_walkable()) {
            return;
        }
        self.occupied.remove(unit.position());
        let floor = Floor::new(&self.layout, &self.occupied);
        unit.send_to(&mut self.search, &floor, &self.rules, to);
        self.occupied.insert(unit.position());
    }

    /// One cycle of a unit. Says whether the clients have to be told of it.
    fn step(&mut self, unit: &mut Unit) -> bool {
        self.occupied.remove(unit.position());
        let floor = Floor::new(&self.layout, &self.occupied);
        let changed = unit.tick(&floor, &self.rules);
        self.occupied.insert(unit.position());
        changed
    }
}
