//! Sees how much a hotel can carry: a crowd that walks and talks, a room full of wired, and many full rooms at once.
//!
//! ```bash
//! cargo run --release -p polaris-game --example load -- crowd 1500
//! cargo run --release -p polaris-game --example load -- wired 7000
//! cargo run --release -p polaris-game --example load -- wired 7000 free
//! cargo run --release -p polaris-game --example load -- hotel 50 100
//! ```
//!
//! There is no network and no database in it. What is sent is counted and thrown away, so it says how long the rooms take
//! and not how long the clients do. `free` lets wired do as much as it wants to, rather than as much as a hotel does that
//! says nothing about it.

#![allow(
    clippy::indexing_slicing,
    clippy::integer_division,
    clippy::print_stdout,
    clippy::unwrap_used,
    reason = "somebody reads it"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use polaris_game::furniture::wired::{
    Beat, Deed, Delay, Effect, FurniSource, Picks, Setup, Trigger,
};
use polaris_game::furniture::{
    Definition, Drawing, FloorItem, Item, Kind, Mount, Nature, Owner, Service, Stage,
};
use polaris_game::room::pet::Words;
use polaris_game::room::profile::{Backdrop, Gender, GroupRole, NameStyle, Pose};
use polaris_game::{
    Arrangement, Arrival, Census, Client, Command, Departure, Direction, Ears, Emotion, Entry,
    Headway, ItemId, Keys, Layout, Ledger, Line, MonitorRules, Pace, Position, Presence, Profile,
    Rights, Room, Settings, Understanding, VisitId, Voice, WiredPass, WiredRules,
};
use polaris_protocol::Packet;
use polaris_runtime::{Room as _, RoomId, ShardConfig, ShardPool, Tick};

/// How many squares a room is wide and long.
const SIDE: u16 = 64;

/// How long a cycle is.
const CYCLE: Duration = Duration::from_millis(500);

/// Somebody who is told things, and forgets them.
#[derive(Debug, Clone, Default)]
struct Deaf(Arc<Told>);

#[derive(Debug, Default)]
struct Told {
    packets: AtomicU64,
    bytes: AtomicU64,
}

impl Client for Deaf {
    fn send(&self, packet: &Packet) {
        let packet = std::hint::black_box(packet.clone());
        self.0.packets.fetch_add(1, Ordering::Relaxed);
        let bytes = u64::try_from(packet.frame().len()).unwrap();
        self.0.bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    fn left(self, _: Departure) {}
}

/// Nothing is written down.
struct Shredder;

impl Ledger for Shredder {
    fn enter(&self, _: Entry) {}
}

/// Chance that is the same each time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u16) -> u16 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u16::try_from(self.0 % u64::from(most)).unwrap()
    }

    fn square(&mut self) -> Position {
        Position::new(self.below(SIDE), self.below(SIDE))
    }
}

fn owner() -> Owner {
    Owner {
        id: 1,
        name: "owner".into(),
    }
}

fn piece(id: i32, setup: Option<&Setup>, position: Position, z: f64) -> FloorItem {
    let mut kind = Kind::named(setup.map_or("default", |_| "wf_act_toggle_state"));
    if let Some(setup) = setup {
        kind.nature = Nature::Wired(Some(setup.kind()));
    }
    FloorItem {
        item: Item {
            id: ItemId::new(id),
            definition: Arc::new(Definition {
                id: if setup.is_some() { 1 } else { 2 },
                sprite: 1,
                name: "thing".to_owned(),
                title: "Thing".to_owned(),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: 0.1,
                heights: Vec::new(),
                allows_stacking: true,
                allows_walking: true,
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states: 3,
                kind,
                service: Service::default(),
                drawing: Drawing::default(),
            }),
            owner: owner(),
            borrower: None,
            state: "0".to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position,
        rotation: Direction::North,
        z,
    }
}

/// A room with so many boxes, two to a stack: one goes off every twentieth of a second, which is as often as any can, and
/// the other changes the state of something.
fn room(id: i32, boxes: i32, is_free: bool) -> Room<Deaf> {
    let row = "0".repeat(usize::from(SIDE));
    let map = vec![row; usize::from(SIDE)].join("\r\n");
    let layout = Layout::parse(&map, 0, 1, 2).unwrap();
    let mut wired = WiredRules::default();
    if is_free {
        wired.monitor = MonitorRules {
            work: u32::MAX,
            events: u32::MAX,
            timers: u32::MAX,
            signals: u32::MAX,
            ..MonitorRules::default()
        };
    }
    let settings = Settings {
        owner: owner(),
        wired,
        ..Settings::default()
    };
    let (mut floor, mut setups) = (Vec::new(), Vec::new());
    for stack in 0..boxes / 2 {
        let at = |number: i32| u16::try_from(number).unwrap();
        let side = i32::from(SIDE);
        let place = stack % (side * side);
        let position = Position::new(at(place % side), at(place / side));
        let lamp = 1_000_000 + stack;
        let trigger = Setup::Trigger(Trigger::Every(Beat::Short, 50));
        let effect = Setup::Effect(Effect {
            delay: Delay::of(0).unwrap(),
            deed: Deed::Toggle {
                picks: Picks {
                    source: FurniSource::Picked,
                    items: vec![ItemId::new(lamp)],
                },
                backwards: false,
            },
        });
        floor.push(piece(lamp, None, position, 0.0));
        for (number, setup, z) in [(2 * stack + 1, trigger, 0.1), (2 * stack + 2, effect, 0.2)] {
            floor.push(piece(number, Some(&setup), position, z));
            setups.push((ItemId::new(number), setup));
        }
    }
    Room::new(
        RoomId::new(id),
        layout,
        settings,
        Arrangement::new(floor, [], false),
        Shredder,
    )
    .with_wired(setups, Arc::new(Census::default()))
}

fn arrival(user: i32, client: &Deaf) -> Arrival<Deaf> {
    Arrival {
        by: None,
        visit: VisitId::new(u64::try_from(user).unwrap()),
        profile: Profile {
            id: user,
            name: format!("user {user}"),
            motto: "I am here to be counted".to_owned(),
            figure: "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.fa-1201.ca-1804-64".to_owned(),
            gender: Gender::Female,
            backdrop: Backdrop::default(),
            pose: Pose::default(),
            name_style: NameStyle::default(),
            favourite_group: None,
            group_role: GroupRole::None,
            groups: Vec::new(),
            achievement_score: 0,
            badge_rank: None,
            tags: Vec::new(),
        },
        rights: Rights::None,
        presence: Presence::default(),
        ears: Ears::default(),
        words: Words::default(),
        keys: Keys::default(),
        wired: WiredPass::default(),
        understands: Understanding::default(),
        pocket: Arc::default(),
        headway: Headway::default(),
        muted_until: 0,
        silenced_until: 0,
        effect: 0,
        effect_for: 0,
        pace: Pace::Walk,
        welcome: Vec::new(),
        afterword: Vec::new(),
        sent: None,
        poll: None,
        client: client.clone(),
    }
}

/// What so many people do in a cycle: a quarter of them goes somewhere else, and an eighth says something.
fn doings(people: i32, dice: &mut Dice) -> Vec<Command<Deaf>> {
    let mut doings = Vec::new();
    for user in 1..=people {
        let visit = VisitId::new(u64::try_from(user).unwrap());
        if dice.below(4) == 0 {
            doings.push(Command::Walk(visit, dice.square()));
        }
        if dice.below(8) == 0 {
            let line = Line {
                voice: Voice::Talk,
                text: "does anybody here know the way to the pool?".to_owned(),
                emotion: Emotion::None,
                bubble: 0,
                colour: String::new(),
                stirs: None,
            };
            doings.push(Command::Say(visit, Box::new(line)));
        }
    }
    doings
}

/// How long something took each time.
fn told(what: &str, mut took: Vec<Duration>) {
    took.sort_unstable();
    let all: Duration = took.iter().sum();
    let mean = all / u32::try_from(took.len()).unwrap();
    let at = |hundredths: usize| took[(took.len() - 1) * hundredths / 100];
    println!(
        "  {what:<28} mean {mean:>10.2?}   half {:>10.2?}   99% {:>10.2?}   worst {:>10.2?}",
        at(50),
        at(99),
        at(100)
    );
}

fn one_room(people: i32, boxes: i32, is_free: bool, cycles: u32) {
    let client = Deaf::default();
    let mut room = room(1, boxes, is_free);
    let mut dice = Dice(88_172_645_463_325_252);
    let begun = Instant::now();
    for user in 1..=people {
        room.apply(Command::Enter(Box::new(arrival(user, &client))));
        room.apply(Command::Walk(
            VisitId::new(u64::try_from(user).unwrap()),
            dice.square(),
        ));
        if user % 10 == 0 {
            room.tick(Tick {
                count: 0,
                skipped: 0,
            });
        }
    }
    println!("  {people} came in within {:.2?}", begun.elapsed());
    let before = client.0.packets.load(Ordering::Relaxed);
    let bytes = client.0.bytes.load(Ordering::Relaxed);
    let (mut asked, mut ran, mut whole) = (Vec::new(), Vec::new(), Vec::new());
    for count in 0..cycles {
        let doings = doings(people, &mut dice);
        let begun = Instant::now();
        for command in doings {
            room.apply(command);
        }
        let done = begun.elapsed();
        room.tick(Tick {
            count: count.into(),
            skipped: 0,
        });
        asked.push(done);
        ran.push(begun.elapsed().saturating_sub(done));
        whole.push(begun.elapsed());
    }
    told("what they ask for", asked);
    told("the cycle", ran);
    told("both, of 500 ms", whole);
    let packets = client.0.packets.load(Ordering::Relaxed) - before;
    let bytes = client.0.bytes.load(Ordering::Relaxed) - bytes;
    let cycles = u64::from(cycles);
    println!(
        "  {} packets and {} KB in a cycle",
        packets / cycles,
        bytes / cycles / 1024
    );
}

fn hotel(rooms: i32, people: i32, boxes: i32) {
    let config = ShardConfig::default();
    println!("  {} workers", config.workers);
    let pool = ShardPool::spawn(config).unwrap();
    let client = Deaf::default();
    for id in 1..=rooms {
        pool.insert(room(id, boxes, false)).unwrap();
        for user in 1..=people {
            let command = Command::Enter(Box::new(arrival(user, &client)));
            pool.send(RoomId::new(id), command).unwrap();
        }
    }
    let mut dice = Dice(88_172_645_463_325_252);
    let mut took = Vec::new();
    let mut late = 0;
    for cycle in 0..40 {
        let begun = Instant::now();
        for id in 1..=rooms {
            for command in doings(people, &mut dice) {
                pool.send(RoomId::new(id), command).unwrap();
            }
        }
        std::thread::sleep(CYCLE.saturating_sub(begun.elapsed()));
        let asked = Instant::now();
        let pulses = pool.survey().recv_timeout(Duration::from_secs(5));
        if cycle < 10 {
            continue;
        }
        late += u32::from(asked.elapsed() > CYCLE);
        took.extend(pulses.into_iter().flatten().map(|pulse| pulse.took));
    }
    told("a cycle of a room", took);
    println!("  {late} of 30 times it took more than a cycle to be answered");
}

fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let number = |place: usize, usual: i32| {
        let asked = asked.get(place).and_then(|asked| asked.parse().ok());
        asked.unwrap_or(usual)
    };
    let is_free = asked.iter().any(|asked| asked == "free");
    match asked.first().map(String::as_str) {
        Some("crowd") => one_room(number(1, 1_500), number(2, 0), is_free, 60),
        Some("wired") => one_room(number(2, 20), number(1, 7_000), is_free, 60),
        Some("hotel") => hotel(number(1, 50), number(2, 100), number(3, 0)),
        _ => println!(
            "crowd [people] [boxes], wired [boxes] [people], or hotel [rooms] [people] [boxes]"
        ),
    }
}
