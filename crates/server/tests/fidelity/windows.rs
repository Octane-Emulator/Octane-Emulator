//! What is in the windows of furniture and on labels, what is wrong with it, and what clients are told of both.
//!
//! `tests/golden/windows.txt` has furniture with a window, one piece after the other. A `window` says what it is and what it
//! is written down as, a `>` is what somebody sends to set it, and a `*` the answer to that. After each of them that changes
//! something come the text it is written down as from then on (`=`), the form for it (`:`), what whoever it is opened for is
//! told (`!`, with nothing if it cannot be opened), what triggers can wait for in it (`i`) and something that somebody does in
//! it then (`d`): the number that goes with it, its name, what else is sent, the answer, and what triggers know it by, with a
//! `-` for what there is none of. `shuts` and `sets` are for that piece as well. There is a question called `presa` in the
//! room.
//!
//! `tests/golden/labels.txt` has a `label` with its number, colour, readers, whether it stays open, and what somebody writes on
//! it, and one that is `read` from a text. `=` is what it is written down as, and `:` what somebody is told who may read it.
//! `all`, `none` and `gone` are what somebody is told of two labels as they come in, of none, and of one that is taken away.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use polaris_game::furniture::window::{Order, WindowKind, is_input};
use polaris_game::furniture::wired::{BoxKind, Setup};
use polaris_game::furniture::{FloorItem, Kind, Mount, Nature};
use polaris_game::{
    Arrangement, Arrival, Client, Command, Definition, Departure, Direction, Ears, Entry, Item,
    ItemId, Keys, Layout, Ledger, Pace, Pocket, Position, Presence, Rights, Room, Settings, Sway,
    Understanding, VisitId, WiredCommand, WiredPass,
};
use polaris_protocol::{Packet, PacketReader};
use polaris_runtime::{Room as _, RoomId};
use polaris_server::furniture::window;
use polaris_server::sample;
use polaris_server::wired::stored;
use serde_json::Value;

const WINDOWS: &str = include_str!("../golden/windows.txt");
const LABELS: &str = include_str!("../golden/labels.txt");

/// The piece the file is about, the question beside it, and the first box of the stack that opens the window.
const PIECE: ItemId = ItemId::new(700);
const QUESTION: i32 = 701;
const STACK: i32 = 710;

const ME: VisitId = VisitId::new(1);

/// Hears what is told of windows and labels.
#[derive(Clone, Default)]
struct Ear(Arc<Mutex<Vec<String>>>);

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        let told = [796, 1271, 1873, 2237, 2991, 3271, 3596, 9486];
        if told.contains(&packet.header().get()) {
            self.0.lock().unwrap().push(crate::hex(packet));
        }
    }

    fn left(self, _: Departure) {}
}

/// Has what is written down of windows and boxes.
#[derive(Clone, Default)]
struct Pages(Arc<Mutex<Vec<String>>>);

impl Ledger for Pages {
    fn enter(&self, entry: Entry) {
        let text = match entry {
            Entry::WindowSet(_, window) => window::write(&window),
            Entry::Wired(_, setup) => stored::write(&setup),
            _ => return,
        };
        self.0.lock().unwrap().push(text);
    }
}

fn piece(id: i32, behaviour: &str, (x, y): (u16, u16)) -> FloorItem {
    let definition = Definition {
        mount: Mount::Floor,
        width: 1,
        length: 1,
        kind: Kind::of(behaviour, "", ""),
        ..(*sample::article(1).definition).clone()
    };
    FloorItem {
        item: Item {
            definition: Arc::new(definition),
            ..sample::item(id, 2)
        },
        position: Position::new(x, y),
        rotation: Direction::North,
        z: 0.0,
    }
}

/// A room with some furniture and boxes, and somebody in it who may do anything with those.
struct Stage {
    room: Room<Ear>,
    ear: Ear,
    pages: Pages,
}

impl Stage {
    fn new(floor: Vec<FloorItem>, boxes: &[(i32, &str)]) -> Self {
        let arrangement = Arrangement::new(floor, [], false);
        let setups: BTreeMap<ItemId, Setup> = boxes
            .iter()
            .map(|&(id, text)| {
                let id = ItemId::new(id);
                let Nature::Wired(Some(kind)) =
                    arrangement.item(id).unwrap().definition.kind.nature
                else {
                    panic!("this is no box");
                };
                let setup = stored::read(kind, text, &arrangement);
                (id, setup.unwrap_or_else(|| Setup::fresh(kind)))
            })
            .collect();
        let (ear, pages) = (Ear::default(), Pages::default());
        let layout = Layout::parse(&["0000000000"; 10].join("\r"), 0, 0, 2).unwrap();
        let settings = Settings::default();
        let room = Room::new(RoomId::new(1), layout, settings, arrangement, pages.clone());
        let mut room = room.with_wired(setups, Arc::default());
        room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            sent: None,
            visit: ME,
            profile: sample::account(2).profile(polaris_game::room::profile::GroupRole::None),
            rights: Rights::Owner,
            presence: Presence::default(),
            ears: Ears::default(),
            words: polaris_game::room::pet::Words::default(),
            keys: Keys::default(),
            wired: WiredPass {
                may_look: true,
                may_set: Sway::Everything,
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
        })));
        Self { room, ear, pages }
    }

    /// With a window and what opens it.
    fn with_window(behaviour: &str, text: &str) -> Self {
        let of = |mut item: FloorItem, text: &str| {
            let Nature::Window(kind) = item.item.definition.kind.nature else {
                panic!("this has no window: {behaviour}");
            };
            item.item.window = Some(Arc::new(window::read(kind, text)));
            item
        };
        let taken = r#"{"identifier":"presa"}"#;
        let floor = vec![
            of(piece(PIECE.get(), behaviour, (4, 4)), text),
            of(piece(QUESTION, "wf_ui_cutscene_options", (6, 4)), taken),
            piece(STACK, "wf_trg_click_furni", (2, 2)),
            piece(STACK + 1, "wf_act_open_ui", (2, 2)),
        ];
        let opens = r#"{"itemIds":[700],"option":1}"#;
        let mut stage = Self::new(floor, &[(STACK, "{}"), (STACK + 1, opens)]);
        stage.heard();
        stage
    }

    fn heard(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.ear.0.lock().unwrap())
    }

    /// What somebody hears that something is done for.
    fn told(&mut self, command: impl Into<Command<Ear>>) -> Vec<String> {
        self.room.apply(command.into());
        self.heard()
    }

    /// What was written down since the last time.
    fn written(&self) -> Option<String> {
        self.pages.0.lock().unwrap().drain(..).next_back()
    }
}

fn unescaped(text: &'static str) -> String {
    crate::Fields(text.split('\t')).unescaped()
}

fn as_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn bytes(hex: &str) -> Vec<u8> {
    let byte = |index: usize| u8::from_str_radix(&hex[2 * index..2 * index + 2], 16).unwrap();
    (0..hex.len().div_euclid(2)).map(byte).collect()
}

fn lines(golden: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let lines = golden.lines().filter(|line| !line.starts_with('#'));
    lines.map(|line| line.split_once(' ').unwrap_or((line, "")))
}

#[test]
fn windows_are_set_and_shown_and_answered_the_same() {
    let mut stage = Stage::with_window("wf_ui_notification", "");
    let (mut kind, mut current) = (WindowKind::Notification, String::new());
    let mut answer = Vec::new();
    for (word, rest) in lines(WINDOWS) {
        let one = |told: Vec<String>| told.first().cloned().unwrap_or_else(|| "-".to_owned());
        match word {
            "window" => {
                let (behaviour, text) = rest.split_once(' ').unwrap();
                kind = WindowKind::named(behaviour).unwrap();
                current = unescaped(text);
                stage = Stage::with_window(behaviour, &current);
                current = window::write(&window::read(kind, &current));
                answer.clear();
            }
            ">" => {
                let body = bytes(rest);
                let order = Order::read(&mut PacketReader::new(&body)).unwrap();
                let clean = order.worded(str::to_owned).map(Box::new);
                let command = WiredCommand::SetWindow(ME, Box::new(order), clean);
                answer = stage.told(command);
                current = stage.written().unwrap_or(current);
            }
            "*" => assert_eq!(answer, [rest]),
            "=" if answer.is_empty() => {
                // The emulator remembers what means nothing to such a window until somebody sets it.
                let theirs = window::read(kind, &unescaped(rest));
                assert_eq!(window::read(kind, &current), theirs);
            }
            "=" => assert_eq!(as_json(&current), as_json(&unescaped(rest))),
            ":" => assert_eq!(one(stage.told(WiredCommand::AskWindow(ME, PIECE))), rest),
            "!" => {
                let mut told = stage.told(Command::Click(ME, ItemId::new(STACK)));
                // What was open is shut first.
                let shown = told.pop().unwrap_or_else(|| "-".to_owned());
                assert_eq!(shown, rest);
                assert!(told.len() < 2, "{told:?}");
            }
            "i" => {
                let inputs = window::read(kind, &current).inputs();
                assert_eq!(inputs.join(" "), rest);
            }
            "d" => {
                let parts: Vec<&str> = rest.split('\t').collect();
                let (request, name) = parts[0].split_once(' ').unwrap();
                let (request, value) = (request.parse().unwrap(), parts[1].to_owned());
                let done = WiredCommand::AnswerWindow(ME, PIECE, request, name.to_owned(), value);
                assert_eq!(one(stage.told(done)), parts[2], "{rest}");
                let own = window::read(kind, &current);
                let input = own.takes(name).then(|| own.input(name));
                assert_eq!(input.as_deref().unwrap_or("-"), parts[3]);
            }
            "sets" => {
                let used = Command::Use(ME, PIECE);
                assert_eq!(stage.told(used), [rest]);
            }
            "shuts" => {
                stage = Stage::with_window("wf_ui_warning", "");
                stage.told(Command::Click(ME, ItemId::new(STACK)));
                let again = stage.told(Command::Click(ME, ItemId::new(STACK)));
                assert_eq!(again.first().map(String::as_str), Some(rest));
                assert_eq!(again.len(), 2);
            }
            "shape" => {
                let (is_one, name) = rest.split_once(' ').unwrap();
                assert_eq!(is_input(name), is_one == "1", "{name}");
            }
            _ => panic!("what is this: {word} {rest}"),
        }
    }
}

#[test]
fn labels_are_written_and_shown_the_same() {
    let label = |id: i32| piece(id, "wf_label", (3, 3));
    let kind = BoxKind::named("wf_label").unwrap();
    let nothing = Arrangement::default();
    let (mut written, mut told) = (String::new(), Vec::new());
    for (word, rest) in lines(LABELS) {
        match word {
            "label" => {
                let words: Vec<&str> = rest.splitn(5, ' ').collect();
                let id: i32 = words[0].parse().unwrap();
                let mut stage = Stage::new(vec![label(id)], &[(id, "")]);
                let id = ItemId::new(id);
                let text = WiredCommand::WriteLabel(ME, id, unescaped(words[4]));
                stage.told(text);
                let looks = (words[1].parse().unwrap(), words[2].parse().unwrap());
                told = stage.told(WiredCommand::SetLabel(ME, id, looks, words[3] == "1"));
                written = stage.written().unwrap();
            }
            "read" => {
                let setup = stored::read(kind, rest, &nothing);
                written = stored::write(&setup.unwrap_or_else(|| Setup::fresh(kind)));
            }
            "=" => assert_eq!(as_json(&written), as_json(&unescaped(rest))),
            ":" => assert_eq!(told, [rest]),
            "all" | "gone" => {
                let boxes = [
                    (5, r#"{"text":"uno","visibility":1}"#),
                    (9, r#"{"text":"due","alwaysOpen":true}"#),
                ];
                let mut stage = Stage::new(vec![label(9), label(5)], &boxes);
                let heard = stage.heard();
                let taken = Command::PickUp(ME, ItemId::new(9));
                let theirs = if word == "all" {
                    heard
                } else {
                    stage.told(taken)
                };
                assert_eq!(theirs, [rest]);
            }
            "none" => assert_eq!(Stage::new(Vec::new(), &[]).heard(), [rest]),
            _ => panic!("what is this: {word} {rest}"),
        }
    }
}
