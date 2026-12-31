//! Polls that people are asked in a room, and what a whole room says yes or no to.

use std::time::Duration;

use octane_protocol::PacketReader;
use octane_server::poll::{Poll, Question, StoredQuestion};

use crate::memory::Tables;
use crate::people::{grant, rooms, talk, together, told, with};
use crate::world::{Client, World, number};

const OFFER: u16 = 3785;
const CONTENTS: u16 = 2997;
const REFUSED: u16 = 662;
const BADGE: u16 = 2493;
const EARNED: u16 = 178;
const QUIZ: u16 = 2665;
const VOTE: u16 = 2589;
const VOTES: u16 = 1066;
const PADS: u16 = 9405;

/// Room 1 asks poll 5, with questions 50 and 51, and has a badge for it. User 1 may type everything about polls.
fn polled(tables: &mut Tables) {
    rooms(tables);
    tables.rooms.get_mut(&1).unwrap().poll = 5;
    let poll = |id, badge: &str| {
        Poll::new(
            id,
            format!("Poll {id}"),
            "Thanks".to_owned(),
            badge.to_owned(),
        )
    };
    tables.polls = vec![poll(5, "POLL"), poll(6, "")];
    let question = |id| StoredQuestion {
        poll: 5,
        question: Question {
            id,
            place: id,
            kind: 3,
            text: "Why?".to_owned(),
            ..Question::default()
        },
        ..StoredQuestion::default()
    };
    tables.poll_questions = vec![question(50), question(51)];
    with(tables, 1, |account| {
        for permission in ["cmd_set_poll", "cmd_update_polls", "cmd_word_quiz"] {
            grant(account, permission);
        }
    });
}

async fn ask(client: &mut Client, header: u16, poll: i32) {
    client.say(header, |body| body.write_i32(poll)).await;
}

async fn answer(client: &mut Client, poll: i32, question: i32, parts: &[&str]) {
    tokio::time::sleep(Duration::from_millis(260)).await;
    client
        .say(3505, |body| {
            for number in [poll, question, parts.len().try_into().unwrap()] {
                body.write_i32(number);
            }
            for part in parts {
                body.write_string(part).unwrap();
            }
        })
        .await;
}

/// What is asked, and for how long yet.
async fn quiz(client: &mut Client) -> (String, i32) {
    let told = client.until(QUIZ).await;
    let mut body = PacketReader::new(&told);
    let question = body.read_string().unwrap().into_owned();
    let numbers = [(); 3].map(|()| body.read_i32().unwrap());
    (question, numbers[2])
}

/// How many said no and yes.
fn votes(told: &[u8]) -> [i32; 2] {
    let mut end = PacketReader::new(&told[told.len() - 14..]);
    [(); 2].map(|()| {
        end.read_string().unwrap();
        end.read_i32().unwrap()
    })
}

#[tokio::test]
async fn somebody_takes_part_in_a_poll_and_earns_a_badge() {
    let world = World::with(polled).await;
    let mut client = world.log_in(2).await;
    client.go_to(1).await;
    assert_eq!(number(&client.until(OFFER).await), 5);
    ask(&mut client, 109, 5).await;
    let contents = client.until(CONTENTS).await;
    assert_eq!(number(&contents), 5);

    // The last question alone is not enough, and one of another poll is none.
    answer(&mut client, 5, 51, &["because"]).await;
    answer(&mut client, 5, 60, &["because"]).await;
    answer(&mut client, 6, 51, &["because"]).await;
    answer(&mut client, 5, 50, &["a", "b"]).await;
    answer(&mut client, 5, 51, &["so"]).await;
    client.until(BADGE).await;
    assert_eq!(number(&client.until(EARNED).await), 7);
    answer(&mut client, 5, 51, &["still"]).await;
    assert_eq!(number(&client.until(EARNED).await), 1);
    world.change(|tables| {
        let answers: Vec<_> = tables.poll_answers.iter().collect();
        let right = [
            (&(5, 2, 50), &"a:b".to_owned()),
            (&(5, 2, 51), &"still".to_owned()),
        ];
        assert_eq!(answers, right);
    });

    client.go_to(2).await;
    client.go_to(1).await;
    assert!(!client.before(PADS).await.contains(&OFFER));
}

#[tokio::test]
async fn a_poll_is_only_read_where_it_is_asked_and_can_be_declined() {
    let world = World::with(polled).await;
    let mut client = world.log_in(2).await;
    ask(&mut client, 109, 5).await;
    client.until(REFUSED).await;
    client.go_to(1).await;
    client.until(OFFER).await;
    ask(&mut client, 1773, 6).await;
    tokio::time::sleep(Duration::from_millis(1010)).await;
    ask(&mut client, 109, 6).await;
    client.until(REFUSED).await;
    ask(&mut client, 1773, 5).await;
    let declined = |tables: &Tables| tables.poll_answers.keys().eq([&(5, 2, 0)]);
    world.wait_for(declined).await;
    client.go_to(2).await;
    client.go_to(1).await;
    assert!(!client.before(PADS).await.contains(&OFFER));
}

#[tokio::test]
async fn the_staff_says_which_poll_a_room_asks() {
    let world = World::with(polled).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    for (typed, answer) in [
        (
            ":setpoll",
            "Missing poll id. Use 0 to remove the poll from this room.",
        ),
        (
            ":setpoll -1",
            "Please specify a valid number. Use 0 to remove the poll.",
        ),
        (":setpoll 7", "Poll 7 not found!"),
        (":set_poll 6", "Room poll has been updated!"),
    ] {
        talk(&mut client, typed).await;
        told(&mut client, answer).await;
    }
    world.wait_for(|tables| tables.rooms[&1].poll == 6).await;
    let mut other = world.log_in(2).await;
    other.go_to(1).await;
    assert_eq!(number(&other.until(OFFER).await), 6);

    world.change(|tables| tables.polls.clear());
    talk(&mut client, ":update_polls").await;
    told(&mut client, "Room polls have been reloaded!").await;
    ask(&mut other, 109, 6).await;
    other.until(REFUSED).await;
}

#[tokio::test]
async fn a_room_asks_no_poll_any_more() {
    let world = World::with(polled).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    talk(&mut client, ":setpoll 0").await;
    told(&mut client, "Room poll has been updated!").await;
    world.wait_for(|tables| tables.rooms[&1].poll == 0).await;
    let mut other = world.log_in(2).await;
    other.go_to(1).await;
    assert!(!other.so_far().await.contains(&OFFER));
}

#[tokio::test]
async fn a_whole_room_says_yes_or_no() {
    let world = World::with(polled).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":quiz").await;
    told(&mut one, ":wordquiz <question>").await;
    // A number alone is for how long, and asks nothing.
    talk(&mut one, ":quiz 30").await;
    told(&mut one, ":wordquiz <question>").await;
    talk(&mut one, ":quiz Do you like it? 4").await;
    for client in [&mut one, &mut two] {
        assert_eq!(quiz(client).await, (" Do you like it?".to_owned(), 5000));
    }
    // Nobody is asked two things at once.
    talk(&mut one, ":quiz And this?").await;
    answer(&mut two, 0, -1, &["maybe"]).await;
    answer(&mut two, 0, -1, &["1"]).await;
    answer(&mut two, 0, -1, &["0"]).await;
    answer(&mut one, 0, 0, &[":0"]).await;
    let told = two.until(VOTE).await;
    assert_eq!((number(&told), votes(&told)), (2, [0, 1]));
    let told = two.until(VOTE).await;
    assert_eq!((number(&told), votes(&told)), (1, [1, 1]));

    // Whoever comes in is asked as well, and sees how it stands if they have voted.
    two.go_to(2).await;
    two.go_to(1).await;
    let (question, left) = quiz(&mut two).await;
    assert_eq!(question, " Do you like it?");
    assert!((1000..5000).contains(&left), "{left}");
    assert_eq!(votes(&two.until(VOTES).await), [1, 1]);
    assert_eq!(votes(&two.until(VOTES).await), [1, 1], "it is over");
    talk(&mut one, ":wordquiz Again?").await;
    assert_eq!(quiz(&mut two).await, (" Again?".to_owned(), 60_000));
}
