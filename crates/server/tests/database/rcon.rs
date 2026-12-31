//! RCON, beside what the emulator's own answered and left in the same database when nobody was in the hotel.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use octane_server::club::Club;
use octane_server::house::Settings;
use octane_server::rcon::bounty::BountyRecords as _;
use octane_server::rcon::order::{Respects, Update};
use octane_server::rcon::records::RconRecords as _;
use octane_server::{Doors, House, Window, run};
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
        // Nobody has their day's worth of respects again, as it is with nothing but these orders.
        settings.insert("hotel.refill.daily".to_owned(), i32::MAX.to_string());
        hotel.run(
            "INSERT INTO emulator_settings (`key`, `value`) \
             VALUES ('hotel.refill.daily.last', UNIX_TIMESTAMP()) \
             ON DUPLICATE KEY UPDATE `value` = VALUES(`value`);",
        );
        let house = House::new(&Settings::new(settings));
        let web = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let rcon = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = rcon.local_addr().unwrap();
        let doors = Doors {
            web,
            rcon: Some(rcon),
            window: Window::default(),
        };
        let store = Arc::new(hotel.another_store());
        let (shutdown, asked) = oneshot::channel();
        let running = tokio::spawn(async move {
            let closing = async {
                drop(asked.await);
            };
            Box::pin(run(doors, house, store, closing)).await.unwrap();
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

/// The same question, where what was over long ago (since 1000) has been for as long as when it was recorded. It would be another
/// number every day. Somebody who may not talk for five seconds has less left as soon as the clock goes on, which would be
/// none once it is rounded.
fn as_of_then(question: &str) -> String {
    let question = question.replace(
        "(expires_at - UNIX_TIMESTAMP())",
        "(expires_at - IF(expires_at = 1000, 1798500000, UNIX_TIMESTAMP()))",
    );
    let left = "mute_end_timestamp - UNIX_TIMESTAMP()";
    question.replace(
        &format!("({left})"),
        &format!("IF({left} BETWEEN 1 AND 4, 5, {left})"),
    )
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

/// An answer without what differs from one time to the next: passwords, moments and how long the hotel is open. The
/// software has a name of its own, for which that of the emulator is put.
fn plain(answer: &str) -> String {
    let mut answer = answer.replace("\\\"Octane\\\"", "\\\"Polaris\\\"");
    for (name, sign) in [
        ("password\\\":\\\"", "P"),
        ("countdown_ends_at\\\":", "T"),
        ("created_at\\\":", "T"),
        ("server_uptime_seconds\\\":", "U"),
    ] {
        let parts = answer.split(name).map(str::to_owned);
        let mut parts: Vec<String> = parts.collect();
        for part in parts.iter_mut().skip(1) {
            let rest = part.trim_start_matches(|sign: char| sign.is_ascii_alphanumeric());
            if sign != "T" || !part.starts_with('0') {
                *part = format!("{sign}{rest}");
            }
        }
        answer = parts.join(name);
    }
    answer
}

/// What the emulator was asked and answered.
fn golden(variable: &str, name: &str) -> String {
    let path = std::env::var(variable)
        .unwrap_or_else(|_| format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR")));
    std::fs::read_to_string(path).unwrap()
}

/// Whether the emulator did not lift a ban only because "Lifted: " no longer fits in front of its reason. Here it is
/// lifted, so that is not asked: what comes after goes on from a ban that is still there.
fn stays_by_accident(hotel: &Fixture, request: &str, answer: &str) -> bool {
    if !request.contains("unbanuser") || !answer.contains("no active ban") {
        return false;
    }
    let full = hotel.ask(
        "SELECT COALESCE(GROUP_CONCAT(DISTINCT user_id), '') FROM bans \
         WHERE ban_expire > UNIX_TIMESTAMP() AND CHAR_LENGTH(CONCAT('Lifted: ', ban_reason)) > 200",
    );
    let mut users = full.split(',').filter(|user| !user.is_empty());
    // A number may come as a text.
    let request = request.replace('"', "");
    users.any(|user| request.contains(&format!("user_id:{user}")))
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
            ["look", _, question] => looks.push(as_of_then(question)),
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
                if stays_by_accident(hotel, &request, &answer) {
                    continue;
                }
                let told = plain(&open.as_ref().unwrap().ask(&request).await);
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
async fn a_website_is_answered_as_the_emulator_answers_it() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = golden("OCTANE_RCON_GOLDEN", "rcon.txt");
    hotel.run("INSERT INTO emulator_texts (`key`, `value`) VALUES ('unbanned', 'Lifted')");
    let count = play(&hotel, &golden).await;
    assert!(count > 1800, "{count}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_website_gives_people_what_the_emulator_gives_them() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = golden("OCTANE_RCON_GIFTS_GOLDEN", "rcon_gifts.txt");
    for text in [
        "error.cmd_badge.already_owns",
        "error.cmd_badge.already_owned",
        "succes.cmd_badge.given",
    ] {
        hotel.run(&format!(
            "INSERT INTO emulator_texts (`key`, `value`) \
             VALUES ('commands.{text}', 'commands.{text} %user% %badge%')"
        ));
    }
    let count = play(&hotel, &golden).await;
    assert!(count > 1800, "{count}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_website_gives_people_things_as_the_emulator_does() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = golden("OCTANE_RCON_THINGS_GOLDEN", "rcon_things.txt");
    for text in [
        "error.cmd_gift.not_a_number",
        "error.cmd_gift.not_found",
        "error.cmd_gift.user_not_found",
        "succes.cmd_gift",
    ] {
        hotel.run(&format!(
            "INSERT INTO emulator_texts (`key`, `value`) \
             VALUES ('commands.{text}', 'commands.{text} %username% %itemid% %itemname%')"
        ));
    }
    let count = play(&hotel, &golden).await;
    assert!(count > 1800, "{count}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_website_gives_people_rooms_as_the_emulator_does() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = golden("OCTANE_RCON_HOMES_GOLDEN", "rcon_homes.txt");
    let count = play(&hotel, &golden).await;
    assert!(count > 400, "{count}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_website_does_what_the_staff_do_as_the_emulator_does() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = golden("OCTANE_RCON_DESK_GOLDEN", "rcon_desk.txt");
    let count = play(&hotel, &golden).await;
    assert!(count > 1500, "{count}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_website_has_events_in_rooms_as_with_the_emulator() {
    let Some(hotel) = Fixture::new() else { return };
    let golden = golden("OCTANE_RCON_EVENTS_GOLDEN", "rcon_events.txt");
    let count = play(&hotel, &golden).await;
    assert!(count > 650, "{count}");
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

#[test]
fn whoever_is_here_keeps_how_long_their_effects_last() {
    let Some(hotel) = Fixture::new() else { return };
    let give = |effect, lasts, count, is_here| {
        let owned = hotel.store.give_effects(7, (effect, lasts), count, is_here);
        let owned = owned.unwrap();
        (owned.lasts, owned.total, owned.since)
    };
    assert_eq!(give(1, 60, 2, true), (60, 2, -1));
    hotel.run("UPDATE users_effects SET activation_timestamp = 500");
    assert_eq!(give(1, 90, 1, true), (60, 3, 500));
    assert_eq!(give(1, 90, 1, false), (90, 4, 500));
    assert_eq!(give(1, 60, 100, true), (90, 100, 500));
    // One that is for good takes the place of the others, and stays.
    assert_eq!(give(1, 0, 1, true), (0, 100, 500));
    assert_eq!(give(1, 60, 1, false), (0, 100, 500));
    assert_eq!(give(2, 0, 3, true), (0, 1, -1));
}

#[test]
fn time_in_a_club_is_taken_from_what_is_left() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users_subscriptions (user_id, subscription_type, timestamp_start, duration, active) \
         VALUES (7, 'HABBO_CLUB', 1000, 500, 1), (7, 'BUILDERS_CLUB', 1000, 900, 1)",
    );
    let shorten = |club, by, now| {
        let stands = hotel.store.shorten_club(7, club, by, now).unwrap();
        stands.map(|stands| (stands.since, stands.until, stands.is_open))
    };
    assert_eq!(
        shorten(Club::Habbo, Some(100), 1200),
        Some((1000, 1400, true))
    );
    assert_eq!(
        shorten(Club::Habbo, Some(900), 1200),
        Some((1000, 1200, true))
    );
    assert_eq!(shorten(Club::Habbo, None, 1200), None);
    assert_eq!(
        shorten(Club::Builders, None, 1200),
        Some((1000, 1200, true))
    );
}
