//! Codes for the boxes of a room, written and read by both.
//!
//! `tests/golden/wired_blueprints.txt` holds rooms of the emulator full of boxes of all sorts, set to whatever came up, the code
//! each has for them, and what becomes of that in another room. It has these lines:
//!
//! - `near`, `there`, `guild`, `article`, `allowed` and `blocked`: other rooms, boxes in them, groups, furniture there is and
//!   the effects that boxes have people wear, as in the files of [`wired`](crate::wired);
//! - `piece`: something that is no box and lies in every room: its number, its name, its behaviour, whether it is for the floor
//!   (`S`) or for walls, its article, its square, its height, its direction, how many states it has, whose it is, and its
//!   state;
//! - `lie`: a box that lies in every room, one after the other on its square: its number, its behaviour, its square, and what
//!   it is set to as the database has it;
//! - `room`: a room, and whether whoever does all of it may have boxes do anything;
//! - `box`: another box in it: its number, its name, its behaviour, its square, its height, its direction, and what it is set to,
//!   if anybody has set it;
//! - `code`: what has come of asking for the code, how many boxes there are in it, and the code;
//! - `into`: another room where everything lies so far to the right and further down, whether somebody stands at the corner of
//!   it and builds from there, whether boxes may come out of their inventory, and which pieces are missing. What was `101` in
//!   the one is `1101` there;
//! - `holes`: the squares of that room where there is no floor;
//! - `has`: the boxes that lie there and that nobody has set, by what they are in the first room; `others` those of
//!   somebody else; `held` those that are in the inventory, where `500` has the number `2500`;
//! - `asked` and `built`: what they are told of the code before they mean it, and once they do, compressed as the code is;
//! - `now`: the boxes that are there after that, compressed as well: the number of each, its square, its height, its direction,
//!   its state, and what it is set to.
//!
//! What is refused there has changed some of the box all the same, so that the second try can fail for another reason than the
//! first. Boxes that this happens to are not in the file, nor are those that do not keep what is on their form as we do, which
//! [`wired`](crate::wired) is about.
//!
//! `tests/golden/wired_codes.txt` is of codes that somebody has made up, and has these lines:
//!
//! - `reads`: a code, and after a tab what is read of it: a number that says why it is none, or `0` and the corner. Then come
//!   the boxes, each with everything on its form or `no` if that is none that anybody could fill in, and last what else is
//!   on it;
//! - `packet`: what it says, and all of it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Read as _;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use flate2::read::GzDecoder;
use polaris_game::furniture::chest::{Chest, Inside, Seeds};
use polaris_game::furniture::wired::{Blueprint, Bounty, BoxKind, Form, Pick, Setup};
use polaris_game::furniture::{
    Drawing, FloorItem, Kind, Mount, Nature, Owner, Spot, WallItem, WallPlace,
};
use polaris_game::room::profile::GroupRole;
use polaris_game::{
    Appraisal, Arrangement, Arrival, Client, Command, Construction, Definition, Departure,
    Direction, Ears, Entry, Headway, Item, ItemId, Keys, Layout, Ledger, MonitorRules, Order, Pace,
    Pocket, Position, Presence, Rights, Room, Settings, Supplies, Sway, Understanding, VisitId,
    WiredCommand, WiredPass, WiredRules,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId};
use polaris_server::account::{Account, Grant, Rank};
use polaris_server::chat::Editor;
use polaris_server::chest::size;
use polaris_server::command::Vocabulary;
use polaris_server::knowledge::Texts;
use polaris_server::sundry::packet::{Donated, donated};
use polaris_server::wired::blueprint::Status;
use polaris_server::wired::packet;
use polaris_server::wired::{blueprint, stored};
use polaris_server::{House, sample};

use crate::wired::{EVENTS, articles, guilds, in_order, is_in_no_order, neighbours, wardrobe};

const GOLDEN: &str = include_str!("../golden/wired_blueprints.txt");
const CODES: &str = include_str!("../golden/wired_codes.txt");

const OWNER: i32 = 2;
const VISIT: VisitId = VisitId::new(1);

/// How many squares there are on either side of a room.
const SIDE: usize = 18;

/// How much is added to the numbers of what lies in the second room, and to those of what is in the inventory.
const THERE: i32 = 1_000;
const HELD: i32 = 2_000;

fn unpacked(text: &str) -> String {
    let packed = STANDARD.decode(text).unwrap();
    let mut text = String::new();
    GzDecoder::new(&*packed).read_to_string(&mut text).unwrap();
    text
}

/// Something in a room.
#[derive(Debug, Clone)]
struct Thing {
    id: i32,
    name: &'static str,
    behaviour: &'static str,
    is_wall: bool,
    article: i32,
    square: (u16, u16),
    z: f64,
    rotation: i32,
    states: i32,
    owner: i32,
    state: String,
    /// What it is set to, if it is a box and anybody has set it.
    text: Option<String>,
}

impl Thing {
    fn piece(line: &'static str) -> Self {
        let words: Vec<&str> = line.splitn(12, ' ').collect();
        Self {
            id: words[0].parse().unwrap(),
            name: words[1],
            behaviour: words[2],
            is_wall: words[3] == "I",
            article: words[4].parse().unwrap(),
            square: (words[5].parse().unwrap(), words[6].parse().unwrap()),
            z: words[7].parse().unwrap(),
            rotation: words[8].parse().unwrap(),
            states: words[9].parse().unwrap(),
            owner: words[10].parse().unwrap(),
            state: crate::unescaped(words[11]),
            text: None,
        }
    }

    fn of_box(line: &'static str) -> Self {
        let words: Vec<&str> = line.splitn(8, ' ').collect();
        Self {
            id: words[0].parse().unwrap(),
            name: words[1],
            behaviour: words[2],
            is_wall: false,
            article: 20,
            square: (words[3].parse().unwrap(), words[4].parse().unwrap()),
            z: words[5].parse().unwrap(),
            rotation: words[6].parse().unwrap(),
            states: 1,
            owner: OWNER,
            state: "0".to_owned(),
            text: words.get(7).map(|text| crate::unescaped(text)),
        }
    }

    /// The boxes that lie in every room, each on top of those before it.
    fn lying(lines: impl Iterator<Item = &'static str>) -> Vec<Self> {
        let mut boxes: Vec<Self> = Vec::new();
        for line in lines {
            let words: Vec<&str> = line.splitn(5, ' ').collect();
            let square = (words[2].parse().unwrap(), words[3].parse().unwrap());
            let below = boxes.iter().filter(|other| other.square == square).count();
            boxes.push(Self {
                id: words[0].parse().unwrap(),
                name: words[1],
                behaviour: words[1],
                is_wall: false,
                article: 20,
                square,
                z: 0.5 * f64::from(u8::try_from(below).unwrap()),
                rotation: 0,
                states: 1,
                owner: OWNER,
                state: "0".to_owned(),
                text: Some(crate::unescaped(words[4])),
            });
        }
        boxes
    }

    /// The same in the other room, so far away and with another number.
    fn there(&self, (x, y): (u16, u16), more: i32) -> Self {
        let square = if self.is_wall {
            self.square
        } else {
            (self.square.0 + x, self.square.1 + y)
        };
        Self {
            id: self.id + more,
            square,
            ..self.clone()
        }
    }

    fn item(&self) -> Item {
        let mut item = sample::item(self.id, self.article);
        let heights = if self.behaviour == "multiheight" {
            vec![0.5, 1.0, 2.0]
        } else {
            Vec::new()
        };
        item.definition = Arc::new(Definition {
            id: self.article,
            name: self.name.to_owned(),
            mount: if self.is_wall {
                Mount::Wall
            } else {
                Mount::Floor
            },
            width: 1,
            length: 1,
            height: 0.5,
            heights,
            states: self.states,
            allows_stacking: true,
            allows_walking: true,
            kind: Kind::of(self.behaviour, "", ""),
            drawing: Drawing::default(),
            ..(*item.definition).clone()
        });
        item.owner = Owner {
            id: self.owner,
            name: "Prova".into(),
        };
        // What has no state is in the first, as in the hotel.
        if !self.state.is_empty() {
            item.state.clone_from(&self.state);
        }
        if let Nature::Chest(keeps) = item.definition.kind.nature {
            let mut inside = Inside::default();
            inside.care.answers_wired = true;
            item.chest = Some(Arc::new(Chest::new(
                item.id,
                size(keeps, self.behaviour),
                true,
                Seeds::default(),
                inside,
            )));
        }
        item
    }
}

fn arrangement(things: &[Thing]) -> Arrangement {
    let floor = things.iter().filter(|thing| !thing.is_wall);
    let floor = floor.map(|thing| FloorItem {
        item: thing.item(),
        position: Position::new(thing.square.0, thing.square.1),
        rotation: Direction::from_rotation(thing.rotation),
        z: thing.z,
    });
    let walls = things.iter().filter(|thing| thing.is_wall);
    let walls = walls.map(|thing| WallItem {
        item: thing.item(),
        place: WallPlace::parse(&format!(":w=3,{} l=12,30 l", thing.square.0)).unwrap(),
    });
    Arrangement::new(floor, walls, false)
}

/// The state furniture was said to have last.
#[derive(Debug, Clone, Default)]
struct Ear(Arc<Mutex<BTreeMap<i32, String>>>);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        if packet.header().get() == 2376 {
            let (frame, _) = polaris_protocol::frame::decode(packet.frame())
                .unwrap()
                .unwrap();
            let mut body = PacketReader::new(frame.body);
            let id = body.read_i32().unwrap();
            let state = body.read_i32().unwrap().to_string();
            self.0.lock().unwrap().insert(id, state);
        }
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

/// A room with somebody in it, whose it is.
struct Stage {
    room: Room<Ear>,
    pages: Pages,
    ear: Ear,
}

impl Stage {
    fn set(things: &[Thing], holes: &[(usize, usize)], house: &House, bounty: Bounty) -> Self {
        let mut rows = vec!["0".repeat(SIDE); SIDE];
        for &(x, y) in holes {
            rows[y].replace_range(x..=x, "x");
        }
        let layout = Layout::parse(&rows.join("\r"), 0, 0, 2).unwrap();
        let arrangement = arrangement(things);
        let setups = things.iter().filter_map(|thing| {
            let kind = BoxKind::named(thing.behaviour)?;
            let text = thing.text.as_deref()?;
            let setup = stored::read(kind, text, &arrangement);
            let setup = setup.unwrap_or_else(|| Setup::fresh(kind));
            Some((ItemId::new(thing.id), setup))
        });
        let setups: HashMap<ItemId, Setup> = setups.collect();
        let settings = Settings {
            owner: Owner {
                id: OWNER,
                name: "Prova".into(),
            },
            idling: None,
            wired: WiredRules {
                limits: house.wired.limits,
                articles: articles(GOLDEN),
                wardrobe: Arc::new(wardrobe(GOLDEN)),
                // There somebody was in the room before any box was. Nothing is to go off for it that they come in here.
                monitor: MonitorRules {
                    work: 0,
                    ..MonitorRules::default()
                },
                ..WiredRules::default()
            },
            ..Settings::default()
        };
        let pages = Pages::default();
        let room = Room::new(RoomId::new(1), layout, settings, arrangement, pages.clone());
        let mut room = room.with_wired(setups, Arc::default());
        let ear = Ear::default();
        room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            visit: VISIT,
            profile: sample::account(OWNER).profile(GroupRole::None),
            rights: Rights::Owner,
            presence: Presence::default(),
            ears: Ears::default(),
            words: polaris_game::room::pet::Words::default(),
            keys: Keys::default(),
            wired: WiredPass {
                may_look: true,
                may_set: Sway::Everything,
                bounty,
                ..WiredPass::default()
            },
            understands: Understanding::default(),
            pocket: Arc::new(Pocket::default()),
            headway: Headway::default(),
            effect: 0,
            effect_for: 0,
            muted_until: 0,
            silenced_until: 0,
            pace: Pace::default(),
            sent: None,
            welcome: Vec::new(),
            poll: None,
            afterword: Vec::new(),
            client: ear.clone(),
        })));
        pages.0.lock().unwrap().clear();
        Self { room, pages, ear }
    }

    fn take(&self) -> Vec<Entry> {
        std::mem::take(&mut *self.pages.0.lock().unwrap())
    }

    fn apply(&mut self, command: WiredCommand) {
        self.room.apply(command.into());
    }
}

fn house() -> House {
    let events = ("navigator.eventcategories".to_owned(), EVENTS.to_owned());
    House::new(&polaris_server::Settings::new([events].into()))
}

/// Whoever does all of it.
fn author(may_do_anything: bool) -> Account {
    // They may use every bubble there is.
    let grants = [
        Some("acc_anychatcolor"),
        may_do_anything.then_some("acc_superwired"),
    ];
    let grants = grants.into_iter().flatten();
    let grants = grants.map(|grant| (grant.to_owned(), Grant::Held));
    Account {
        rank: Rank {
            permissions: grants.collect(),
            ..Rank::default()
        },
        ..sample::account(OWNER)
    }
}

/// The numbers after a word.
fn numbers(line: &str) -> Vec<i32> {
    let words = line.split(' ').filter(|word| !word.is_empty());
    words.map(|word| word.parse().unwrap()).collect()
}

/// What the recording has of one room and the one it is built again in.
struct Scene {
    may_do_anything: bool,
    things: Vec<Thing>,
    code: [&'static str; 3],
    shift: (u16, u16),
    is_at_their_feet: bool,
    takes_from_inventory: bool,
    there: Vec<Thing>,
    /// The squares of that room where there is no floor.
    holes: Vec<(usize, usize)>,
    held: Vec<Thing>,
    /// What they are told before they mean it, and then.
    told: [String; 2],
    now: String,
}

impl Scene {
    fn all() -> Vec<Self> {
        let named = |name: &'static str| GOLDEN.lines().filter_map(move |l| l.strip_prefix(name));
        let mut lies: Vec<Thing> = named("piece ").map(Thing::piece).collect();
        lies.extend(Thing::lying(named("lie ")));
        let mut rooms: Vec<Vec<&'static str>> = Vec::new();
        for line in GOLDEN.lines() {
            if line.starts_with("room ") {
                rooms.push(vec![line]);
            } else if let Some(room) = rooms.last_mut() {
                room.push(line);
            }
        }
        rooms.iter().map(|room| Self::of(&lies, room)).collect()
    }

    fn of(everywhere: &[Thing], lines: &[&'static str]) -> Self {
        let named = |name: &'static str| {
            let mut found = lines.iter().filter_map(move |line| line.strip_prefix(name));
            found.next().unwrap()
        };
        let boxes = lines.iter().filter_map(|line| line.strip_prefix("box "));
        let mut things = everywhere.to_vec();
        things.extend(boxes.map(Thing::of_box));
        let into = numbers(named("into "));
        let (moved, missing) = into.split_at(4);
        let shift = (
            u16::try_from(moved[0]).unwrap(),
            u16::try_from(moved[1]).unwrap(),
        );
        let [has, others, held] = ["has", "others", "held"].map(|name| numbers(named(name)));
        let is_piece = |thing: &&Thing| thing.text.is_none() && !thing.is_box();
        let pieces = things.iter().filter(is_piece);
        let pieces = pieces.filter(|thing| !missing.contains(&thing.id));
        let mut there: Vec<Thing> = pieces.map(|thing| thing.there(shift, THERE)).collect();
        let fresh = |id: &i32, more| {
            let thing = things.iter().find(|thing| thing.id == *id).unwrap();
            Thing {
                text: None,
                rotation: 0,
                ..thing.there(shift, more)
            }
        };
        there.extend(has.iter().map(|id| fresh(id, THERE)));
        there.extend(others.iter().map(|id| Thing {
            owner: 3,
            ..fresh(id, THERE)
        }));
        let code: Vec<&str> = named("code ").split(' ').collect();
        Self {
            may_do_anything: named("room ").ends_with(" 1"),
            code: code.try_into().unwrap(),
            shift,
            is_at_their_feet: moved[2] == 1,
            takes_from_inventory: moved[3] == 1,
            held: held.iter().map(|id| fresh(id, HELD)).collect(),
            there,
            holes: numbers(named("holes"))
                .chunks(2)
                .map(|hole| (hole[0].try_into().unwrap(), hole[1].try_into().unwrap()))
                .collect(),
            told: ["asked ", "built "].map(|name| unpacked(named(name))),
            now: unpacked(named("now ")),
            things,
        }
    }
}

impl Thing {
    fn is_box(&self) -> bool {
        BoxKind::named(self.behaviour).is_some()
    }
}

/// The emulator forgets to say where the people come from on the forms of these.
const FORGETFUL: &str = "triggerer_match";

/// A blueprint as the emulator has it, without what we keep to ourselves: what is in the chests, and what other rooms of the
/// owner there are, of which boxes with a text of another room list all.
fn without_secrets(json: &str) -> String {
    let json = without_rooms(json);
    let mut parts = json.split(r#"{"type":"#);
    let mut all = parts.next().unwrap().to_owned();
    for part in parts {
        all.push_str(r#"{"type":"#);
        match part.split_once(r#""ints":["#) {
            Some((before, after)) if part.starts_with(r#""wf_storage"#) => {
                let (_, after) = after.split_once(']').unwrap();
                write!(all, r#"{before}"ints":[]{after}"#).unwrap();
            }
            _ => all.push_str(part),
        }
    }
    all
}

/// What we have of such a box, forgetting it as well.
fn without_people(thing: &str) -> String {
    let people = r#""userSources":["#;
    match thing.split_once(people) {
        Some((before, after)) if before.contains(FORGETFUL) => {
            let (_, after) = after.split_once(']').unwrap();
            format!("{before}{people}]{after}")
        }
        _ => thing.to_owned(),
    }
}

fn without_rooms(json: &str) -> String {
    const START: &str = r#"{\"rooms\":["#;
    let mut parts = json.split(START);
    let mut all = parts.next().unwrap().to_owned();
    for part in parts {
        let (_, after) = part.split_once(r#"]}","picks""#).unwrap();
        write!(all, r#"{START}]}}","picks"{after}"#).unwrap();
    }
    all
}

/// The JSON in a code.
fn inside(code: &str) -> String {
    unpacked(code.strip_prefix("OWS1:").unwrap())
}

/// What a code is built by.
fn construction(scene: &Scene, is_meant: bool) -> Construction {
    let mut drawn = blueprint::read(scene.code[2]).unwrap();
    // The emulator takes no more than twelve sources from a code, and writes thirteen for these.
    let too_long = drawn.boxes.iter_mut();
    let too_long = too_long.filter(|drawn| drawn.name.starts_with("wf_act_send_dataframe"));
    for drawn in too_long.filter(|drawn| !drawn.is_fresh) {
        assert!(drawn.form.take().is_some(), "it can be built here");
    }
    Construction {
        blueprint: drawn,
        is_at_their_feet: scene.is_at_their_feet,
        takes_from_inventory: scene.takes_from_inventory,
        is_meant,
        spares: Vec::new(),
    }
}

/// The forms a room asks for, worded as the hotel does.
fn worded(
    scene: &Scene,
    house: &House,
    blueprint: &Blueprint,
    places: &[usize],
) -> BTreeMap<usize, Form> {
    let author = author(scene.may_do_anything);
    let editor = Editor::new(&house.chat, Vec::new(), Vec::new());
    let vocabulary = Vocabulary::new(&Texts::default());
    let forms = places.iter().map(|&place| {
        let mut form = blueprint.boxes[place].form.clone().unwrap();
        house.wired.word(&mut form, &author, &editor, 100, 0);
        let dictated = vocabulary.dictated(&form.text, Some(&author.rank));
        form.commander = dictated.map(|_| author.id);
        (place, form)
    });
    forms.collect()
}

/// The room a scene is built again in, with whoever does so where they stand.
fn room_there(scene: &Scene, house: &House) -> Stage {
    let bounty = if scene.may_do_anything {
        Bounty::Everything
    } else {
        Bounty::Nothing
    };
    let mut stage = Stage::set(&scene.there, &scene.holes, house, bounty);
    let corner = blueprint::read(scene.code[2]).unwrap().corner;
    let corner = (
        u16::try_from(corner.0).unwrap() + scene.shift.0,
        u16::try_from(corner.1).unwrap() + scene.shift.1,
    );
    stage.room.apply(Command::Order(VISIT, Order::Leap(true)));
    let corner = Position::new(corner.0, corner.1);
    stage.room.apply(Command::Walk(VISIT, corner));
    stage.take();
    stage
}

/// Has a code built, and gives back what they are told of it and all that was written down.
fn build(
    stage: &mut Stage,
    scene: &Scene,
    house: &House,
    is_meant: bool,
) -> (Construction, Appraisal, Vec<Entry>) {
    let construction = construction(scene, is_meant);
    let held: Vec<Item> = scene.held.iter().map(Thing::item).collect();
    let spares = held
        .iter()
        .map(|item| (item.id, Arc::clone(&item.definition)));
    let construction = Construction {
        spares: spares.collect(),
        ..construction
    };
    stage.apply(WiredCommand::Plan(VISIT, Box::new(construction)));
    let mut entries = stage.take();
    let asked = entries
        .iter()
        .position(|entry| matches!(entry, Entry::MaterialAsked(..)));
    if let Some(Entry::MaterialAsked(_, construction, material)) =
        asked.map(|index| entries.remove(index))
    {
        let sent = held
            .into_iter()
            .filter(|item| material.boxes.contains(&item.id));
        let supplies = Supplies {
            boxes: sent.collect(),
            forms: worded(scene, house, &construction.blueprint, &material.forms),
            neighbours: neighbours(GOLDEN),
            guilds: guilds(GOLDEN),
        };
        stage.apply(WiredCommand::Build(VISIT, construction, Box::new(supplies)));
        entries.extend(stage.take());
    }
    let built = entries
        .iter()
        .position(|entry| matches!(entry, Entry::Built(..)));
    let built = built.map(|index| entries.remove(index));
    let Some(Entry::Built(_, construction, Some(appraisal))) = built else {
        panic!("nobody was told what became of it");
    };
    (*construction, *appraisal, entries)
}

/// A box in the second room as it is after that.
struct Placed {
    behaviour: &'static str,
    square: (u16, u16),
    z: f64,
    rotation: i32,
    text: Option<String>,
}

/// The boxes that are there now, as the recording has them.
fn now(scene: &Scene, stage: &Stage, entries: &[Entry]) -> Vec<String> {
    let is_told = |thing: &&Thing| thing.is_box() || thing.behaviour.starts_with("wf_storage");
    let there = scene.there.iter().filter(is_told).map(|thing| {
        let placed = Placed {
            behaviour: thing.behaviour,
            square: thing.square,
            z: thing.z,
            rotation: thing.rotation,
            text: None,
        };
        (thing.id, placed)
    });
    let mut there: BTreeMap<i32, Placed> = there.collect();
    for entry in entries {
        match entry {
            Entry::Placed(_, record) => {
                let id = record.id.get();
                let held = scene.held.iter().find(|thing| thing.id == id).unwrap();
                let Spot::Floor {
                    position,
                    rotation,
                    z,
                } = record.spot
                else {
                    panic!("there are no boxes on walls");
                };
                let placed = Placed {
                    behaviour: held.behaviour,
                    square: (position.x, position.y),
                    z,
                    rotation: rotation.rotation().into(),
                    text: None,
                };
                there.insert(id, placed);
            }
            Entry::Wired(id, setup) => {
                there.get_mut(&id.get()).unwrap().text = Some(stored::write(setup));
            }
            _ => {}
        }
    }
    let shown = stage.ear.0.lock().unwrap();
    let lines = there.into_iter().map(|(id, placed)| {
        let is_shown = shown.get(&id).map_or("0", String::as_str);
        let text = placed.text.unwrap_or_default();
        let text = in_order(&text, is_in_no_order(placed.behaviour));
        let ((x, y), z, rotation) = (placed.square, placed.z, placed.rotation);
        format!(
            "{id} {} {x} {y} {z:?} {rotation} {is_shown} {text}",
            placed.behaviour
        )
    });
    lines.collect()
}

/// The same line as the recording has it, with what is written there in the same order. What is no selector has no state worth
/// the name.
fn in_our_words(scene: &Scene, line: &str) -> String {
    let words: Vec<&str> = line.splitn(7, ' ').collect();
    let [id, x, y, z, rotation, state, text] = words[..] else {
        panic!("what is this: {line}");
    };
    let id: i32 = id.parse().unwrap();
    let mut things = scene.there.iter().chain(&scene.held);
    let behaviour = things.find(|thing| thing.id == id).unwrap().behaviour;
    let text = crate::unescaped(text);
    let text = in_order(&text, is_in_no_order(behaviour));
    let state = if state.is_empty() { "0" } else { state };
    format!("{id} {behaviour} {x} {y} {z} {rotation} {state} {text}")
}

/// What there is to say of a prize that is written wrongly, which the emulator tells by itself and then says no more here.
fn without_prizes(report: &str) -> String {
    let why = r#""reason":"#;
    let entries = by_things(report).map(|entry| match entry.split_once(why) {
        Some((before, after)) if before.contains(r#""type":"wf_act_give_reward"#) => {
            let is_refused = after.len() > 4 && before.contains(r#""status":4"#);
            let end = after.rfind('"').filter(|_| is_refused);
            let after = end.map_or("", |end| &after[end + 1..]);
            if is_refused {
                format!("{before}{why}\"wiredmenu.share.import.reason.refused\"{after}")
            } else {
                entry.to_owned()
            }
        }
        _ => entry.to_owned(),
    });
    entries.collect::<Vec<_>>().join("},{")
}

/// The lines that are not the same, one below the other.
fn differences<'a>(
    ours: impl IntoIterator<Item = &'a str>,
    theirs: impl IntoIterator<Item = &'a str>,
) -> String {
    let (ours, theirs): (Vec<&str>, Vec<&str>) =
        (ours.into_iter().collect(), theirs.into_iter().collect());
    let mut all = String::new();
    for index in 0..ours.len().max(theirs.len()) {
        let [ours, theirs] = [&ours, &theirs].map(|lines| lines.get(index).copied());
        if ours != theirs {
            writeln!(all, "ours   {ours:?}\ntheirs {theirs:?}").unwrap();
        }
    }
    all
}

/// JSON with a line for each thing in it.
fn by_things(json: &str) -> impl Iterator<Item = &str> {
    json.split("},{")
}

#[test]
fn a_room_has_the_code_that_it_has_there() {
    let house = house();
    let mut faults = String::new();
    let mut behaviours = BTreeSet::new();
    for (index, scene) in Scene::all().iter().enumerate() {
        let boxes = scene.things.iter().filter(|thing| thing.is_box());
        behaviours.extend(boxes.map(|thing| thing.behaviour));
        let mut stage = Stage::set(&scene.things, &[], &house, Bounty::Nothing);
        stage.apply(WiredCommand::DrawUp(VISIT));
        let Some(Entry::DrawnUp(_, count, Some(drawn))) = stage.take().pop() else {
            panic!("nothing is drawn up");
        };
        let [status, boxes, theirs] = scene.code;
        assert_eq!((status, boxes), ("0", &*count.to_string()));
        let code = blueprint::write(&drawn).unwrap();
        assert_eq!(
            blueprint::read(&code).as_ref(),
            Ok(&*drawn),
            "it is read again"
        );
        let ours = inside(&code);
        let ours: Vec<String> = by_things(&ours).map(without_people).collect();
        let theirs = without_secrets(&inside(theirs));
        let ours = ours.iter().map(String::as_str);
        let differ = differences(ours, by_things(&theirs));
        if !differ.is_empty() {
            writeln!(faults, "room {index}\n{differ}").unwrap();
        }
    }
    assert!(faults.is_empty(), "{faults}");
    assert!(behaviours.len() > 320, "only {}", behaviours.len());
}

#[test]
fn the_same_becomes_of_a_code_that_does_there() {
    let house = house();
    let mut faults = String::new();
    let mut fates = BTreeSet::new();
    for (index, scene) in Scene::all().iter().enumerate() {
        let mut stage = room_there(scene, &house);
        for (is_meant, theirs) in [false, true].into_iter().zip(&scene.told) {
            let (construction, appraisal, entries) = build(&mut stage, scene, &house, is_meant);
            fates.extend(
                appraisal
                    .findings
                    .iter()
                    .map(|found| format!("{:?}", found.fate)),
            );
            let ours = without_prizes(&blueprint::report(&construction, &appraisal));
            let differ = differences(by_things(&ours), by_things(theirs));
            if !differ.is_empty() {
                writeln!(faults, "room {index}, meant: {is_meant}\n{differ}").unwrap();
            }
            if is_meant {
                let ours = now(scene, &stage, &entries);
                let theirs = scene.now.lines().map(|line| in_our_words(scene, line));
                let theirs: Vec<String> = theirs.collect();
                let [ours, theirs] = [&ours, &theirs].map(|l| l.iter().map(String::as_str));
                let differ = differences(ours, theirs);
                if !differ.is_empty() {
                    writeln!(faults, "room {index}, now\n{differ}").unwrap();
                }
            } else {
                assert_eq!(entries, [], "nothing becomes of what nobody means");
            }
        }
    }
    assert!(faults.is_empty(), "{faults}");
    assert!(
        fates.len() >= 6,
        "hardly anything has become of them: {fates:?}"
    );
}

/// What a blueprint says, as the recording has it.
fn in_their_words(read: &Result<Blueprint, Status>) -> String {
    let drawn = match read {
        Ok(drawn) => drawn,
        Err(why) => return why.number().to_string(),
    };
    let mut all = format!("0 {} {}", drawn.corner.0, drawn.corner.1);
    for drawn in &drawn.boxes {
        let Some(form) = &drawn.form else {
            all.push_str("\tno");
            continue;
        };
        let picks = drawn.picks.iter().map(|pick| match pick {
            Pick::Box(place) => format!("b{place}"),
            Pick::Piece(place) => format!("f{place}"),
        });
        let picks: Vec<String> = picks.collect();
        let text = form.text.replace('\\', "\\\\").replace('\n', "\\n");
        write!(
            all,
            "\t{}|{}|{}|{}|{}|{}|{:?}|{text}|[{}]|{}|{}|{}|{}|{}",
            drawn.name,
            drawn.family,
            drawn.offset.0,
            drawn.offset.1,
            drawn.rotation,
            drawn.is_fresh,
            form.numbers,
            picks.join(", "),
            form.delay,
            form.quantifier,
            form.narrows,
            form.inverts,
            form.variables.len(),
        )
        .unwrap();
    }
    all.push_str("\tfurni");
    for piece in &drawn.pieces {
        match piece {
            Some(piece) => {
                let (x, y) = piece.offset;
                write!(all, " {},{x},{y},{}", piece.name, piece.below).unwrap();
            }
            None => all.push_str(" -"),
        }
    }
    all
}

#[test]
fn a_code_that_somebody_has_made_up_is_read_the_same() {
    let lines = CODES.lines().filter_map(|line| line.strip_prefix("reads "));
    let (mut count, mut apart) = (0, 0);
    let mut faults = String::new();
    for line in lines {
        let (code, theirs) = line.split_once('\t').unwrap();
        let code = crate::unescaped(code);
        let ours = in_their_words(&blueprint::read(&code));
        count += 1;
        // Something that is said twice in one place, and what is only nearly JSON, is read there.
        if ours == "5" && theirs.starts_with("0 ") {
            apart += 1;
        } else if ours != theirs {
            writeln!(faults, "{}\nours   {ours}\ntheirs {theirs}", said_by(&code)).unwrap();
        }
    }
    assert!(faults.is_empty(), "{faults}");
    assert!(count > 100, "only {count}");
    assert_eq!(apart, 2);
}

/// What a code says, if anybody can tell, and the code otherwise.
fn said_by(code: &str) -> String {
    let packed = code.strip_prefix("OWS1:");
    let packed = packed.and_then(|packed| STANDARD.decode(packed).ok());
    let mut text = Vec::new();
    match packed.map(|packed| GzDecoder::new(&*packed).read_to_end(&mut text)) {
        Some(Ok(_)) => String::from_utf8_lossy(&text).chars().take(400).collect(),
        _ => code.to_owned(),
    }
}

#[test]
fn a_client_is_told_of_codes_and_of_furniture_for_nothing_in_the_same_packets() {
    let statuses = [
        Status::Done,
        Status::NotAllowed,
        Status::Nothing,
        Status::TooLong,
        Status::TooMany,
        Status::Unreadable,
        Status::Unknown,
    ];
    let status = |number: &str| {
        let mut statuses = statuses.into_iter();
        statuses.find(|status| status.number().to_string() == number)
    };
    let mut count = 0;
    for line in CODES
        .lines()
        .filter_map(|line| line.strip_prefix("packet "))
    {
        let (what, theirs) = line.split_once('\t').unwrap();
        let words: Vec<&str> = what.split(' ').collect();
        let ours = match words[..] {
            ["code", number, boxes, code] => {
                packet::code(status(number).unwrap(), boxes.parse().unwrap(), code)
            }
            ["refused", number, is_meant] => {
                let why = status(number).unwrap();
                packet::report(&blueprint::refusal(why, is_meant == "true"))
            }
            ["donated", what] => donated(match what {
                "0" => Donated::Done,
                "1" => Donated::Forbidden,
                _ => Donated::Failed,
            }),
            _ => panic!("what is this: {line}"),
        };
        assert_eq!(crate::hex(&ours.unwrap()), theirs, "{what}");
        count += 1;
    }
    assert_eq!(count, 16);
}
