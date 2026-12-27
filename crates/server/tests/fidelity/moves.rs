//! Rooms where wired moves furniture, played again.
//!
//! `tests/golden/wired_moves.txt` is what happened in rooms of the emulator, running, while two people
//! walked about and clicked furniture that set boxes off. It begins with the furniture there is:
//!
//! - `furniture`: its number, its behaviour, its width, length and height, whether things can be put on it,
//!   people can walk on it, sit on it and lie in it, and how many states it has.
//!
//! Each room then has these lines:
//!
//! - `room`: its number, its floor and the row its door is in;
//! - `item`: a piece in it, with its number, what it is, where it lies and how high, which way it faces and
//!   its state, or `-` if it has none;
//! - `box`: a box, with its behaviour, where it lies, and what it is set to as the database has it;
//! - `bot`: the square and the height a bot stands at that goes nowhere by itself;
//! - `>`: what somebody does, who is the owner of the room if their number is `0`. The bot has number `2`.
//!   So many cycles follow a walk as its last number says, and one follows a click;
//! - `*`: what everybody is told of it, and `+` what they are told in the cycle after a click. Squares and
//!   people are put together, each with what was said of it last. Furniture that slides has, one after the
//!   other: the sort, the square it is moved from and the one it is moved to, the heights, its number, the
//!   way it faces, how long it takes, how long it has been on its way, and what it moves along with.
//!   Somebody who goes along with it has their number with a `u`, how they move, the way their body and their
//!   head face, and how long it takes;
//! - `=`: a piece that is not as it was before, with its square, its height, its direction and its state.
//!
//! What chance decides is not in it: the emulator did everything eleven times, and a room ends where one of
//! them came out differently. Nor does anybody make for the square the bot is on.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::wired::BoxKind;
use polaris_game::furniture::{FloorItem, Kind, Mount, Nature, Owner, Spot};
use polaris_game::room::bot::Lodger;
use polaris_game::room::pet::Words;
use polaris_game::room::profile::GroupRole;
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Item,
    ItemId, Layout, Ledger, Pace, Position, Presence, Rights, Room, Rules, Settings, VisitId,
    WiredPass,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId, Tick};
use polaris_server::sample;
use polaris_server::wired::stored;

const GOLDEN: &str = include_str!("../golden/wired_moves.txt");

/// How many clicks of one person the emulator takes in a second. All of a room took it less than that.
const CLICKS: usize = 5;

/// What somebody has heard: of each square and each person the last, and of furniture everything.
#[derive(Debug, Default)]
struct Heard {
    squares: BTreeMap<String, String>,
    people: BTreeMap<i32, String>,
    redrawn: Vec<String>,
    slides: Vec<String>,
    /// Whether there is a bot, which was in the room before anybody and so has the first number.
    has_bot: bool,
}

impl Heard {
    /// The number the recording has for somebody.
    const fn number(&self, unit: i32) -> i32 {
        match (self.has_bot, unit) {
            (true, 0) => 2,
            (true, person) => person - 1,
            (false, person) => person,
        }
    }

    fn note(&mut self, packet: &Packet) {
        let (frame, _) = polaris_protocol::frame::decode(packet.frame())
            .unwrap()
            .unwrap();
        let mut body = PacketReader::new(frame.body);
        match packet.header().get() {
            558 => {
                for _ in 0..body.read_u8().unwrap() {
                    let (x, y) = (body.read_u8().unwrap(), body.read_u8().unwrap());
                    let height = body.read_i16().unwrap();
                    self.squares
                        .insert(format!("{x:02},{y:02}"), height.to_string());
                }
            }
            1640 => {
                for _ in 0..body.read_i32().unwrap() {
                    let who = self.number(body.read_i32().unwrap());
                    let mut record = String::new();
                    for _ in 0..2 {
                        write!(record, "{} ", body.read_i32().unwrap()).unwrap();
                    }
                    write!(record, "{} ", body.read_string().unwrap()).unwrap();
                    for _ in 0..2 {
                        write!(record, "{} ", body.read_i32().unwrap()).unwrap();
                    }
                    let statuses = body.read_string().unwrap();
                    let mut statuses: Vec<&str> =
                        statuses.split('/').filter(|s| !s.is_empty()).collect();
                    statuses.sort_unstable();
                    self.people.insert(who, record + "/" + &statuses.join("/"));
                }
            }
            3776 => {
                self.redrawn.push(body.read_i32().unwrap().to_string());
                // How it is comes after that, and is written down by itself.
                return;
            }
            3999 => {
                for _ in 0..body.read_i32().unwrap() {
                    let mut entry = Vec::new();
                    let sort = body.read_i32().unwrap();
                    entry.push(sort.to_string());
                    for _ in 0..4 {
                        entry.push(body.read_i32().unwrap().to_string());
                    }
                    for _ in 0..2 {
                        entry.push(body.read_string().unwrap().into_owned());
                    }
                    let is_somebody = sort == 0;
                    if is_somebody {
                        let who = self.number(body.read_i32().unwrap());
                        entry.push(format!("u{who}"));
                    }
                    for _ in 0..if is_somebody { 4 } else { 6 } {
                        entry.push(body.read_i32().unwrap().to_string());
                    }
                    self.slides.push(entry.join(" "));
                }
            }
            _ => return,
        }
        assert_eq!(
            body.remaining(),
            0,
            "there is more of {}",
            packet.header().get()
        );
    }

    /// The lines of the recording that say the same.
    fn lines(self, sign: char) -> Vec<String> {
        let together = |header: &str, parts: Vec<String>, between: &str| {
            let all = parts.join(between);
            (!all.is_empty()).then(|| format!("{sign} {header} {all}"))
        };
        let squares = self.squares.iter();
        let squares = squares.map(|(at, height)| format!("{at},{height}"));
        let people = self.people.iter();
        let people = people.map(|(who, record)| format!("{who} {record}"));
        let redrawn = self.redrawn.iter().map(|id| format!("{sign} 3776 {id}"));
        let mut lines: Vec<String> = redrawn.collect();
        lines.extend(together("3999", self.slides, " ; "));
        lines.extend(together("558", squares.collect(), " "));
        lines.extend(together("1640", people.collect(), " ; "));
        lines
    }
}

#[derive(Debug, Clone, Default)]
struct Ear(Arc<Mutex<Heard>>);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        self.0.lock().unwrap().note(packet);
    }

    fn left(self, why: Departure) {
        panic!("somebody left: {why:?}");
    }
}

#[derive(Debug, Clone, Default)]
struct Pages(Arc<Mutex<Vec<Entry>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        self.0.lock().unwrap().push(entry);
    }
}

/// The furniture the recording begins with.
fn definition(words: &[&str]) -> Definition {
    let [id, behaviour, width, length, height, allows, states] = words else {
        panic!("not furniture: {words:?}");
    };
    let allows = |what: usize| allows.as_bytes().get(what) == Some(&b'1');
    Definition {
        id: id.parse().unwrap(),
        sprite: 1,
        name: "piece".to_owned(),
        mount: Mount::Floor,
        width: width.parse().unwrap(),
        length: length.parse().unwrap(),
        height: height.parse().unwrap(),
        heights: vec![0.0],
        allows_stacking: allows(0),
        allows_walking: allows(1),
        allows_sitting: allows(2),
        allows_lying: allows(3),
        states: states.parse().unwrap(),
        kind: Kind::of(behaviour, "", ""),
    }
}

fn piece(id: &str, definition: &Arc<Definition>, place: [&str; 4], state: &str) -> FloorItem {
    let [x, y, z, rotation] = place;
    FloorItem {
        item: Item {
            id: ItemId::new(id.parse().unwrap()),
            definition: Arc::clone(definition),
            owner: Owner {
                id: 2,
                name: "Prova".into(),
            },
            state: if state == "-" { "" } else { state }.to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
        },
        position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
        rotation: Direction::from_rotation(rotation.parse().unwrap()),
        z: z.parse().unwrap(),
    }
}

/// A piece the way the recording writes it down.
fn in_words(position: Position, z: f64, rotation: Direction, state: &str) -> String {
    let state = if state.is_empty() { "-" } else { state };
    let Position { x, y } = position;
    format!("{x} {y} {z:?} {} {state}", rotation.rotation())
}

/// A room of the recording, with both people in it.
struct Stage {
    room: Room<Ear>,
    ears: [Ear; 2],
    pages: Pages,
    /// How every piece is, in the order they came in.
    things: Vec<(i32, String)>,
    /// How often either has clicked.
    clicks: [usize; 2],
}

impl Stage {
    fn set(catalogue: &HashMap<&str, Arc<Definition>>, lines: &[&'static str]) -> Self {
        let (mut floor, mut boxes, mut bots, mut layout) =
            (Vec::new(), Vec::new(), Vec::new(), None);
        for line in lines {
            let words: Vec<&'static str> = line.splitn(7, ' ').collect();
            match *words {
                ["room", _, map, door] => {
                    let door = door.parse().unwrap();
                    layout = Some(Layout::parse(&map.replace('/', "\r"), 0, door, 2).unwrap());
                }
                ["item", id, what, x, y, z, rest] => {
                    let (rotation, state) = rest.split_once(' ').unwrap();
                    floor.push(piece(id, &catalogue[what], [x, y, z, rotation], state));
                }
                ["bot", x, y, z] => bots.push(Lodger {
                    bot: sample::bot(1, 2),
                    position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
                    height: z.parse().unwrap(),
                    facing: Direction::East,
                }),
                ["box", id, behaviour, x, y, z, text] => {
                    let kind = Kind::of(behaviour, "", "");
                    let definition = definition(&["30", behaviour, "1", "1", "0.5", "1100", "1"]);
                    let laid = piece(id, &Arc::new(definition), [x, y, z, "0"], "0");
                    let Nature::Wired(Some(kind)) = kind.nature else {
                        panic!("no box: {behaviour}");
                    };
                    boxes.push((laid.item.id, kind, text));
                    floor.push(laid);
                }
                _ => panic!("what is this: {line}"),
            }
        }

        let things = floor.iter().map(|item| {
            let words = in_words(item.position, item.z, item.rotation, &item.item.state);
            (item.item.id.get(), words)
        });
        let things = things.collect();
        let arrangement = Arrangement::new(floor, [], false);
        let read = |&(id, kind, text): &(ItemId, BoxKind, &'static str)| {
            let text = crate::Fields(text.split('\t')).unescaped();
            Some((id, stored::read(kind, &text, &arrangement)?))
        };
        let setups: Vec<_> = boxes.iter().filter_map(read).collect();
        let settings = Settings {
            walking: Rules {
                max_step_height: 1.1,
                diagonals: true,
                allow_walkthrough: false,
                ..Rules::default()
            },
            leave_by_door: false,
            idling: None,
            ..Settings::default()
        };
        let pages = Pages::default();
        let room = Room::new(
            RoomId::new(1),
            layout.expect("a room has a floor"),
            settings,
            arrangement,
            pages.clone(),
        );
        let has_bot = !bots.is_empty();
        let ear = || {
            Ear(Arc::new(Mutex::new(Heard {
                has_bot,
                ..Heard::default()
            })))
        };
        let mut stage = Self {
            room: room.with_wired(setups, Arc::default()).with_bots(bots),
            ears: [ear(), ear()],
            pages,
            things,
            clicks: [0; 2],
        };
        for (who, rights) in [Rights::Owner, Rights::None].into_iter().enumerate() {
            stage.room.apply(Command::Enter(Box::new(Arrival {
                visit: visit(who),
                profile: sample::account(if who == 0 { 2 } else { 3 }).profile(GroupRole::None),
                rights,
                presence: Presence::default(),
                ears: Ears::default(),
                words: Words::default(),
                wired: WiredPass::default(),
                effect: 0,
                pace: Pace::Walk,
                welcome: Vec::new(),
                client: stage.ears[who].clone(),
            })));
        }
        // Where both have come in is told together with what is done first.
        stage.tick();
        if has_bot {
            // Two cycles go by there until it has settled, and what is told in them is not written down.
            stage.tick();
            stage.heard();
        }
        stage
    }

    fn tick(&mut self) {
        self.room.tick(Tick {
            count: 0,
            skipped: 0,
        });
    }

    fn heard(&self) -> Heard {
        let [heard, _] = self.ears.each_ref().map(|ear| {
            let mut heard = ear.0.lock().unwrap();
            let has_bot = heard.has_bot;
            std::mem::replace(
                &mut *heard,
                Heard {
                    has_bot,
                    ..Heard::default()
                },
            )
        });
        heard
    }

    /// Does what a line says somebody did, and says what came of it.
    fn act(&mut self, line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let mut lines = match words.as_slice() {
            ["walk", who, x, y, cycles] => {
                let to = Position::new(x.parse().unwrap(), y.parse().unwrap());
                let who = visit(who.parse().unwrap());
                self.room.apply(Command::Walk(who, to));
                (0..cycles.parse().unwrap()).for_each(|_| self.tick());
                self.heard().lines('*')
            }
            ["click", who, item] => {
                let item = ItemId::new(item.parse().unwrap());
                let who: usize = who.parse().unwrap();
                self.clicks[who] += 1;
                if self.clicks[who] <= CLICKS {
                    self.room.apply(Command::Click(visit(who), item));
                }
                let mut lines = self.heard().lines('*');
                self.tick();
                lines.extend(self.heard().lines('+'));
                lines
            }
            _ => panic!("nothing one can do: {line}"),
        };

        let mut changed = BTreeMap::new();
        for entry in std::mem::take(&mut *self.pages.0.lock().unwrap()) {
            let Entry::Changed(record) = entry else {
                continue;
            };
            let Spot::Floor {
                position,
                rotation,
                z,
            } = record.spot
            else {
                panic!("nothing hangs on the walls");
            };
            let words = in_words(position, z, rotation, &record.state);
            changed.insert(record.id.get(), words);
        }
        for (id, was) in &mut self.things {
            if let Some(now) = changed.remove(id).filter(|now| now != was) {
                lines.push(format!("= {id} {now}"));
                *was = now;
            }
        }
        lines
    }
}

fn visit(who: usize) -> VisitId {
    VisitId::new(who as u64)
}

#[test]
fn wired_moves_furniture_the_same_way() {
    let mut catalogue = HashMap::new();
    let mut rooms: Vec<Vec<&'static str>> = Vec::new();
    for line in GOLDEN.lines().filter(|line| !line.starts_with('#')) {
        if let Some(words) = line.strip_prefix("furniture ") {
            let words: Vec<&str> = words.split(' ').collect();
            catalogue.insert(words[0], Arc::new(definition(&words)));
        } else if line.starts_with("room ") {
            rooms.push(vec![line]);
        } else {
            rooms.last_mut().unwrap().push(line);
        }
    }

    let (mut faults, mut steps) = (Vec::new(), 0);
    for lines in &rooms {
        let begin = lines.iter().position(|line| line.starts_with('>'));
        let (scene, acts) = lines.split_at(begin.unwrap_or(lines.len()));
        let mut stage = Stage::set(&catalogue, scene);
        for act in acts.chunk_by(|_, next| !next.starts_with('>')) {
            let (done, theirs) = act.split_first().unwrap();
            let ours = stage.act(&done[2..]);
            steps += 1;
            if ours != theirs {
                let (ours, theirs) = (ours.join("\n  "), theirs.join("\n  "));
                let scene = scene.join("\n");
                faults.push(format!(
                    "{scene}\n{done}\nours\n  {ours}\ntheirs\n  {theirs}\n"
                ));
                break;
            }
        }
    }
    assert!(
        faults.is_empty(),
        "{} of {} rooms\n{}",
        faults.len(),
        rooms.len(),
        faults
            .iter()
            .take(12)
            .fold(String::new(), |all, fault| all + fault + "\n")
    );
    assert!(steps > 1_000, "only {steps} steps");
}
