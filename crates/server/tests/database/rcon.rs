//! RCON, beside what the emulator's own answered and left in the same database when nobody was in the hotel.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use polaris_server::house::Settings;
use polaris_server::rcon::order::{Respects, Update};
use polaris_server::rcon::records::RconRecords as _;
use polaris_server::{Doors, House, run};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::Fixture;

/// Until something that is noted down after the answer has to be there.
const TRIES: u32 = 600;

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

/// A hotel that is only there for its website.
struct Open {
    address: SocketAddr,
    shutdown: oneshot::Sender<()>,
    running: JoinHandle<()>,
}

impl Open {
    async fn new(hotel: &Fixture, settings: HashMap<String, String>) -> Self {
        let mut settings = settings;
        settings.insert("hotel.rooms.auto.idle".to_owned(), "0".to_owned());
        let house = House::new(&Settings::new(settings));
        let web = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let rcon = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = rcon.local_addr().unwrap();
        let doors = Doors {
            web,
            rcon: Some(rcon),
        };
        let store = Arc::new(hotel.another_store());
        let (shutdown, asked) = oneshot::channel();
        let running = tokio::spawn(async move {
            let closing = async {
                drop(asked.await);
            };
            run(doors, house, store, closing).await.unwrap();
        });
        Self {
            address,
            shutdown,
            running,
        }
    }

    async fn close(self) {
        self.shutdown.send(()).unwrap();
        self.running.await.unwrap();
    }

    async fn ask(&self, request: &str) -> String {
        let mut site = TcpStream::connect(self.address).await.unwrap();
        site.write_all(request.as_bytes()).await.unwrap();
        site.shutdown().await.unwrap();
        let mut answer = String::new();
        site.read_to_string(&mut answer).await.unwrap();
        answer
    }
}

/// Rows in an order of their own: the database does not keep the one that is asked for within a question.
fn sorted(rows: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = rows.split('\n').collect();
    rows.sort_unstable();
    rows
}

/// Everything that is looked at, in one go.
fn whole(looks: &[String]) -> String {
    let mut question = "SELECT CONCAT_WS('\u{1f}'".to_owned();
    for look in looks {
        write!(
            question,
            ", (SELECT COALESCE(GROUP_CONCAT(r SEPARATOR '\n'), '') FROM ({look}) AS looked)"
        )
        .unwrap();
    }
    question.push(')');
    question
}

/// Reads what is looked at until it is as it should be, or it is clear that it is not going to be.
async fn compare(hotel: &Fixture, looks: &[String], expected: &BTreeMap<usize, String>, at: &str) {
    let question = whole(looks);
    for tried in 0.. {
        let seen = hotel.ask_long(&question);
        let seen: Vec<&str> = seen.split('\u{1f}').collect();
        let is_right = expected
            .iter()
            .all(|(&table, left)| sorted(seen[table]) == sorted(left));
        if is_right {
            return;
        }
        if tried == TRIES {
            for (&table, left) in expected {
                assert_eq!(
                    sorted(seen[table]),
                    sorted(left),
                    "after {at}\nin {}",
                    looks[table]
                );
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Plays a recording over. Gives back how much was asked.
async fn play(hotel: &Fixture, golden: &str) -> usize {
    let mut looks: Vec<String> = Vec::new();
    let mut expected: BTreeMap<usize, String> = BTreeMap::new();
    let mut settings = HashMap::new();
    let mut open: Option<Open> = None;
    let mut last = String::new();
    let mut count = 0;
    for line in golden.lines().chain(["end"]) {
        let fields: Vec<&str> = line.split('\t').collect();
        if !matches!(fields[..], ["table", ..]) && !last.is_empty() {
            compare(hotel, &looks, &expected, &last).await;
            hotel.run("UPDATE users_settings SET mute_end_timestamp = 77");
            // Whoever was muted is not any more.
            let people = hotel.ask_long(&whole(&looks[1..2]));
            expected.insert(1, people);
            last.clear();
        }
        match fields[..] {
            ["look", _, question] => looks.push(question.to_owned()),
            ["sql", statement] => hotel.run(statement),
            ["hotel"] => {
                if let Some(open) = open.take() {
                    open.close().await;
                }
                settings.clear();
            }
            ["setting", name, value] => {
                settings.insert(name.to_owned(), text(value));
            }
            ["table", table, left] => {
                expected.insert(table.parse().unwrap(), text(left));
            }
            ["start"] => "the start".clone_into(&mut last),
            ["ask", request, answer] => {
                if open.is_none() {
                    open = Some(Open::new(hotel, settings.clone()).await);
                }
                let request = text(request);
                let answer = if answer == "-" {
                    String::new()
                } else {
                    text(answer)
                };
                let told = open.as_ref().unwrap().ask(&request).await;
                assert_eq!(told, answer, "to {request}");
                last = request;
                count += 1;
            }
            _ => assert!(line.starts_with('#') || line == "end", "{line}"),
        }
    }
    if let Some(open) = open {
        open.close().await;
    }
    count
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "waits for the emulator's answers in golden/rcon.txt, which its owner uploads"]
async fn a_website_is_answered_as_the_emulator_answers_it() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_RCON_GOLDEN")
        .unwrap_or_else(|_| format!("{}/tests/golden/rcon.txt", env!("CARGO_MANIFEST_DIR")));
    let golden = std::fs::read_to_string(path).unwrap();
    hotel.run("INSERT INTO emulator_texts (`key`, `value`) VALUES ('unbanned', 'Lifted')");
    let count = play(&hotel, &golden).await;
    assert!(count > 1800, "{count}");
}

#[test]
fn what_a_website_changes_is_written_down() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, look) VALUES (7, 'Séb', '', 1, '', '', 'hd-1');
INSERT INTO users_settings (user_id, respects_received, achievement_score) VALUES (7, 2147483600, 5);",
    );
    let store = &hotel.store;
    let by = Respects {
        given: 1,
        received: 100,
        left: 2,
    };
    assert_eq!(
        [7, 8].map(|user| store.add_respects(user, by).unwrap()),
        [true, false]
    );
    let to = Update {
        score: 3,
        old_chat: Some(true),
        figure: Some("hd-2".to_owned()),
        ..Update::default()
    };
    assert_eq!(
        [7, 8].map(|user| store.update_user(user, &to).unwrap()),
        [true, false]
    );
    // What is so already is not something that fails.
    assert!(store.allow_naming(7, false).unwrap());
    assert!(store.mute_until(7, 0).unwrap() && !store.mute_until(8, 0).unwrap());
    let kept = "SELECT CONCAT_WS(' ', respects_given, respects_received, daily_respect_points, achievement_score,
        old_chat, look) FROM users_settings JOIN users ON users.id = user_id";
    let before = hotel.ask(kept);
    assert!(before.starts_with("1 2147483647 "), "{before}");
    assert!(before.ends_with(" 8 1 hd-2"), "{before}");
    let asker = store.ask_to_befriend(7, 9).unwrap().unwrap();
    assert_eq!(
        (asker.name.as_str(), asker.figure.as_str()),
        ("Séb", "hd-2")
    );
    assert_eq!(store.ask_to_befriend(7, 9).unwrap(), None);
}
