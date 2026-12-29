//! What a hotel does by its own small choices, over a connection.

use std::time::Duration;

use polaris_game::floor::Tells;
use polaris_protocol::PacketReader;
use polaris_server::chat::Word;
use polaris_server::command::packet::Window;
use polaris_server::habits::{SONG, Welcome};

use crate::people::{SHOUT, WHISPER, careful, grant, line, rooms, talk, text, together, with};
use crate::world::World;

const WINDOW: u16 = 3801;
const LONG_TEXTS: u16 = 2035;
const SEARCHES: u16 = 3984;
const STAFF_CHAT: u16 = 1587;
const EFFECT: u16 = 1167;
const REMOVED: u16 = 2661;
const PEOPLE: u16 = 374;
const HEIGHTS: u16 = 2753;

#[tokio::test]
async fn whoever_comes_in_is_greeted_by_name() {
    for window in [Window::Plain, Window::Scroll] {
        let mut house = World::house();
        house.habits.welcome = Some(Welcome {
            text: "Hello %user%<br/>Be nice".to_owned(),
            after: Duration::from_millis(30),
            window,
        });
        let world = World::open(house, |tables| {
            with(tables, 1, |one| one.name = "Ada".to_owned());
        })
        .await;
        let mut one = world.log_in(1).await;
        if window == Window::Plain {
            assert_eq!(text(&mut one, WINDOW).await, "Hello Ada<br/>Be nice");
        } else {
            let told = one.until(LONG_TEXTS).await;
            let mut body = PacketReader::new(&told);
            assert_eq!(body.read_i32().unwrap(), 2);
            assert_eq!(body.read_string().unwrap(), "Hello Ada");
            assert_eq!(body.read_string().unwrap(), "Be nice");
        }
    }
}

#[tokio::test]
async fn everybody_has_some_searches_to_begin_with() {
    let world = World::with(|tables| {
        with(tables, 1, |one| one.navigator.lacks_first = true);
    })
    .await;
    let mut one = world.log_in(1).await;
    let told = one.until(SEARCHES).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 3);
    assert_eq!(body.read_i32().unwrap(), 101);
    assert_eq!(body.read_string().unwrap(), "official-root");
}

#[tokio::test]
async fn an_older_hotel_tells_people_things_in_the_older_window() {
    let mut house = World::house();
    house.habits.window = Window::Scroll;
    let world = World::open(house, |tables| {
        rooms(tables);
        with(tables, 1, |one| grant(one, "cmd_coords"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":coords").await;
    let told = one.until(LONG_TEXTS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 1);
    assert!(body.read_string().unwrap().contains("Tile State"));
}

#[tokio::test]
async fn the_staff_reads_who_has_used_a_word_that_is_reported() {
    let mut house = careful();
    house.habits.tells_staff = true;
    let world = World::open(house, |tables| {
        rooms(tables);
        tables.words = vec![Word {
            text: "scam".to_owned(),
            is_reported: true,
            ..Word::default()
        }];
        with(tables, 1, |one| grant(one, "acc_staff_chat"));
        with(tables, 2, |two| two.name = "Bob".to_owned());
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "what a SCAM").await;
    let told = one.until(STAFF_CHAT).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 2);
    let text = body.read_string().unwrap();
    assert_eq!(text, "Bob triggered wordfilter using: scam");
    assert_eq!(body.read_i32().unwrap(), 0);
    assert!(body.read_i32().is_err(), "nothing about who it is");
    let _ = two;
}

#[tokio::test]
async fn whoever_says_they_are_a_pirate_sings_of_it() {
    let mut house = World::house();
    house.habits.has_eggs = true;
    house.chat.flood.asks_for_a_pause = false;
    let world = World::open(house, rooms).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "I am a PIRATE").await;
    let told = two.until(EFFECT).await;
    let mut body = PacketReader::new(&told);
    body.read_i32().unwrap();
    assert_eq!(body.read_i32().unwrap(), 161);
    assert_eq!(line(&mut two, SHOUT).await, (SONG[0].to_owned(), 29));
    // Saying it again while the song goes on does not begin another.
    talk(&mut one, "i am a pirate").await;
    assert_eq!(line(&mut two, SHOUT).await, (SONG[1].to_owned(), 29));
}

#[tokio::test]
async fn whoever_says_crickey_of_themselves_is_a_crocodile() {
    let mut house = World::house();
    house.habits.has_eggs = true;
    let world = World::open(house, rooms).await;
    let [mut one, mut two] = together(&world).await;
    for _ in 0..2 {
        one.say(2228, |body| body.write_string("Crickey!").unwrap())
            .await;
        assert_eq!(
            line(&mut one, WHISPER).await,
            ("Crickey!".to_owned(), 1),
            "also when their motto is that already"
        );
        two.until(REMOVED).await;
        let told = two.until(PEOPLE).await;
        let look = b"2 1 FFFFFF 2 2 -1 0 3 -1 0";
        assert!(told.windows(look.len()).any(|part| part == look));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
}

#[tokio::test]
async fn nobody_is_a_pirate_where_there_are_none() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "i am a pirate").await;
    assert_eq!(crate::people::heard(&mut two).await, "i am a pirate");
}

#[tokio::test]
async fn a_hotel_that_keeps_no_log_of_visits_writes_none_down() {
    let mut house = World::house();
    house.habits.logs_visits = false;
    house.tells = Tells::Floor;
    let world = World::open(house, rooms).await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    one.until(1840).await;
    one.say(2300, |_| {}).await;
    one.until(HEIGHTS).await;
    world.people_in(1, 1).await;
    world.keeps(|tables| tables.visits.len(), 0).await;
}
