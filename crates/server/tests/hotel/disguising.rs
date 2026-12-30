//! Looking like others or like animals, being out of sight, having others do things, and copying rooms, by typing it.

use std::time::Duration;

use octane_game::Goal;
use octane_game::room::pet::Species;
use octane_game::room::profile::Gender;
use octane_protocol::PacketReader;
use octane_server::account::{Rank, Ranks};
use octane_server::clothing::Cloth;
use octane_server::sample;
use tokio::time::sleep;

use crate::memory::Tables;
use crate::people::*;
use crate::quests::{on, quest};
use crate::world::{Client, World, number};

const USER_DATA: u16 = 2725;
const LOOKS_LIKE: u16 = 2429;
const LOOKS: u16 = 3920;
const REMOVED: u16 = 2661;
const PEOPLE: u16 = 374;
const DANCE: u16 = 2233;
const NOTES: u16 = 2035;
const ALERT: u16 = 3801;
const FORWARD: u16 = 160;

const BOSS: i32 = 7;

/// The usual rooms, of which the first is that of user 1, who may type everything.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    let ranks = [1, BOSS].map(|id| Rank {
        id,
        ..Rank::default()
    });
    tables.ranks = Ranks::new(ranks, [].into());
    tables.ranks_of.insert(1, BOSS);
    with(tables, 1, |account| {
        account.rank.id = BOSS;
        for command in [
            "acc_chat_no_flood",
            "cmd_mimic",
            "cmd_faceless",
            "cmd_invisible",
            "cmd_control",
            "cmd_transform",
            "cmd_furnidata",
            "cmd_copyroom",
            "cmd_setroom_template",
            "cmd_hidewired",
        ] {
            grant(account, command);
        }
        "hd-180-1.ch-10-2".clone_into(&mut account.figure);
    });
    with(tables, 2, |account| {
        "hd-600-1.ch-20-2".clone_into(&mut account.figure);
        account.gender = Gender::Female;
    });
}

async fn typed(client: &mut Client, exchange: &[(&str, &str)]) {
    for (line, answer) in exchange {
        talk(client, line).await;
        told(client, answer).await;
    }
}

/// What the hotel tells somebody with this header, and what it says in their ear. That goes by way of their room, so
/// either may come first.
async fn both(client: &mut Client, header: u16) -> (Vec<u8>, String) {
    let (mut told, mut said) = (None, None);
    while told.is_none() || said.is_none() {
        let (kind, body) = client.next().await.unwrap();
        if kind == header {
            told = Some(body);
        } else if kind == WHISPER {
            let mut body = PacketReader::new(&body);
            body.read_i32().unwrap();
            said = Some(body.read_string().unwrap().into_owned());
        }
    }
    (told.unwrap(), said.unwrap())
}

/// What somebody hears of themselves in the bubble they talk in.
async fn own(client: &mut Client, line_typed: &str, answer: &str) {
    talk(client, line_typed).await;
    assert_eq!(line(client, WHISPER).await.0, answer);
}

#[tokio::test]
async fn somebody_comes_to_look_like_another() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.clothing.push(Cloth {
            id: 5,
            name: "coat".to_owned(),
            sets: vec![20],
        });
    })
    .await;
    let [mut one, _two] = together(&world).await;
    typed(
        &mut one,
        &[
            (":mimic", "User  could not be found!"),
            (":mimic user-1", "You cannot copy yourself!"),
            (
                ":mimic user-2",
                "The other user has clothing that you do not own yet.",
            ),
        ],
    )
    .await;
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":copy user-2").await;
    let (_, answer) = both(&mut one, USER_DATA).await;
    assert_eq!(answer, "You copied user-2 her look!");
    let looks = two.until(LOOKS).await;
    assert!(String::from_utf8_lossy(&looks).contains("hd-600-1.ch-20-2"));
    let kept = |tables: &Tables| {
        let look = tables.looks.get(&(1, 0));
        look.map(|look| (look.figure.clone(), look.gender))
    };
    let female = Some(("hd-600-1.ch-20-2".to_owned(), Gender::Female));
    world.keeps(kept, female).await;

    talk(&mut one, ":faceless").await;
    assert_eq!(text(&mut one, LOOKS_LIKE).await, "hd-99999-1.ch-20-2");
    talk(&mut one, ":face").await;
    assert_eq!(
        heard(&mut one).await,
        ":face",
        "there is no face to take off"
    );
}

#[tokio::test]
async fn somebody_goes_out_of_sight_and_comes_back() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    own(
        &mut one,
        ":invisible",
        "You are now invisible. Reload the room to reset.",
    )
    .await;
    assert_eq!(text(&mut two, REMOVED).await, "0");
    let mut three = world.log_in(3).await;
    three.ask_for_room(1, "").await;
    three.until(1840).await;
    three.say(2300, |_| {}).await;
    assert_eq!(number(&three.until(PEOPLE).await), 2);
    own(&mut one, ":hideme", "You are now visible again.").await;
    assert_eq!(number(&three.until(PEOPLE).await), 1);
}

#[tokio::test]
async fn whoever_is_out_of_sight_may_have_to_keep_quiet() {
    let mut house = World::house();
    house.chat.mutes_unseen = true;
    let world = World::open(house, |tables| {
        hotel(tables);
        tables.quests.all = vec![quest(1, "chat", Goal::Talk, 9)];
        on(tables, 1, 1, 0);
    })
    .await;
    let [mut one, _two] = together(&world).await;
    own(
        &mut one,
        ":invisible",
        "You are now invisible. Reload the room to reset.",
    )
    .await;
    own(&mut one, "boo", "While being invisible you cannot talk.").await;
    own(&mut one, ":invisible", "You are now visible again.").await;
    talk(&mut one, "boo").await;
    assert_eq!(heard(&mut one).await, "boo");
    // To hide counts as something said, but nothing does while they are out of sight.
    let said = |tables: &Tables| {
        let pursuit = tables.quests.pursuits.get(&(1, 1));
        pursuit.map_or(0, |pursuit| pursuit.progress)
    };
    world.keeps(said, 2).await;
}

#[tokio::test]
async fn somebody_goes_where_another_wants_them() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    typed(
        &mut one,
        &[
            (":control user-9", "User user-9 could not be found!"),
            (":control user-1", "You cannot control yourself *facepalm*"),
        ],
    )
    .await;
    talk(&mut one, ":control user-2").await;
    told(&mut one, "You're now controlling user-2!").await;
    one.say(2080, |body| body.write_i32(1)).await;
    assert_eq!(
        number(&two.until(DANCE).await),
        1,
        "it is user 2 who dances"
    );
    typed(&mut one, &[(":control", "user-2 is now a free man!")]).await;
    one.say(2080, |body| body.write_i32(1)).await;
    assert_eq!(number(&two.until(DANCE).await), 0);
}

#[tokio::test]
async fn somebody_becomes_an_animal() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.species = vec![Species {
            number: 3,
            name: "Terrier".to_owned(),
            ..Species::default()
        }];
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":transform").await;
    let list = one.until(NOTES).await;
    let list = String::from_utf8_lossy(&list).into_owned();
    assert!(list.contains("The following pets are available:"), "{list}");
    assert!(list.ends_with("---\rTerrier\r"), "{list}");
    talk(&mut one, ":transform terrier 2 00FF00").await;
    assert_eq!(text(&mut two, REMOVED).await, "0");
    let animal = two.until(PEOPLE).await;
    assert!(String::from_utf8_lossy(&animal).contains("3 2 00FF00 2 2 -1 0 3 -1 0"));
}

#[tokio::test]
async fn a_room_is_copied_and_kept_for_newcomers() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    talk(&mut one, ":copyroom").await;
    let (made, copied) = both(&mut one, FORWARD).await;
    let made = number(&made);
    let end = "(2 furni, 1 bots).";
    assert!(copied.starts_with("Room copied as room ") && copied.ends_with(end));
    assert_eq!(
        made,
        world.change(|tables| *tables.rooms.keys().max().unwrap())
    );

    talk(&mut one, ":setroom_template").await;
    let sure = text(&mut one, ALERT).await;
    assert!(sure.starts_with("Copy the current room"), "{sure}");
    typed(
        &mut one,
        &[(
            ":setroom_template yes",
            "Room saved as template id 12 with 3 items (1 skipped - item_id not in items_base).",
        )],
    )
    .await;
}

#[tokio::test]
async fn the_owner_hides_the_wired_of_a_room() {
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 2, |account| grant(account, "cmd_hidewired"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    own(&mut one, ":hidewired", "Wired is now hidden.").await;
    let hides = |tables: &Tables| tables.rooms[&1].hides_wired;
    world.keeps(hides, true).await;
    own(&mut one, ":hidewired", "Wired is now shown.").await;
    world.keeps(hides, false).await;
    own(
        &mut two,
        ":hidewired",
        "You don't have permission to hide wireds in this room!",
    )
    .await;
}

#[tokio::test]
async fn somebody_reads_about_furniture_instead_of_using_it() {
    let world = World::with(|tables| {
        hotel(tables);
        let mut lamp = sample::stored(40, 1);
        (lamp.place.room, lamp.place.x, lamp.place.y) = (1, 2, 1);
        tables.furniture.insert(40, lamp);
        tables.catalogue = vec![sample::article(1)];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    own(&mut one, ":furnidata", "Successfully turned furnidata on!").await;
    sleep(Duration::from_millis(120)).await;
    one.say(99, |body| {
        body.write_i32(40);
        body.write_i32(1);
    })
    .await;
    let about = text(&mut one, ALERT).await;
    let start = "Information for item: <b>box-1</b>\r\n<b>items_base table</b>\r\n- id: 1\r- sprite_id: 1001\r";
    assert!(about.starts_with(start), "{about:?}");
    let end = "- x: 2\r- y: 1\r- z: 0.00\r- Rotation: 0\r- Extradata: 0\r- State (clicked): 1\r";
    assert!(about.ends_with(end), "{about:?}");
}
