//! Whole rooms, played again.
//!
//! `tests/golden/furnished_rooms.txt` is what happened in rooms of the reference implementation,
//! running, while two people in each put furniture down, moved it, used it, picked it up and walked
//! about: everything they did, and every packet about furniture and people that either was sent.
//! The same is done here, and the same has to come back.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::{Drawing, Kind, Mount, Owner, WallPlace};
use polaris_game::room::profile::{Backdrop, Gender, GroupRole, NameStyle, Pose};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Item,
    ItemId, Layout, Ledger, Pace, Placement, Position, Presence, Profile, Rights, Room, Rules,
    Settings, VisitId,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId, Tick};

const GOLDEN: &str = include_str!("../../golden/furnished_rooms.txt");

/// The packets the recording has.
const HEARD: [u16; 12] = [
    558, 1369, 1534, 1640, 1778, 1992, 2009, 2187, 2376, 2703, 3208, 3776,
];

/// The packets that are the inventory's and not the room's.
const INVENTORY: [&str; 4] = ["104", "159", "2103", "3151"];

#[derive(Debug, Clone, Default)]
struct Ear(Arc<Mutex<Vec<String>>>);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        if HEARD.contains(&packet.header().get()) {
            self.0.lock().unwrap().push(in_words(packet));
        }
    }

    fn left(self, why: Departure) {
        panic!("somebody left: {why:?}");
    }
}

/// Writes a packet down the way the recording does.
fn in_words(packet: &Packet) -> String {
    let (frame, _) = polaris_protocol::frame::decode(packet.frame())
        .unwrap()
        .unwrap();
    let mut body = PacketReader::new(frame.body);
    let mut text = packet.header().get().to_string();
    match packet.header().get() {
        558 => {
            let mut squares: Vec<String> = (0..body.read_u8().unwrap())
                .map(|_| {
                    let (x, y) = (body.read_u8().unwrap(), body.read_u8().unwrap());
                    format!(" {x:02},{y:02},{}", body.read_i16().unwrap())
                })
                .collect();
            squares.sort();
            text.extend(squares);
        }
        1640 => {
            let records: Vec<String> = (0..body.read_i32().unwrap())
                .map(|_| {
                    let mut record = String::new();
                    for _ in 0..3 {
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
                    record + "/" + &statuses.join("/")
                })
                .collect();
            write!(text, " {}", records.join(" ; ")).unwrap();
        }
        _ => {
            text.push(' ');
            for byte in frame.body {
                write!(text, "{byte:02x}").unwrap();
            }
        }
    }
    text
}

/// What somebody heard, with what may come in any order put in one.
///
/// The reference implementation goes through people and squares in the order of a hash set, tells of
/// the freed squares twice when something is picked up, and tells of people square by square, twice of
/// those it moves to another square as it goes.
fn in_order(heard: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in heard {
        if let Some(people) = line.strip_prefix("1640 ") {
            if let Some(last) = lines.last_mut().filter(|last| last.starts_with("1640 ")) {
                last.push_str(" ; ");
                last.push_str(people);
                continue;
            }
        } else if line.starts_with("558 ") && lines.last() == Some(&line) {
            continue;
        }
        lines.push(line);
    }
    for line in &mut lines {
        if let Some(people) = line.strip_prefix("1640 ") {
            let mut people: Vec<&str> = people.split(" ; ").collect();
            people.sort_by_key(|record| record.split(' ').next());
            people.dedup();
            *line = format!("1640 {}", people.join(" ; "));
        }
    }
    lines
}

#[derive(Debug, Clone, Default)]
struct Pages(Arc<Mutex<Vec<Entry>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        // What counts for somebody has tests of its own.
        if !matches!(entry, Entry::Feat(_) | Entry::Strove(..)) {
            self.0.lock().unwrap().push(entry);
        }
    }
}

struct Stage {
    room: Room<Ear>,
    ears: [Ear; 2],
    pages: Pages,
}

impl Stage {
    /// A room as a line of the recording describes it, with both people in it.
    fn set(line: &str) -> Self {
        let words: Vec<&str> = line.split(' ').collect();
        let [_, _, model, door, flags @ ..] = words.as_slice() else {
            panic!("not a room: {line}");
        };
        let is_on = |flag: &str| flags.iter().any(|f| f.strip_prefix(flag) == Some("=1"));

        let layout = Layout::parse(&model.replace('/', "\r"), 0, door.parse().unwrap(), 2).unwrap();
        let settings = Settings {
            owner: owner(0),
            walking: Rules {
                max_step_height: 1.1,
                diagonals: is_on("diagonal"),
                allow_walkthrough: is_on("through"),
                ..Rules::default()
            },
            leave_by_door: false,
            idling: None,
            ..Settings::default()
        };
        let pages = Pages::default();
        let mut room = Room::new(
            RoomId::new(1),
            layout,
            settings,
            Arrangement::new([], [], is_on("under")),
            pages.clone(),
        );
        let ears = [Ear::default(), Ear::default()];
        let rights = [
            Rights::Owner,
            if is_on("rights") {
                Rights::Given
            } else {
                Rights::None
            },
        ];
        for (who, (ear, rights)) in ears.iter().zip(rights).enumerate() {
            room.apply(Command::Enter(Box::new(Arrival {
                by: None,
                sent: None,
                visit: visit(who),
                profile: profile(who),
                rights,
                presence: Presence::default(),
                ears: Ears::default(),
                words: polaris_game::room::pet::Words::default(),
                keys: polaris_game::Keys::default(),
                wired: polaris_game::WiredPass::default(),
                understands: polaris_game::Understanding::default(),
                pocket: Arc::default(),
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
            })));
        }
        let mut stage = Self { room, ears, pages };
        stage.tick();
        for ear in &stage.ears {
            ear.0.lock().unwrap().clear();
        }
        stage
    }

    fn tick(&mut self) {
        self.room.tick(Tick {
            count: 0,
            skipped: 0,
        });
    }

    fn heard(&self) -> [Vec<String>; 2] {
        self.ears
            .each_ref()
            .map(|ear| in_order(std::mem::take(&mut *ear.0.lock().unwrap())))
    }
}

fn visit(who: usize) -> VisitId {
    VisitId::new(who as u64)
}

/// The two people in the recording, by the numbers they have in its database.
fn owner(who: usize) -> Owner {
    let (id, name) = if who == 0 { (2, "Prova") } else { (3, "Altra") };
    Owner {
        id,
        name: name.into(),
    }
}

fn profile(who: usize) -> Profile {
    let owner = owner(who);
    Profile {
        id: owner.id,
        name: owner.name.to_string(),
        motto: String::new(),
        figure: String::new(),
        gender: Gender::Male,
        backdrop: Backdrop::default(),
        pose: Pose::default(),
        name_style: NameStyle::default(),
        favourite_group: None,
        group_role: GroupRole::None,
        groups: Vec::new(),
        achievement_score: 0,
        badge_rank: None,
        tags: Vec::new(),
    }
}

/// The catalogue the recording begins with.
fn definition(line: &str) -> Definition {
    let words: Vec<&str> = line.split(' ').collect();
    let [
        _,
        mount,
        id,
        sprite,
        name,
        kind,
        width,
        length,
        height,
        allows,
        states,
        heights,
    ] = words.as_slice()
    else {
        panic!("not a definition: {line}");
    };
    let allows = |what: usize| allows.as_bytes().get(what) == Some(&b'1');
    Definition {
        id: id.parse().unwrap(),
        sprite: sprite.parse().unwrap(),
        name: (*name).to_owned(),
        title: String::new(),
        mount: if *mount == "S" {
            Mount::Floor
        } else {
            Mount::Wall
        },
        width: width.parse().unwrap(),
        length: length.parse().unwrap(),
        height: height.parse().unwrap(),
        heights: heights.split(';').filter_map(|h| h.parse().ok()).collect(),
        allows_stacking: allows(0),
        allows_walking: allows(1),
        allows_sitting: allows(2),
        allows_lying: allows(3),
        is_invisible: false,
        states: states.parse().unwrap(),
        kind: Kind::of(kind, name, name),
        service: polaris_game::furniture::Service::default(),
        drawing: Drawing::default(),
    }
}

/// Does what a line of the recording says was done.
fn act(stage: &mut Stage, catalogue: &HashMap<&str, Arc<Definition>>, line: &str) {
    let words: Vec<&str> = line.split(' ').collect();
    let who = |text: &str| -> usize { text.parse().unwrap() };
    let id = |text: &str| ItemId::new(text.parse().unwrap());
    let at = |x: &str, y: &str| Position::new(x.parse().unwrap(), y.parse().unwrap());
    let facing = |text: &str| Direction::from_rotation(text.parse().unwrap());

    let command = match words.as_slice() {
        ["cycle"] => return stage.tick(),
        ["walk", w, x, y] => Command::Walk(visit(who(w)), at(x, y)),
        ["pick", w, item] => Command::PickUp(visit(who(w)), id(item)),
        ["use", w, item] => Command::Use(visit(who(w)), id(item)),
        ["move", w, item, x, y, rotation] => {
            Command::Move(visit(who(w)), id(item), at(x, y), facing(rotation))
        }
        ["hang", w, item, place @ ..] => Command::MoveOnWall(
            visit(who(w)),
            id(item),
            WallPlace::parse(&place.join(" ")).unwrap(),
        ),
        ["place", w, item, definition, look, spot @ ..] => {
            let item = Item {
                id: id(item),
                definition: Arc::clone(&catalogue[definition]),
                owner: owner(who(w)),
                borrower: None,
                state: if *look == "-" { "" } else { look }.to_owned(),
                limited: None,
                rented_for: -1,
                allows_underpass: false,
                stage: polaris_game::furniture::Stage::default(),
                leads_to: None,
                crest: None,
                colour: None,
                video: None,
                growth: None,
                chest: None,
                scores: None,
                window: None,
            };
            let placement = if let [x, y, rotation] = spot
                && !x.starts_with(':')
            {
                Placement::Floor(at(x, y), facing(rotation))
            } else {
                Placement::Wall(WallPlace::parse(&spot.join(" ")).unwrap())
            };
            Command::Place(visit(who(w)), Box::new(item), placement)
        }
        _ => panic!("nothing one can do: {line}"),
    };
    stage.room.apply(command);
}

/// Whether anything of a player's inventory changed hands, as the recording has it.
fn is_delivery(line: &str) -> bool {
    INVENTORY.contains(&line.split(' ').next().unwrap_or_default())
}

#[test]
fn every_room_goes_as_it_went_in_the_reference_implementation() {
    let elsewhere = std::env::var("POLARIS_FURNISHED_ROOMS").ok();
    let recording = elsewhere.map(|path| std::fs::read_to_string(path).unwrap());
    let recording = recording.as_deref().unwrap_or(GOLDEN);

    let mut catalogue = HashMap::new();
    let mut stage = None;
    let mut story = Vec::new();
    let (mut rooms, mut deeds, mut wrong) = (0, 0, Vec::new());
    let mut lines = recording.lines().peekable();

    while let Some(line) = lines.next() {
        if line.starts_with("furniture ") {
            let definition = definition(line);
            let id = line.split(' ').nth(2).unwrap();
            catalogue.insert(id, Arc::new(definition));
            continue;
        }
        if line.starts_with("room ") {
            stage = Some(Stage::set(line));
            story = vec![line];
            rooms += 1;
            continue;
        }
        let (Some(deed), Some(room)) = (line.strip_prefix("> "), stage.as_mut()) else {
            continue;
        };

        let mut theirs = [Vec::new(), Vec::new()];
        let mut has_delivery = false;
        while let Some(heard) =
            lines.next_if(|line| !["> ", "room", "end"].iter().any(|s| line.starts_with(s)))
        {
            let Some((who, packet)) = heard.split_once(' ').filter(|(who, _)| *who != "tiles")
            else {
                continue;
            };
            if is_delivery(packet) {
                has_delivery = true;
                continue;
            }
            for (person, theirs) in ["0", "1"].iter().zip(&mut theirs) {
                if who == "*" || who == *person {
                    theirs.push(packet.to_owned());
                }
            }
        }
        let theirs = theirs.map(in_order);

        story.push(deed);
        act(room, &catalogue, deed);
        let ours = room.heard();
        let entries = std::mem::take(&mut *room.pages.0.lock().unwrap());
        let changes_hands = entries
            .iter()
            .any(|entry| matches!(entry, Entry::Placed(..) | Entry::PickedUp(..)));
        deeds += 1;

        // Where a recording was broken off, the reference implementation had just done something it
        // leaves to chance, or had turned a piece and then refused to.
        if lines.peek() == Some(&"end") {
            continue;
        }
        if ours != theirs || changes_hands != has_delivery {
            wrong.push(format!(
                "{}\n   theirs {theirs:#?}\n   ours   {ours:#?}",
                story.join("\n")
            ));
            // What follows from here on is another story.
            stage = None;
        }
    }

    wrong.sort_by_key(String::len);
    assert!(
        wrong.is_empty(),
        "{} of {rooms} rooms went another way; the first:\n{}",
        wrong.len(),
        wrong.first().unwrap()
    );
    assert!(rooms >= 60 && deeds >= 2000, "{rooms} rooms, {deeds} deeds");
}
