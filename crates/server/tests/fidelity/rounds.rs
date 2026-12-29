//! Rooms where games are played that wired has a hand in, played again.
//!
//! `tests/golden/wired_rounds.txt` is what happened in rooms of the emulator, running, while two people walked over a
//! field of Battle Banzai and through gates, used clocks, and clicked plates that set boxes off. It begins with the
//! furniture there is:
//!
//! - `furniture`: its number, its behaviour, its height, whether people can walk on it, how many states it has, and what
//!   the catalogue says of it, or `-`.
//!
//! Each room then has these lines:
//!
//! - `room`: its number, its floor and the row its door is in;
//! - `item`: a piece in it, with its number, what it is, where it lies, and its state, with `:` for a tab;
//! - `box`: a box, with its behaviour, where it lies and how high, and what it is set to as the database has it;
//! - `>`: what somebody does, who is the owner of the room if their number is `0`, and how many cycles go by after that.
//!   They do it 450 thousandths of a second after a cycle has begun.
//!
//! What comes of it is told with the number of the cycle it is told in, which is `0` for what is told at once:
//!
//! What a board for the best scores shows comes after its state, as `;3=Altra+Prova` for each line.
//!
//! - `plays`: who is told whether they play something; `reads`: who reads a message, whose it is, and the message;
//! - `wears`: the effect somebody has on them from now on;
//! - `states`: pieces that are in another state, told together; `state`: one that is, by itself; `data`: the time on a
//!   clock; `item`: a piece that is told of as a whole. Boxes are left out;
//! - `round`: what somebody has scored in a round that is written down: the game, when it began, who, which team, their
//!   score, and what their team has of its own.
//!
//! The emulator gives rounds of the game of wired no beginning. It had one for this, as they have here: see the differences
//! in `docs/ARCHITECTURE.md`. What it leaves to the order of hash sets was put in the order of games, of teams, and of when
//! people came to be in them.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::tz::TimeZone;
use polaris_game::furniture::highscore::{HighScores, Marks, Sort};
use polaris_game::furniture::wired::BoxKind;
use polaris_game::furniture::{
    Dial, Drawing, FloorItem, Kind, Mount, Nature, Owner, Service, Stage as Condition, Worth,
};
use polaris_game::room::pet::Words;
use polaris_game::room::profile::GroupRole;
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Item,
    ItemId, Keys, Layout, Ledger, Pace, Pocket, Position, Presence, Rights, Room, Rules, Settings,
    Understanding, VisitId, WiredPass,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId, Tick};
use polaris_server::sample;
use polaris_server::wired::stored;

const ROUNDS: &str = include_str!("../golden/wired_rounds.txt");

/// When the rooms of the recording were opened, in seconds since 1970.
const OPENED: i64 = 1_800_000_000;

/// How long after a cycle has begun somebody does something.
const DONE_AFTER: Duration = Duration::from_millis(450);

/// The last moment before the next.
const LAST: Duration = Duration::from_millis(499);

/// The number of the first box there is. All furniture has lower ones.
const FIRST_BOX: i32 = 500;

const NAMES: [&str; 2] = ["Prova", "Altra"];

/// What somebody has been told, in the words of the recording.
#[derive(Debug, Clone)]
struct Ear {
    who: usize,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Ear {
    fn note(&self, packet: &Packet) -> Option<String> {
        let (frame, _) = polaris_protocol::frame::decode(packet.frame())
            .unwrap()
            .unwrap();
        let mut body = PacketReader::new(frame.body);
        let mut number = || body.read_i32().unwrap();
        let who = self.who;
        let is_first = who == 0;
        Some(match packet.header().get() {
            448 => format!("{who} plays {}", u8::from(body.read_bool().unwrap())),
            2704 | 1446 => {
                let by = number();
                format!("{who} reads {by} {}", body.read_string().unwrap())
            }
            1167 if is_first => format!("wears {} {}", number(), number()),
            1453 if is_first => {
                let states = (0..number()).map(|_| {
                    let id = body.read_i32().unwrap();
                    (id, look(&mut body))
                });
                let states: BTreeMap<i32, String> = states.collect();
                let states = states.iter().filter(|&(&id, _)| id < FIRST_BOX);
                let states: Vec<_> = states.map(|(id, state)| format!("{id},{state}")).collect();
                if states.is_empty() {
                    return None;
                }
                format!("states {}", states.join(" "))
            }
            2376 if is_first => {
                let (id, state) = (number(), number());
                if id >= FIRST_BOX {
                    return None;
                }
                format!("state {id} {state}")
            }
            2547 if is_first => {
                let id = body.read_string().unwrap().into_owned();
                body.read_i32().unwrap();
                format!("data {id} {}", body.read_string().unwrap())
            }
            3776 if is_first => {
                let id = number();
                body.read_bytes(16).unwrap();
                body.read_string().unwrap();
                body.read_string().unwrap();
                body.read_i32().unwrap();
                if id >= FIRST_BOX {
                    return None;
                }
                format!("item {id} {}", look(&mut body))
            }
            _ => return None,
        })
    }
}

/// The state of a piece, and what is on it if it is a board for the best scores.
fn look(body: &mut PacketReader<'_>) -> String {
    use std::fmt::Write;
    let mut number = || body.read_i32().unwrap();
    let sort = number();
    let mut look = body.read_string().unwrap().into_owned();
    if sort == 6 {
        body.read_bytes(8).unwrap();
        for _ in 0..body.read_i32().unwrap() {
            let value = body.read_i32().unwrap();
            let names = (0..body.read_i32().unwrap())
                .map(|_| body.read_string().unwrap().into_owned())
                .collect::<Vec<_>>();
            write!(look, ";{value}={}", names.join("+")).unwrap();
        }
    }
    look
}

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        self.heard.lock().unwrap().extend(self.note(packet));
    }

    fn left(self, why: Departure) {
        panic!("somebody left: {why:?}");
    }
}

/// The rounds that were written down.
#[derive(Debug, Clone, Default)]
struct Pages(Arc<Mutex<Vec<String>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        let Entry::Scored(results) = entry else {
            return;
        };
        let began = i64::from(results.began) - OPENED;
        let lines = results.scores.iter().map(|score| {
            format!(
                "round {} {began} {} {} {} {}",
                results.game, score.user, score.team, score.score, score.team_score
            )
        });
        self.0.lock().unwrap().extend(lines);
    }
}

fn definition(line: &str) -> Definition {
    let words: Vec<&str> = line.split(' ').collect();
    let [id, behaviour, height, walk, states, details] = *words else {
        panic!("not furniture: {line}");
    };
    Definition {
        id: id.parse().unwrap(),
        sprite: 1,
        name: details.to_owned(),
        title: format!("piece{id}"),
        mount: Mount::Floor,
        width: 1,
        length: 1,
        height: height.parse().unwrap(),
        heights: vec![0.0],
        allows_stacking: true,
        allows_walking: walk == "1",
        allows_sitting: false,
        allows_lying: false,
        is_invisible: false,
        states: states.parse().unwrap(),
        kind: Kind::of(behaviour, "", ""),
        service: Service {
            times: if behaviour == "game_timer" {
                Dial::times(details)
            } else {
                Vec::new()
            },
            worth: (behaviour == "wf_blob").then(|| Worth::read(details)),
            ..Service::default()
        },
        drawing: Drawing::default(),
    }
}

fn piece(id: &str, definition: Arc<Definition>, place: [&str; 3], state: String) -> FloorItem {
    let [x, y, z] = place;
    FloorItem {
        item: Item {
            borrower: None,
            id: ItemId::new(id.parse().unwrap()),
            definition,
            owner: Owner {
                id: 2,
                name: "Prova".into(),
            },
            state,
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: Condition::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position: Position::new(x.parse().unwrap(), y.parse().unwrap()),
        rotation: Direction::North,
        z: z.parse().unwrap(),
    }
}

fn settings() -> Settings {
    Settings {
        name: "m".to_owned(),
        walking: Rules {
            max_step_height: 1.1,
            diagonals: true,
            allow_walkthrough: true,
            ..Rules::default()
        },
        leave_by_door: false,
        idling: None,
        owner: Owner {
            id: 2,
            name: NAMES[0].into(),
        },
        hold_for: None,
        zone: TimeZone::get("Europe/Amsterdam").unwrap(),
        ..Settings::default()
    }
}

/// A room of the recording, with both people in it.
struct Stage {
    room: Room<Ear>,
    heard: [Arc<Mutex<Vec<String>>>; 2],
    pages: Pages,
}

impl Stage {
    fn set(catalogue: &HashMap<&str, Arc<Definition>>, lines: &[&'static str]) -> Self {
        let (mut layout, mut floor) = (None, Vec::new());
        let mut boxes: Vec<(ItemId, BoxKind, &'static str)> = Vec::new();
        for line in lines {
            let words: Vec<&'static str> = line.splitn(7, ' ').collect();
            match *words {
                ["room", _, map, door] => {
                    let door = door.parse().unwrap();
                    let map = map.replace('/', "\r");
                    layout = Some(Layout::parse(&map, 0, door, 2).unwrap());
                }
                ["item", id, what, x, y, state] => {
                    let definition = Arc::clone(&catalogue[what]);
                    let state = state.replace(':', "\t");
                    let mut laid = piece(id, definition, [x, y, "0"], state);
                    match laid.item.definition.kind.nature {
                        Nature::Clock(clock) => {
                            laid.item.state = Dial::begun(clock, &laid.item.state).text();
                        }
                        Nature::HighScores => {
                            let sort = Sort::named(&laid.item.definition.name);
                            let board = HighScores::new(sort, Marks::default());
                            laid.item.scores = Some(Arc::new(board));
                        }
                        _ => {}
                    }
                    floor.push(laid);
                }
                ["box", id, behaviour, x, y, z, text] => {
                    let definition = definition(&format!("30 {behaviour} 0.5 1 1 -"));
                    let Nature::Wired(Some(kind)) = definition.kind.nature else {
                        panic!("no box: {behaviour}");
                    };
                    let laid = piece(id, Arc::new(definition), [x, y, z], "0".to_owned());
                    boxes.push((laid.item.id, kind, text));
                    floor.push(laid);
                }
                _ => panic!("what is this: {line}"),
            }
        }
        let arrangement = Arrangement::new(floor, [], false);
        let setups = boxes.iter().filter_map(|&(id, kind, text)| {
            let setup = stored::read(kind, text, &arrangement)?;
            Some((id, setup))
        });
        let setups: BTreeMap<_, _> = setups.collect();
        let pages = Pages::default();
        let layout = layout.expect("a room has a floor");
        let id = RoomId::new(1);
        let room = Room::new(id, layout, settings(), arrangement, pages.clone());
        let mut stage = Self {
            room: room
                .with_wired(setups, Arc::default())
                .with_variables([], OPENED * 1_000),
            heard: <[_; 2]>::default(),
            pages,
        };
        for (who, rights) in [Rights::Owner, Rights::None].into_iter().enumerate() {
            stage.enter(who, rights);
        }
        stage.tick();
        stage.told(0);
        stage
    }

    fn enter(&mut self, who: usize, rights: Rights) {
        let number = i32::try_from(who).unwrap() + 2;
        let account = sample::account(number);
        self.room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            visit: visit(who),
            profile: polaris_game::room::profile::Profile {
                name: NAMES[who].to_owned(),
                ..account.profile(GroupRole::None)
            },
            rights,
            presence: Presence::default(),
            ears: Ears::default(),
            words: Words::default(),
            keys: Keys::default(),
            wired: WiredPass::default(),
            pocket: Arc::new(Pocket::new(5, 5)),
            headway: polaris_game::Headway::default(),
            understands: Understanding::default(),
            muted_until: 0,
            silenced_until: 0,
            effect: 0,
            effect_for: 0,
            pace: Pace::Walk,
            welcome: Vec::new(),
            afterword: Vec::new(),
            sent: None,
            poll: None,
            client: Ear {
                who,
                heard: Arc::clone(&self.heard[who]),
            },
        })));
    }

    /// The next cycle begins, once all has been done that was due before that.
    fn tick(&mut self) {
        self.room.reach(LAST);
        self.room.tick(Tick {
            count: 0,
            skipped: 0,
        });
    }

    /// What has been told since this was last asked, and what was written down.
    fn told(&self, cycle: usize) -> Vec<String> {
        let mut said = Vec::new();
        for heard in &self.heard {
            said.append(&mut heard.lock().unwrap());
        }
        said.append(&mut self.pages.0.lock().unwrap());
        said.iter().map(|said| format!("{cycle} {said}")).collect()
    }

    /// Does what a line says somebody did, and says what came of it.
    fn act(&mut self, line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let (cycles, words) = words.split_last().unwrap();
        let number = |word: &str| word.parse::<i32>().unwrap();
        let who = |word: &str| visit(word.parse().unwrap());
        let command = match *words {
            ["walk", by, x, y] => {
                let to = Position::new(x.parse().unwrap(), y.parse().unwrap());
                Command::Walk(who(by), to)
            }
            ["click", by, item] => Command::Click(who(by), ItemId::new(number(item))),
            ["use", by, item] => Command::UseAt(who(by), ItemId::new(number(item)), 0),
            ["clock", by, item, what] => {
                Command::UseAt(who(by), ItemId::new(number(item)), number(what))
            }
            _ => panic!("nothing one can do: {line}"),
        };
        self.room.reach(DONE_AFTER);
        self.room.apply(command);
        let mut lines = self.told(0);
        for cycle in 1..=cycles.parse().unwrap() {
            self.tick();
            lines.extend(self.told(cycle));
        }
        lines
    }
}

fn visit(who: usize) -> VisitId {
    VisitId::new(who as u64)
}

#[test]
fn wired_has_a_hand_in_games_the_same_way() {
    let mut catalogue = HashMap::new();
    let mut rooms: Vec<Vec<&'static str>> = Vec::new();
    for line in ROUNDS.lines().filter(|line| !line.starts_with('#')) {
        if let Some(words) = line.strip_prefix("furniture ") {
            let (id, _) = words.split_once(' ').unwrap();
            catalogue.insert(id, Arc::new(definition(words)));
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
        let mut before = Vec::new();
        for act in acts.chunk_by(|_, next| !next.starts_with('>')) {
            let (done, theirs) = act.split_first().unwrap();
            let ours = stage.act(&done[2..]);
            steps += 1;
            if ours != theirs {
                let (ours, theirs) = (ours.join("\n  "), theirs.join("\n  "));
                let (scene, before) = (scene.join("\n"), before.join("\n"));
                faults.push(format!(
                    "{scene}\n{before}\n{done}\nours\n  {ours}\ntheirs\n  {theirs}\n"
                ));
                break;
            }
            before.extend(act.iter().copied());
        }
    }
    let all: String = faults
        .iter()
        .take(200)
        .map(|fault| fault.clone() + "\n")
        .collect();
    assert!(
        faults.is_empty(),
        "{} of {} rooms\n{all}",
        faults.len(),
        rooms.len()
    );
    assert!(steps > 400, "only {steps} steps");
}
