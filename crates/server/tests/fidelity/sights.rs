//! What conditions say of people, and what boxes have them wear, asked again.
//!
//! `tests/golden/wired_sights.txt` is what the emulator's own boxes made of people, bots and pets in rooms where nobody
//! moves. Each room has these lines:
//!
//! - `room`: its number and its group;
//! - `person`: one of the two in it, with whether they are `M` or `F`, their score, their rank, whether they have rights
//!   there, the groups they are in or `-`, their square, what they dance, the sign they hold up or `-1`, whether they sleep
//!   and whether they sit. Then come what they say about themselves, their tags and how many those are;
//! - `bot` and `pet`: the others, by their numbers, with their names, their squares and what bots dance;
//! - `wear`: somebody puts on an effect;
//! - `ask` and `do`: a condition that is asked something, or an effect that goes off, because of one of the two. After that
//!   comes the square of its trigger, what sorts of people the selector beside it finds, and what it is set to;
//! - `=`: whether the condition is met;
//! - `*`: what everybody is told: the effect somebody wears now after `1167`, and the tags they have after `1255`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::wired::{BoxKind, Setup, Wardrobe};
use polaris_game::furniture::{FloorItem, Kind, Mount, Nature, Owner, Service, Stage as Condition};
use polaris_game::room::bot::{Bot, Lodger};
use polaris_game::room::pet::{Lodging, Pet, Words};
use polaris_game::room::profile::{Gender, GroupRole, Profile};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Gear,
    Gesture, Item, ItemId, Keys, Layout, Ledger, Order, Pace, Pocket, Position, Presence, Rights,
    Room, Settings, Understanding, VisitId, WiredPass, WiredRules,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId};
use polaris_server::sample;
use polaris_server::wired::stored;

const SIGHTS: &str = include_str!("../golden/wired_sights.txt");

/// What is toggled where a condition is met.
const LAMP: i32 = 900;

/// The furniture that gives people effects: its number, what it is, its column, the effects for men and for women, and those
/// it hands out. The last gives none.
const DRESSERS: [(i32, &str, &str, i32, i32, &str); 5] = [
    (170, "effect_tile", "0", 5, 6, ""),
    (171, "effect_vendingmachine", "1", 0, 0, "8,9"),
    (173, "effect_gate", "2", 12, 12, ""),
    (174, "effect_toggle", "3", 0, 6, ""),
    (101, "default", "4", 0, 0, ""),
];

/// The numbers of the units in the room, as the recording has them: the bots, the pet and the two people.
const UNITS: [i32; 5] = [2, 3, 4, 0, 1];

type Heard = Arc<Mutex<Vec<String>>>;

struct Ear(Heard);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        let (frame, _) = polaris_protocol::frame::decode(packet.frame())
            .unwrap()
            .unwrap();
        let mut body = PacketReader::new(frame.body);
        let header = packet.header().get();
        if !matches!(header, 1167 | 1255) {
            return;
        }
        let mut number = || body.read_i32().unwrap();
        let (unit, second) = (number(), number());
        let who = UNITS[usize::try_from(unit).unwrap()];
        let line = if header == 1167 {
            format!("1167 {who} {second} {}", number())
        } else {
            let tags = (0..second).map(|_| format!("\t{}", body.read_string().unwrap()));
            format!("1255 {who} {second}{}", tags.collect::<String>())
        };
        self.0.lock().unwrap().push(line);
    }

    fn left(self, _: Departure) {}
}

/// Hears whether the lamp has been toggled.
#[derive(Clone, Default)]
struct Pages(Arc<Mutex<bool>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        if matches!(entry, Entry::Changed(record) if record.id.get() == LAMP) {
            *self.0.lock().unwrap() = true;
        }
    }
}

fn piece(id: i32, behaviour: &str, (x, y): (&str, &str), service: Service) -> FloorItem {
    let definition = Definition {
        id: 16,
        sprite: 1,
        name: behaviour.to_owned(),
        title: behaviour.to_owned(),
        mount: Mount::Floor,
        width: 1,
        length: 1,
        height: 0.0,
        heights: vec![0.0],
        allows_stacking: true,
        allows_walking: true,
        allows_sitting: false,
        allows_lying: false,
        is_invisible: false,
        states: 99,
        kind: Kind::of(behaviour, "", ""),
        service,
        ..(*sample::article(1).definition).clone()
    };
    FloorItem {
        item: Item {
            borrower: None,
            id: ItemId::new(id),
            definition: Arc::new(definition),
            owner: Owner {
                id: 2,
                name: "Prova".into(),
            },
            state: "0".to_owned(),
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
        z: 0.0,
    }
}

/// One of the two people.
struct Person {
    profile: Profile,
    rank: i32,
    rights: Rights,
    square: Position,
    dance: i32,
    sign: i32,
    sleeps: bool,
    sits: bool,
}

impl Person {
    fn read(line: &str) -> Self {
        let parts: Vec<&str> = line.split('\t').collect();
        let words: Vec<&str> = parts[0].split(' ').collect();
        let number = |index: usize| words[index].parse::<i32>().unwrap();
        let account = sample::account(number(0) + 2);
        let tags = parts[2].split(';').take(parts[3].parse().unwrap());
        let groups = words[5].split(',').filter_map(|group| group.parse().ok());
        Self {
            profile: Profile {
                name: ["Prova", "Altra"][usize::try_from(number(0)).unwrap()].to_owned(),
                gender: if words[1] == "M" {
                    Gender::Male
                } else {
                    Gender::Female
                },
                achievement_score: number(2),
                motto: parts[1].to_owned(),
                tags: tags.map(str::to_owned).collect(),
                groups: groups.collect(),
                ..account.profile(GroupRole::None)
            },
            rank: number(3),
            rights: if number(4) == 1 {
                Rights::Owner
            } else {
                Rights::None
            },
            square: Position::new(words[6].parse().unwrap(), words[7].parse().unwrap()),
            dance: number(8),
            sign: number(9),
            sleeps: number(10) == 1,
            sits: number(11) == 1,
        }
    }

    /// Has them come in, go where they are to be and do what they do.
    fn enter(self, room: &mut Room<Ear>, visit: VisitId, heard: Heard) {
        room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            sent: None,
            visit,
            profile: self.profile,
            rights: self.rights,
            presence: Presence::default(),
            ears: Ears::default(),
            words: Words::default(),
            keys: Keys {
                rank: self.rank,
                ..Keys::default()
            },
            wired: WiredPass::default(),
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
            client: Ear(heard),
        })));
        room.apply(Command::Order(visit, Order::Leap(true)));
        room.apply(Command::Walk(visit, self.square));
        if self.dance > 0 {
            room.apply(Command::Order(visit, Order::Dance(self.dance)));
        }
        if let Ok(sign) = u8::try_from(self.sign) {
            room.apply(Command::Gesture(visit, Gesture::Sign(sign)));
        }
        if self.sits {
            room.apply(Command::Order(visit, Order::Sit));
        }
        if self.sleeps {
            room.apply(Command::Order(visit, Order::Sleep));
        }
    }
}

/// A box that is asked something or goes off.
struct Turn<'a> {
    is_question: bool,
    by: VisitId,
    square: (&'a str, &'a str),
    sorts: &'a str,
    behaviour: &'a str,
    text: &'a str,
}

impl<'a> Turn<'a> {
    fn read(line: &'a str) -> Option<Self> {
        let words: Vec<&str> = line.splitn(7, ' ').collect();
        let is_question = match words[0] {
            "ask" => true,
            "do" => false,
            _ => return None,
        };
        Some(Self {
            is_question,
            by: visit(words[1].parse().unwrap()),
            square: (words[2], words[3]),
            sorts: words[4],
            behaviour: words[5],
            text: words[6],
        })
    }

    /// The boxes it takes, the first of them by this number.
    fn boxes(&self, first: i32) -> Vec<(i32, &'a str, String)> {
        let found = format!(r#"{{"entityType":{}}}"#, self.sorts);
        let lamp = format!(r#"{{"itemIds":[{LAMP}],"furniSource":100}}"#);
        let mut boxes = vec![
            (first, "wf_trg_click_furni", "{}".to_owned()),
            (first + 1, "wf_slc_users_bytype", found),
            (first + 2, self.behaviour, self.text.to_owned()),
        ];
        if self.is_question {
            boxes.push((first + 3, "wf_act_toggle_state", lamp));
        }
        boxes
    }
}

fn visit(who: u64) -> VisitId {
    VisitId::new(who)
}

/// The room of some lines, with a stack for every turn there is.
fn room(lines: &[&str], heard: &Heard, pages: &Pages) -> Room<Ear> {
    let mut floor = vec![piece(LAMP, "default", ("9", "15"), Service::default())];
    for (id, behaviour, x, men, women, vends) in DRESSERS {
        let service = Service {
            hands_out: Service::hands_out(vends),
            effect_on_men: men,
            effect_on_women: women,
            ..Service::default()
        };
        floor.push(piece(id, behaviour, (x, "15"), service));
    }
    let turns = lines.iter().filter_map(|line| Turn::read(line));
    let mut texts = Vec::new();
    for (turn, first) in turns.zip((1_000..).step_by(10)) {
        for (id, behaviour, text) in turn.boxes(first) {
            floor.push(piece(id, behaviour, turn.square, Service::default()));
            texts.push((id, BoxKind::named(behaviour).unwrap(), text));
        }
    }
    let arrangement = Arrangement::new(floor, [], false);
    let setups: BTreeMap<ItemId, Setup> = texts
        .iter()
        .map(|(id, kind, text)| {
            let setup = stored::read(*kind, text, &arrangement).unwrap();
            (ItemId::new(*id), setup)
        })
        .collect();
    assert!(setups.keys().all(|id| {
        let item = arrangement.floor_item(*id).unwrap();
        matches!(item.item.definition.kind.nature, Nature::Wired(Some(_)))
    }));

    let words: Vec<&str> = lines[0].split(' ').collect();
    let layout = Layout::parse(&["0000000000"; 16].join("\r"), 0, 0, 2).unwrap();
    let settings = Settings {
        owner: Owner {
            id: 2,
            name: "Prova".into(),
        },
        group: words[2].parse().unwrap(),
        gear: Arc::new(Gear {
            reserved: [(102, 5), (136, 5), (178, 5)].into(),
            ..Gear::default()
        }),
        wired: WiredRules {
            wardrobe: Arc::new(Wardrobe {
                offered: Vec::new(),
                barred: [12].into(),
            }),
            ..WiredRules::default()
        },
        ..Settings::default()
    };
    let at = |x: &str, y: &str| Position::new(x.parse().unwrap(), y.parse().unwrap());
    let others = |sort: &str| -> Vec<Vec<&str>> {
        let lines = lines.iter().filter_map(|line| line.strip_prefix(sort));
        lines.map(|line| line.split(' ').collect()).collect()
    };
    let bots = others("bot ").into_iter().map(|bot| Lodger {
        bot: Bot {
            name: bot[1].to_owned(),
            dance: bot[4].parse().unwrap(),
            ..sample::bot(70 + bot[0].parse::<i32>().unwrap(), 2)
        },
        position: at(bot[2], bot[3]),
        height: 0.0,
        facing: Direction::East,
    });
    let pets = others("pet ").into_iter().map(|pet| Lodging {
        pet: Pet {
            name: pet[1].to_owned(),
            ..sample::pet(55, 2)
        },
        position: at(pet[2], pet[3]),
        height: 0.0,
        facing: Direction::East,
    });
    let (bots, pets): (Vec<Lodger>, Vec<Lodging>) = (bots.collect(), pets.collect());
    let mut room = Room::new(RoomId::new(1), layout, settings, arrangement, pages.clone())
        .with_wired(setups, Arc::default())
        .with_bots(bots)
        .with_pets(pets);
    let persons = lines.iter().filter_map(|line| line.strip_prefix("person "));
    for (person, who) in persons.map(Person::read).zip(0..) {
        let ear = if who == 0 {
            Arc::clone(heard)
        } else {
            Heard::default()
        };
        person.enter(&mut room, visit(who), ear);
    }
    room
}

#[test]
fn conditions_say_the_same_of_people_and_boxes_dress_them_the_same() {
    let lines: Vec<&str> = SIGHTS
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    let (mut faults, mut asked) = (Vec::new(), 0);
    for scene in lines.chunk_by(|_, next| !next.starts_with("room ")) {
        let (heard, pages) = (Heard::default(), Pages::default());
        let mut room = room(scene, &heard, &pages);
        let mut firsts = (1_000..).step_by(10);
        for (index, line) in scene.iter().enumerate() {
            heard.lock().unwrap().clear();
            *pages.0.lock().unwrap() = false;
            if let Some(worn) = line.strip_prefix("wear ") {
                let (who, effect) = worn.split_once(' ').unwrap();
                let order = Order::Wear(effect.parse().unwrap());
                room.apply(Command::Order(visit(who.parse().unwrap()), order));
                continue;
            }
            let Some(turn) = Turn::read(line) else {
                continue;
            };
            asked += 1;
            room.apply(Command::Click(turn.by, ItemId::new(firsts.next().unwrap())));
            let theirs = scene[index + 1..]
                .iter()
                .take_while(|line| line.starts_with(['*', '=']));
            // The emulator goes through several people as they come out of a hash set.
            let mut theirs: Vec<String> = theirs.map(|line| line[2..].to_owned()).collect();
            theirs.sort_unstable();
            let ours = if turn.is_question {
                vec![i32::from(*pages.0.lock().unwrap()).to_string()]
            } else {
                let mut heard = heard.lock().unwrap().clone();
                heard.sort_unstable();
                heard
            };
            if ours != theirs {
                let scene = scene[..=index].join("\n");
                faults.push(format!("{scene}\nours   {ours:?}\ntheirs {theirs:?}\n"));
                break;
            }
        }
    }
    assert!(
        faults.is_empty(),
        "{} faults\n{}",
        faults.len(),
        faults.join("\n")
    );
    assert!(asked > 400, "only {asked} were asked");
}
