//! Polls, and what people answer. Beside what the emulator's own classes left in the same database.

use std::fmt::Write as _;

use polaris_protocol::{Header, Packet, PacketWriter};
use polaris_server::poll::{Earned, Polls, packet};
use polaris_server::session::{PollRequest, Request};
use polaris_server::shop::notice;
use polaris_server::store::Store as _;

use super::Fixture;

const ROOM: &str = r"
INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) VALUES (900, 'own', 0, 0, 2, '00');
INSERT INTO rooms (id, owner_id, owner_name, name, model, override_model) VALUES (900, 1, 'one', 'polls', 'own', '1');
";

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn hexes(packets: &[Packet]) -> String {
    if packets.is_empty() {
        return "-".to_owned();
    }
    let all: Vec<String> = packets.iter().map(|packet| hex(packet.frame())).collect();
    all.join(",")
}

/// What a client sends, in numbers and texts.
fn request(header: u16, parts: &str) -> PollRequest {
    let mut body = PacketWriter::new(Header::new(header));
    for part in parts.split(',') {
        match part.parse() {
            Ok(number) => body.write_i32(number),
            Err(_) => body.write_string(&text(part)).unwrap(),
        }
    }
    let packet = Packet::seal(body).unwrap();
    // Its length and its header come before the rest.
    match Request::read(Header::new(header), &packet.frame()[6..]) {
        Ok(Some(Request::Poll(request))) => request,
        other => panic!("{other:?}"),
    }
}

/// Does what somebody asks in a room with this poll, as the hotel does.
fn done(hotel: &Fixture, polls: &Polls, user: i32, here: i32, request: PollRequest) -> String {
    let find = |poll: i32| polls.get(poll).filter(|_| poll == here);
    match request {
        PollRequest::Read(poll) => {
            let packet = find(poll).map_or_else(packet::refused, packet::contents);
            hexes(&[packet.unwrap()])
        }
        PollRequest::Decline(poll) => {
            if find(poll).is_some() {
                hotel.store.decline_poll(user, poll).unwrap();
            }
            "-".to_owned()
        }
        PollRequest::Answer(Some(reply)) if !reply.is_vote() => {
            let poll = find(reply.poll).filter(|poll| poll.asks(reply.question));
            let Some(poll) = poll else {
                return "-".to_owned();
            };
            let finish = poll.prize_after(reply.question);
            let earned = hotel.store.answer_poll(user, &reply, finish.as_ref());
            match earned.unwrap() {
                None => "-".to_owned(),
                Some(Earned::Before) => hexes(&[packet::earned(false).unwrap()]),
                Some(Earned::Badge(badge)) => hexes(&[
                    notice::badge(&badge).unwrap(),
                    packet::earned(true).unwrap(),
                ]),
            }
        }
        PollRequest::Answer(_) => "-".to_owned(),
    }
}

#[test]
#[ignore = "polls.txt is made, and is still to be put into tests/golden by hand"]
fn polls_are_asked_and_answered_as_in_the_emulator() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_POLLS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/polls.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    hotel.run(ROOM);
    let (mut polls, mut user, mut compared) = (None, 0, 0);
    for whole in golden.lines().filter(|line| !line.starts_with('#')) {
        let line: Vec<&str> = whole.split('\t').collect();
        let number = |at: usize| line[at].parse::<i32>().unwrap();
        let answer = match line[0] {
            "hotel" => {
                polls = None;
                continue;
            }
            "sql" => {
                hotel.run(line[1]);
                continue;
            }
            "contents" | "offer" => {
                let polls = polls.get_or_insert_with(|| hotel.store.polls().unwrap());
                let write = if line[0] == "offer" {
                    packet::offer
                } else {
                    packet::contents
                };
                let poll = polls.get(number(1));
                poll.map_or_else(|| "-".to_owned(), |poll| hexes(&[write(poll).unwrap()]))
            }
            "answer" | "decline" | "read" => {
                let header = match line[0] {
                    "answer" => 3505,
                    "decline" => 1773,
                    _ => 109,
                };
                user = number(1);
                let request = request(header, line[3]);
                done(&hotel, polls.as_ref().unwrap(), user, number(2), request)
            }
            "answers" => {
                let rows = format!(
                    "SELECT COALESCE(GROUP_CONCAT(CONCAT_WS('|', poll_id, user_id, question_id, answer) \
                     ORDER BY poll_id, question_id SEPARATOR ';'), '') FROM polls_answers WHERE user_id = {user}"
                );
                format!(".{}", hex(hotel.ask(&rows).as_bytes()))
            }
            "badges" => {
                let rows = format!(
                    "SELECT COALESCE(GROUP_CONCAT(CONCAT_WS('|', id, slot_id, badge_code) \
                     ORDER BY id SEPARATOR ';'), '') FROM users_badges WHERE user_id = {user}"
                );
                format!(".{}", hex(hotel.ask(&rows).as_bytes()))
            }
            "done" => {
                hotel.store.set_poll(900, number(2)).unwrap();
                let (room, standing) = hotel.store.room(900, user, 0).unwrap().unwrap();
                assert_eq!(room.poll, number(2));
                u8::from(standing.has_answered).to_string()
            }
            _ => continue,
        };
        assert_eq!(answer, *line.last().unwrap(), "{whole}");
        compared += 1;
    }
    assert_eq!(compared, 12_210);
}

#[test]
fn a_question_that_cannot_be_read_is_left_out() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO polls (id, title, thanks_message) VALUES (70, 'Seventy', 'Thanks'); \
         INSERT INTO polls_questions (id, poll_id, `order`, question, type, options) VALUES \
             (700, 70, 1, 'Which?', 1, 'one'), (701, 70, 2, 'Why?', 3, '')",
    );
    let polls = hotel.store.polls().unwrap();
    let poll = polls.get(70).unwrap();
    assert!(poll.asks(701) && !poll.asks(700));
}

#[test]
fn whoever_has_answered_or_declined_is_not_asked_again() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(ROOM);
    hotel.store.set_poll(900, 70).unwrap();
    let has_answered = |user| {
        let (_, standing) = hotel.store.room(900, user, 0).unwrap().unwrap();
        standing.has_answered
    };
    let PollRequest::Answer(Some(reply)) = request(3505, "70,701,1,.61") else {
        panic!("it is an answer");
    };
    assert_eq!(hotel.store.answer_poll(77, &reply, None).unwrap(), None);
    for _ in 0..2 {
        hotel.store.decline_poll(78, 70).unwrap();
    }
    hotel.store.decline_poll(79, 71).unwrap();
    assert_eq!([77, 78, 79].map(has_answered), [true, true, false]);
}
