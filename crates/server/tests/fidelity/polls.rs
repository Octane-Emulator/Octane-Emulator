//! What a whole room is asked, held to what the emulator's own classes answered. Polls themselves are compared in the tests of
//! the database, where the emulator answered them too.

use std::sync::{Arc, Mutex};

use polaris_game::room::pet::Words;
use polaris_game::room::profile::GroupRole;
use polaris_game::{
    Arrangement, Arrival, Client, Command, Departure, Ears, Entry, Keys, Layout, Ledger, Pace,
    Presence, Rights, Room, Settings, Understanding, VisitId, WiredPass,
};
use polaris_protocol::Packet;
use polaris_runtime::{Room as _, RoomId, Tick};
use polaris_server::poll::Reply;
use polaris_server::sample;

/// What it says of votes and what is asked.
const ABOUT: [u16; 3] = [2665, 2589, 1066];

#[derive(Debug, Clone, Default)]
struct Ear(Arc<Mutex<Vec<String>>>);

impl Ear {
    fn take(&self) -> String {
        let heard = std::mem::take(&mut *self.0.lock().unwrap());
        if heard.is_empty() {
            "-".to_owned()
        } else {
            heard.join(",")
        }
    }
}

impl Client for Ear {
    fn send(&self, packet: &Packet) {
        if ABOUT.contains(&packet.header().get()) {
            self.0.lock().unwrap().push(super::hex(packet));
        }
    }

    fn left(self, _: Departure) {}
}

#[derive(Debug)]
struct Shredder;

impl Ledger for Shredder {
    fn enter(&self, _: Entry) {}
}

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

struct Stage {
    room: Room<Ear>,
    visits: u64,
}

impl Stage {
    fn new() -> Self {
        let layout = Layout::parse("xxx\r000\r000", 0, 1, 2).unwrap();
        let room = Room::new(
            RoomId::new(1),
            layout,
            Settings::default(),
            Arrangement::default(),
            Shredder,
        );
        Self {
            room: room.with_variables([], 1_000_000),
            visits: 0,
        }
    }

    fn enter(&mut self, user: i32) -> (VisitId, Ear) {
        self.visits += 1;
        let (visit, ear) = (VisitId::new(self.visits), Ear::default());
        self.room.apply(Command::Enter(Box::new(Arrival {
            by: None,
            visit,
            profile: sample::account(user).profile(GroupRole::None),
            rights: Rights::None,
            presence: Presence::default(),
            ears: Ears::default(),
            words: Words::default(),
            keys: Keys::default(),
            wired: WiredPass::default(),
            understands: Understanding::default(),
            pocket: Arc::default(),
            headway: polaris_game::Headway::default(),
            muted_until: 0,
            silenced_until: 0,
            effect: 0,
            effect_for: 0,
            pace: Pace::Walk,
            welcome: Vec::new(),
            poll: None,
            afterword: Vec::new(),
            sent: None,
            client: ear.clone(),
        })));
        (visit, ear)
    }
}

#[test]
#[ignore = "polls.txt is made, and is still to be put into tests/golden by hand"]
fn a_room_is_asked_and_answers_as_in_the_emulator() {
    let path = std::env::var("POLARIS_POLLS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/polls.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut stage = Stage::new();
    let (_, all) = stage.enter(99);
    let mut compared = 0;
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        let said = match line[..] {
            ["second", _] => {
                for _ in 0..2 {
                    stage.room.tick(Tick {
                        count: 0,
                        skipped: 0,
                    });
                }
                all.take()
            }
            ["quiz", question, seconds, _] => {
                let seconds = seconds.parse().unwrap();
                stage.room.apply(Command::Quiz(text(question), seconds));
                all.take()
            }
            ["enter", user, _] => {
                let (visit, ear) = stage.enter(user.parse().unwrap());
                stage.room.apply(Command::Leave(visit));
                ear.take()
            }
            ["vote", user, words, _] => {
                let (visit, _) = stage.enter(user.parse().unwrap());
                let reply = Reply::new(0, 0, vec![text(words)]).unwrap();
                if let Some(is_yes) = reply.vote() {
                    stage.room.apply(Command::Vote(visit, is_yes));
                }
                stage.room.apply(Command::Leave(visit));
                all.take()
            }
            _ => continue,
        };
        assert_eq!(said, *line.last().unwrap(), "{whole}");
        compared += 1;
    }
    assert_eq!(compared, 1303);
}
