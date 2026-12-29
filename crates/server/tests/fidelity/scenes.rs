//! What is done with the view of people, and how what is said on it ends, asked again.
//!
//! `tests/golden/wired_films.txt` is what the emulator's own boxes did in rooms where nobody moves. Each room has these lines:
//!
//! - `room`: its number, and whether the second of the two people in it has rights;
//! - `person`, `bot` and `pet`: who is there, and on which square;
//! - `held`: the number that each of the two has of a variable, or `-`;
//! - `do`: an effect that goes off because of one of the two. After that come the square of its trigger, what sorts of people
//!   the selector beside it finds, and what it is set to;
//! - `skip`: somebody wants to have their view back;
//! - `end`: something that is said on somebody's view is over, as their client says: whose view it is, who says it, whether it
//!   is about the first that they said there and not the last, whether it is of another room, and how it ended;
//! - `wait`: more time goes by than anything takes;
//! - `v`: the number that one of the two has of the variable from then on;
//! - `0` and `1`: what one of the two is told. It is either something that went `wrong`, or what is done with their view, by
//!   the number clients know it by. Somebody is a `u` with a number, furniture an `f` or a `w`, the trigger an `ft`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::wired::{BoxKind, Held, Setup};
use polaris_game::furniture::{FloorItem, Kind, Mount, Owner, WallItem, WallPlace};
use polaris_game::room::bot::Lodger;
use polaris_game::room::pet::{Lodging, Words};
use polaris_game::room::profile::{GroupRole, Profile};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Item,
    ItemId, Keeper, Keys, Layout, Ledger, Order, Pace, Pocket, Position, Presence, Rights, Room,
    Settings, Sway, Understanding, VariableEntry, VisitId, WiredCommand, WiredPass,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId, Tick};
use polaris_server::sample;
use polaris_server::wired::stored;

const FILMS: &str = include_str!("../golden/wired_films.txt");

/// The variable that is on what people say, and the others there are.
const POINTS: ItemId = ItemId::new(130);
const MAKERS: [(i32, &str, &str); 5] = [
    (
        130,
        "wf_var_user",
        r#"{"variableName":"punti","hasValue":true,"availability":10}"#,
    ),
    (
        131,
        "wf_var_furni",
        r#"{"variableName":"oro","hasValue":true,"availability":10}"#,
    ),
    (
        132,
        "wf_var_room",
        r#"{"variableName":"mobile","availability":10}"#,
    ),
    (
        133,
        "wf_var_context",
        r#"{"variableName":"giro","hasValue":true}"#,
    ),
    (
        134,
        "wf_var_user",
        r#"{"variableName":"visto","hasValue":false,"availability":10}"#,
    ),
];

/// The numbers of the units in the room, as the recording has them: the bot, the pet and the two people.
const UNITS: [i32; 4] = [2, 3, 0, 1];

/// How many cycles are more than anything takes.
const LONG: u64 = 140;

/// The room everybody is in, and another.
const ROOM: i32 = 1;

/// What a client heard, and by which numbers it knows what has been said by whom.
#[derive(Debug, Default)]
struct Heard {
    lines: Vec<String>,
    said: BTreeMap<String, Vec<i32>>,
}

#[derive(Clone, Default)]
struct Ear(Arc<Mutex<Heard>>);

/// Something or somebody as the recording has it.
fn who(sort: i32, id: i32) -> String {
    match sort {
        0 => "-".to_owned(),
        100 => format!("u{}", UNITS[usize::try_from(id).unwrap()]),
        10 if id >= 1_000 => "ft".to_owned(),
        10 => format!("f{id}"),
        _ => format!("w{id}"),
    }
}

/// Something that is done with the view, with who says it and by which number if somebody says something.
fn operation(body: &mut PacketReader<'_>) -> (String, Option<(String, i32)>) {
    let code = body.read_i32().unwrap();
    let count = body.read_i32().unwrap();
    let numbers: Vec<i32> = (0..count).map(|_| body.read_i32().unwrap()).collect();
    let about = match code {
        72 => Some(5),
        79 => Some(6),
        73 | 80 | 86 => Some(0),
        _ => None,
    };
    let mut line = code.to_string();
    for (at, number) in numbers.iter().enumerate() {
        let is_named = about.is_some_and(|about| at == about + 1);
        // The emulator goes on counting from room to room.
        if is_named || (code == 80 && at == 5) {
            continue;
        }
        line.push(' ');
        if about == Some(at) {
            line.push_str(&who(*number, numbers[at + 1]));
        } else {
            line.push_str(&number.to_string());
        }
    }
    let said = (code == 80).then(|| (who(numbers[0], numbers[1]), numbers[5]));
    if said.is_some() {
        let text = body.read_string().unwrap().replace('\n', "\\n");
        line = format!("{line} {text}");
    }
    (line, said)
}

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        let (frame, _) = polaris_protocol::frame::decode(packet.frame())
            .unwrap()
            .unwrap();
        let mut body = PacketReader::new(frame.body);
        let mut heard = self.0.lock().unwrap();
        match packet.header().get() {
            848 => {
                assert_eq!(body.read_i32().unwrap(), ROOM);
                let count = body.read_i32().unwrap();
                let mut operations = Vec::new();
                for _ in 0..count {
                    let (line, said) = operation(&mut body);
                    operations.push(line);
                    if let Some((speaker, id)) = said {
                        heard.said.entry(speaker).or_default().push(id);
                    }
                }
                operations.sort_unstable();
                heard.lines.push(operations.join(" | "));
            }
            1992 => {
                body.read_string().unwrap();
                let texts = (0..2 * body.read_i32().unwrap()).map(|_| body.read_string().unwrap());
                let wrong = texts.filter_map(|text| {
                    let why = text.strip_prefix("${room.error.wired.")?;
                    Some(format!("wrong {}", why.trim_end_matches('}')))
                });
                let wrong: Vec<String> = wrong.collect();
                heard.lines.extend(wrong);
            }
            _ => {}
        }
    }

    fn left(self, _: Departure) {}
}

/// Knows what each of the two has of the variable.
#[derive(Clone, Default)]
struct Pages(Arc<Mutex<Vec<(usize, i32)>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        if let Entry::Variable(VariableEntry::Kept(Keeper::Somebody(user), points, held)) = entry
            && points == POINTS
        {
            let person = usize::try_from(user - 2).unwrap();
            self.0.lock().unwrap().push((person, held.number.unwrap()));
        }
    }
}

fn item(id: i32, behaviour: &str, mount: Mount) -> Item {
    let definition = Definition {
        name: behaviour.to_owned(),
        mount,
        width: 1,
        length: 1,
        height: 0.0,
        heights: vec![0.0],
        kind: Kind::of(behaviour, "", ""),
        ..(*sample::article(1).definition).clone()
    };
    Item {
        definition: Arc::new(definition),
        ..sample::item(id, 2)
    }
}

fn piece(id: i32, behaviour: &str, (x, y): (u16, u16), z: f64) -> FloorItem {
    FloorItem {
        item: item(id, behaviour, Mount::Floor),
        position: Position::new(x, y),
        rotation: Direction::North,
        z,
    }
}

fn visit(person: &str) -> VisitId {
    VisitId::new(person.parse().unwrap())
}

fn square(words: &[&str]) -> Position {
    Position::new(words[0].parse().unwrap(), words[1].parse().unwrap())
}

/// Somebody comes in and goes where they are to be.
fn enter(room: &mut Room<Ear>, person: u64, rights: bool, ear: &Ear, to: Position) {
    let account = sample::account(i32::try_from(person).unwrap() + 2);
    let visit = VisitId::new(person);
    let is_owner = person == 0;
    let arrival = Arrival {
        by: None,
        sent: None,
        visit,
        profile: Profile {
            name: if is_owner { "Prova" } else { "Altra" }.to_owned(),
            ..account.profile(GroupRole::None)
        },
        rights: match (is_owner, rights) {
            (true, _) => Rights::Owner,
            (false, true) => Rights::Given,
            (false, false) => Rights::None,
        },
        presence: Presence::default(),
        ears: Ears::default(),
        words: Words::default(),
        keys: Keys::default(),
        wired: WiredPass {
            may_look: is_owner || rights,
            may_set: if is_owner {
                Sway::Everything
            } else {
                Sway::Nothing
            },
            ..WiredPass::default()
        },
        pocket: Arc::new(Pocket::new(5, 5)),
        understands: Understanding::default(),
        headway: polaris_game::Headway::default(),
        muted_until: 0,
        silenced_until: 0,
        effect: 0,
        effect_for: 0,
        pace: Pace::Walk,
        welcome: Vec::new(),
        afterword: Vec::new(),
        poll: None,
        client: ear.clone(),
    };
    room.apply(Command::Enter(Box::new(arrival)));
    room.apply(Command::Order(visit, Order::Leap(true)));
    room.apply(Command::Walk(visit, to));
}

/// The room of some lines, with a stack for each effect in them.
fn room(lines: &[&str], ears: &[Ear; 2], pages: &Pages) -> Room<Ear> {
    let words = |line: &str| {
        let mut lines = lines.iter().filter_map(|other| other.strip_prefix(line));
        lines.next().unwrap().split(' ').collect::<Vec<&str>>()
    };
    let mut floor = vec![
        piece(101, "default", (4, 15), 0.0),
        piece(102, "default", (5, 15), 1.2505),
    ];
    let mut texts = Vec::new();
    for ((id, behaviour, text), x) in MAKERS.into_iter().zip(0..) {
        floor.push(piece(id, behaviour, (x, 14), 0.0));
        texts.push((id, behaviour, text.to_owned()));
    }
    let turns = lines.iter().filter_map(|line| line.strip_prefix("do "));
    for (turn, first) in turns.zip((1_000..).step_by(10)) {
        let words: Vec<&str> = turn.splitn(6, ' ').collect();
        let at = (words[1].parse().unwrap(), words[2].parse().unwrap());
        let found = format!(r#"{{"entityType":{}}}"#, words[3]);
        for (id, behaviour, text) in [
            (first, "wf_trg_click_furni", "{}".to_owned()),
            (first + 1, "wf_slc_users_bytype", found),
            (first + 2, words[4], words[5].to_owned()),
        ] {
            floor.push(piece(id, behaviour, at, 0.0));
            texts.push((id, behaviour, text));
        }
    }
    let wall = WallItem {
        item: item(109, "default", Mount::Wall),
        place: WallPlace::parse(":w=3,5 l=12,30 l").unwrap(),
    };
    let arrangement = Arrangement::new(floor, [wall], false);
    let setups = texts.iter().map(|(id, behaviour, text)| {
        let kind = BoxKind::named(behaviour).unwrap();
        let setup = stored::read(kind, text, &arrangement).unwrap();
        (ItemId::new(*id), setup)
    });
    let setups: Vec<(ItemId, Setup)> = setups.collect();
    let layout = Layout::parse(&["0000000000"; 16].join("\r"), 0, 0, 2).unwrap();
    let settings = Settings {
        owner: Owner {
            id: 2,
            name: "Prova".into(),
        },
        ..Settings::default()
    };
    let bot = Lodger {
        bot: sample::bot(71, 2),
        position: square(&words("bot ")),
        height: 0.0,
        facing: Direction::East,
    };
    let pet = Lodging {
        pet: sample::pet(55, 2),
        position: square(&words("pet ")),
        height: 0.0,
        facing: Direction::East,
    };
    let held = |keeper, variable: i32, number: i32| {
        let held = Held {
            number: Some(number),
            since: 0,
            changed: 0,
        };
        (keeper, ItemId::new(variable), held)
    };
    let mut kept = vec![
        held(Keeper::Piece(ItemId::new(102)), 131, 4),
        held(Keeper::Room, 132, 7),
    ];
    for (number, user) in words("held ").into_iter().zip(2..) {
        kept.extend(
            number
                .parse()
                .map(|number| held(Keeper::Somebody(user), 130, number)),
        );
    }
    let id = RoomId::new(ROOM);
    let mut room = Room::new(id, layout, settings, arrangement, pages.clone())
        .with_wired(setups, Arc::default())
        .with_bots([bot])
        .with_pets([pet])
        .with_variables(kept, 0);
    let rights = words("room ")[1] == "1";
    for (person, ear) in (0..).zip(ears) {
        let to = square(&words(&format!("person {person} ")));
        enter(&mut room, person, rights, ear, to);
    }
    room
}

/// What one of the two hears from now on, in the words of the recording, and what they have then.
fn news(ears: &[Ear; 2], pages: &Pages) -> Vec<String> {
    let mut news = Vec::new();
    for (person, ear) in ears.iter().enumerate() {
        let lines = std::mem::take(&mut ear.0.lock().unwrap().lines);
        news.extend(lines.into_iter().map(|line| format!("{person} {line}")));
    }
    let changed: BTreeMap<usize, i32> = pages.0.lock().unwrap().drain(..).collect();
    news.extend(
        changed
            .iter()
            .map(|(person, number)| format!("v {person} {number}")),
    );
    news
}

#[test]
fn views_are_shown_around_the_same_way_and_what_is_said_on_them_ends_the_same() {
    let lines: Vec<&str> = FILMS
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    let (mut faults, mut ended) = (Vec::new(), 0);
    for scene in lines.chunk_by(|_, next| !next.starts_with("room ")) {
        let (ears, pages) = (<[Ear; 2]>::default(), Pages::default());
        let mut room = room(scene, &ears, &pages);
        let mut firsts = (1_000..).step_by(10);
        news(&ears, &pages);
        // The same number again is no news there.
        let mut held: BTreeMap<String, String> = BTreeMap::new();
        for (index, line) in scene.iter().enumerate() {
            let words: Vec<&str> = line.split(' ').collect();
            match words[0] {
                "held" => {
                    for (person, number) in words[1..].iter().enumerate() {
                        held.insert(person.to_string(), (*number).to_owned());
                    }
                    continue;
                }
                "do" => {
                    let trigger = ItemId::new(firsts.next().unwrap());
                    room.apply(Command::Click(visit(words[1]), trigger));
                }
                "skip" => room.apply(WiredCommand::SkipScene(visit(words[1])).into()),
                "end" => {
                    let person: usize = words[1].parse().unwrap();
                    let heard = ears[person].0.lock().unwrap();
                    let Some(said) = heard.said.get(words[2]) else {
                        faults.push(format!(
                            "{}\nhas never been said",
                            scene[..=index].join("\n")
                        ));
                        break;
                    };
                    let id = if words[3] == "1" {
                        said[0]
                    } else {
                        said[said.len() - 1]
                    };
                    drop(heard);
                    let of = ROOM + words[4].parse::<i32>().unwrap();
                    let how = (id, words[5].parse().unwrap());
                    let ends = WiredCommand::ConcludeSpeech(visit(words[1]), of, how);
                    room.apply(ends.into());
                    ended += 1;
                }
                "wait" => {
                    for count in 1..LONG {
                        let _ = room.tick(Tick { count, skipped: 0 });
                    }
                    news(&ears, &pages);
                    continue;
                }
                _ => continue,
            }
            let theirs = scene[index + 1..].iter();
            let mut theirs: Vec<&str> = theirs
                .take_while(|line| line.starts_with(['0', '1', 'v']))
                .copied()
                .collect();
            let mut ours = news(&ears, &pages);
            ours.retain(|line| {
                let Some((person, number)) = line
                    .strip_prefix("v ")
                    .and_then(|rest| rest.split_once(' '))
                else {
                    return true;
                };
                let was = held.insert(person.to_owned(), number.to_owned());
                was.as_deref() != Some(number)
            });
            // The emulator goes through several people as they come out of a hash set.
            theirs.sort_unstable();
            ours.sort_unstable();
            if ours != theirs {
                let scene = scene[..=index].join("\n");
                faults.push(format!("{scene}\nours   {ours:?}\ntheirs {theirs:?}\n"));
                break;
            }
        }
    }
    assert!(ended > 50, "{ended}");
    assert!(faults.is_empty(), "{} faults\n{}", faults.len(), faults[0]);
}
