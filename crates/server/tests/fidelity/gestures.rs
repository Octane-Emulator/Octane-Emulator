//! What comes of dancing, waving, holding up signs and respecting people, held to what the emulator's own classes make of
//! the same.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::{
    Definition, Drawing, FloorItem, Item, ItemId, Kind, Mount, Owner, Service, Stage as Look,
};
use polaris_game::room::packet;
use polaris_game::room::pet::Words;
use polaris_game::room::profile::GroupRole;
use polaris_game::{
    Arrangement, Arrival, Client, Command, Departure, Direction, Ears, Entry, Gear, Gesture,
    Headway, Keys, Layout, Ledger, Pace, Position, Presence, Rights, Room, Settings, Stage,
    Understanding, VisitId, WiredPass,
};
use polaris_protocol::Packet;
use polaris_runtime::{Room as _, RoomId, Tick};
use polaris_server::respect::{
    is_action, is_action_of_club, is_dance, is_dance_of_club, stages, tags_of,
};
use polaris_server::sample;

/// What people are seen to do.
const SEEN: [u16; 5] = [1631, 1640, 1797, 2233, 2815];
/// Why nobody is respected.
const NOTICE: u16 = 909;
/// Whoever may open and close a vote. They come in last, and stay at the door.
const KEEPER: i32 = 99;

type Lines = Arc<Mutex<Vec<String>>>;

/// What the keeper sees everybody do, and what everybody else is told alone.
#[derive(Debug, Clone)]
struct Ear(i32, Lines);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        let header = packet.header().get();
        let line = match self.0 {
            KEEPER if SEEN.contains(&header) => format!("all:{}", super::hex(packet)),
            user if header == NOTICE => format!("{user}:{}", super::hex(packet)),
            _ => return,
        };
        self.1.lock().unwrap().push(line);
    }

    fn left(self, _: Departure) {}
}

/// What people have done that quests ask for, and whom somebody wants to respect.
#[derive(Debug, Clone, Default)]
struct Pages(Lines, Arc<Mutex<Vec<(VisitId, VisitId)>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        let line = match entry {
            Entry::Strove(user, goal) => format!("goal:{user}={}/1", goal.name()),
            Entry::Changed(record) => {
                format!(
                    "item:{}={}",
                    record.id.get(),
                    record.state.replace(',', "/")
                )
            }
            Entry::Respects(by, whom) => return self.1.lock().unwrap().push((by, whom)),
            _ => return,
        };
        self.0.lock().unwrap().push(line);
    }
}

fn item(id: i32, name: &str, state: &str, position: Position) -> FloorItem {
    let item = Item {
        borrower: None,
        chest: None,
        scores: None,
        window: None,
        id: ItemId::new(id),
        definition: Arc::new(Definition {
            id: 1,
            title: String::new(),
            sprite: 1,
            name: name.to_owned(),
            mount: Mount::Floor,
            width: 1,
            length: 1,
            height: 0.0,
            heights: Vec::new(),
            allows_stacking: true,
            allows_walking: true,
            allows_sitting: false,
            allows_lying: false,
            is_invisible: false,
            states: 1,
            kind: Kind::named(if name == "vote" {
                "vote_counter"
            } else {
                "default"
            }),
            service: Service::default(),
            drawing: Drawing::default(),
        }),
        owner: Owner {
            id: 7,
            name: "seven".into(),
        },
        state: state.to_owned(),
        limited: None,
        rented_for: -1,
        allows_underpass: false,
        stage: Look::default(),
        leads_to: None,
        crest: None,
        colour: None,
        video: None,
        growth: None,
    };
    FloorItem {
        item,
        position,
        rotation: Direction::North,
        z: 0.0,
    }
}

/// A room as the golden file sets it out.
#[derive(Default)]
struct Plan {
    stage: Option<Stage>,
    items: Vec<FloorItem>,
    /// Everybody, how often they may respect somebody, and how often they have been respected.
    people: Vec<(i32, i32, i32)>,
}

struct Hall {
    room: Room<Ear>,
    pages: Pages,
    left: HashMap<i32, i32>,
    received: HashMap<i32, i32>,
}

fn visit(user: i32) -> VisitId {
    VisitId::new(user.unsigned_abs().into())
}

fn user(visit: VisitId) -> i32 {
    (1..100).find(|&user| self::visit(user) == visit).unwrap()
}

impl Hall {
    fn new(plan: Plan) -> Self {
        let pages = Pages::default();
        let settings = Settings {
            gear: Arc::new(Gear {
                stage: plan.stage,
                ..Gear::default()
            }),
            ..Settings::default()
        };
        let room = Room::new(
            RoomId::new(1),
            Layout::parse("0000000\r0000000", 0, 1, 2).unwrap(),
            settings,
            Arrangement::new(plan.items, [], false),
            pages.clone(),
        );
        let mut hall = Self {
            room: room.with_variables([], 1_000_000),
            pages,
            left: HashMap::new(),
            received: HashMap::new(),
        };
        for &(user, left, received) in &plan.people {
            hall.enter(user, Rights::None);
            let to = Position::new(u16::try_from(7 - user).unwrap(), 1);
            hall.room.apply(Command::Walk(visit(user), to));
            for _ in 0..10 {
                hall.tick();
            }
            hall.left.insert(user, left);
            hall.received.insert(user, received);
        }
        hall.enter(KEEPER, Rights::Owner);
        hall.tick();
        hall.pages.0.lock().unwrap().clear();
        hall
    }

    fn enter(&mut self, user: i32, rights: Rights) {
        self.room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            visit: visit(user),
            pocket: Arc::default(),
            sent: None,
            headway: Headway::default(),
            profile: sample::account(user).profile(GroupRole::None),
            rights,
            presence: Presence::default(),
            ears: Ears::default(),
            words: Words::default(),
            keys: Keys::default(),
            wired: WiredPass::default(),
            understands: Understanding::default(),
            muted_until: 0,
            silenced_until: 0,
            effect: 0,
            effect_for: 0,
            pace: Pace::Walk,
            welcome: Vec::new(),
            poll: None,
            afterword: Vec::new(),
            client: Ear(user, Arc::clone(&self.pages.0)),
        })));
    }

    fn tick(&mut self) {
        self.room.tick(Tick {
            count: 0,
            skipped: 0,
        });
    }

    /// Somebody wants to respect somebody. What the hotel does of it is done here.
    fn respect(&mut self, by: i32, whom: i32) {
        if by == whom || self.left[&by] <= 0 {
            return;
        }
        self.room.apply(Command::WantToRespect(visit(by), whom));
        for (by, whom) in std::mem::take(&mut *self.pages.1.lock().unwrap()) {
            let (by, whom) = (user(by), user(whom));
            *self.left.get_mut(&by).unwrap() -= 1;
            let received = self.received.get_mut(&whom).unwrap();
            *received += 1;
            self.room
                .apply(Command::Respected(visit(by), whom, *received));
            for line in [
                format!("feat:{by}=RespectGiven"),
                format!("feat:{whom}=RespectEarned"),
                format!("goal:{by}=GIVE_RESPECT/1"),
            ] {
                self.pages.0.lock().unwrap().push(line);
            }
        }
    }

    fn take(&self) -> Vec<String> {
        in_order(std::mem::take(&mut *self.pages.0.lock().unwrap()))
    }
}

/// What everybody sees in the order they see it, and then the rest, of which nobody sees in what order it comes.
fn in_order(lines: Vec<String>) -> Vec<String> {
    let is_seen = |line: &String| line.starts_with("all:");
    let (seen, mut rest): (Vec<_>, Vec<_>) = lines.into_iter().partition(is_seen);
    rest.sort();
    seen.into_iter().chain(rest).collect()
}

/// Which of what somebody does comes first is by chance with the emulator. Here a sign comes after what they may do.
fn sign_last(line: &str) -> String {
    const SIGN: &str = "2f7369676e20";
    const RIGHTS: &str = "666c61746374726c20302f";
    line.split_once(SIGN)
        .and_then(|(before, rest)| Some((before, rest.strip_suffix(RIGHTS)?)))
        .map_or_else(
            || line.to_owned(),
            |(before, sign)| format!("{before}2f{RIGHTS}{}{sign}", &SIGN[2..]),
        )
}

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn number<T: std::str::FromStr>(written: &str) -> T {
    written.parse().unwrap_or_else(|_| panic!("{written}"))
}

fn golden() -> String {
    let path = std::env::var("POLARIS_GESTURES_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/gestures.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

#[test]
#[ignore = "gestures.txt is made, and is still to be put into tests/golden by hand"]
fn who_may_do_what_and_what_a_stage_is_are_as_in_the_emulator() {
    let mut compared = 0;
    for whole in golden().lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        match line[..] {
            ["may", what, acts, of_club, dances, dances_of_club] => {
                let what = number(what);
                let ours = [
                    is_action(what),
                    is_action_of_club(what),
                    is_dance(what),
                    is_dance_of_club(what),
                ];
                let theirs = [acts, of_club, dances, dances_of_club].map(|flag| flag == "true");
                assert_eq!(ours, theirs, "{whole}");
            }
            ["names", list, names] => {
                let theirs = names.split(',').filter(|name| !name.is_empty()).map(text);
                assert!(stages(&text(list)).into_iter().eq(theirs), "{whole}");
            }
            ["tags", unit, tags, sent] => {
                let ours = packet::tags(number(unit), &tags_of(&text(tags))).unwrap();
                assert_eq!(super::hex(&ours), sent, "{whole}");
            }
            _ => continue,
        }
        compared += 1;
    }
    assert_eq!(compared, 389);
}

#[test]
#[ignore = "gestures.txt is made, and is still to be put into tests/golden by hand"]
fn people_dance_wave_vote_and_respect_as_in_the_emulator() {
    let golden = golden();
    let (mut plan, mut hall) = (Plan::default(), None);
    let mut compared = 0;
    for (at, whole) in golden.lines().enumerate() {
        let line: Vec<&str> = whole.split('\t').collect();
        match line[..] {
            ["room", is_show, audience] => {
                hall = None;
                // The keeper is one more.
                let audience = number::<i32>(audience).max(1).unsigned_abs() + 1;
                plan = Plan {
                    stage: (is_show == "true").then(|| Stage {
                        names: stages("Stage_A;stage_b"),
                        audience: usize::try_from(audience).unwrap(),
                    }),
                    ..Plan::default()
                };
                continue;
            }
            ["counter", id, state] => {
                let id = number(id);
                let at = Position::new(u16::try_from(id - 1).unwrap(), 0);
                plan.items.push(item(id, "vote", &text(state), at));
                continue;
            }
            ["thing", id, x, name] => {
                let at = Position::new(number(x), 1);
                plan.items.push(item(number(id), name, "0", at));
                continue;
            }
            ["person", user, left, received] => {
                plan.people
                    .push((number(user), number(left), number(received)));
                continue;
            }
            _ => {}
        }
        if !matches!(
            line[0],
            "dance" | "act" | "sign" | "respect" | "click" | "cycle"
        ) {
            continue;
        }
        let hall = hall.get_or_insert_with(|| Hall::new(std::mem::take(&mut plan)));
        let theirs = match line[..] {
            ["cycle", heard] => {
                hall.tick();
                heard
            }
            ["respect", by, whom, left, heard] => {
                hall.respect(number(by), number(whom));
                assert_eq!(
                    hall.left[&number(by)],
                    number::<i32>(left),
                    "line {at}: {whole}"
                );
                heard
            }
            ["click", _, item, heard] => {
                let item = ItemId::new(number(item));
                hall.room.apply(Command::Use(visit(KEEPER), item));
                heard
            }
            [what, user, which, heard] => {
                let gesture = match what {
                    "dance" => Gesture::Dance(number(which)),
                    "act" => Gesture::Act(number(which)),
                    _ => Gesture::Sign(number(which)),
                };
                let visit = visit(number(user));
                hall.room.apply(Command::Gesture(visit, gesture));
                heard
            }
            _ => panic!("{whole}"),
        };
        let theirs = theirs.split(',').filter(|&part| part != "-");
        let theirs = in_order(theirs.map(sign_last).collect());
        assert_eq!(hall.take(), theirs, "line {at}: {whole}");
        compared += 1;
    }
    assert_eq!(compared, 4200);
}
