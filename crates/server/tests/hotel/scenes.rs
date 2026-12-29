//! Views that wired shows around, windows it opens and labels, as far as the hotel has a part in them.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::Definition;
use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::chat::Word;
use polaris_server::sample;

use crate::creator::like;
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const VIEW: u16 = 848;
const SHOWN: u16 = 1271;
const ANSWERED: u16 = 3271;
const KEPT: u16 = 3596;
const FORM: u16 = 9486;
const LABELS: u16 = 2237;
const LABELS_NOW: u16 = 796;
const NOTICE_SHOWN: u16 = 1992;

const SAYS: i32 = 10;
const BOX: i32 = 11;
const WINDOW: i32 = 12;
const LABEL: i32 = 13;
/// A window that user 1 has, and that is not in the room.
const HELD: i32 = 14;

/// The usual rooms, of which the first has a stack for whoever says "hi": a box of this kind, which is set so. Beside it are
/// something with a window and a label.
fn a_stack(behaviour: &'static str, text: &'static str) -> impl FnOnce(&mut Tables) {
    move |tables| {
        rooms(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
        let kinds = [
            "wf_trg_says_something",
            behaviour,
            "wf_ui_confirmation",
            "wf_label",
        ];
        for (article, behaviour) in (1..).zip(kinds) {
            let mut made = sample::article(article);
            made.definition = Arc::new(Definition {
                kind: Kind::named(behaviour),
                height: 0.5,
                ..(*made.definition).clone()
            });
            tables
                .catalogue
                .retain(|other| other.definition.id != article);
            tables.catalogue.push(made);
        }
        let texts = [
            (SAYS, 1, r#"{"key":"hi"}"#),
            (BOX, 2, text),
            (WINDOW, 3, r#"{"title":"Sure?"}"#),
            (LABEL, 4, r#"{"text":"read me"}"#),
            (HELD, 3, r#"{"title":"Mine"}"#),
        ];
        for (id, article, text) in texts {
            let mut item = sample::stored(id, 1);
            item.article = article;
            item.place.room = i32::from(id != HELD);
            (item.place.x, item.place.y) = match id {
                SAYS | BOX => (2, 2),
                WINDOW => (1, 1),
                _ => (1, 3),
            };
            item.place.z = if id == BOX { 0.5 } else { 0.0 };
            text.clone_into(&mut item.setup);
            tables.furniture.insert(id, item);
        }
    }
}

async fn wait() {
    tokio::time::sleep(Duration::from_millis(260)).await;
}

/// What is done with somebody's view: the number of the first of it.
async fn view(client: &mut Client) -> i32 {
    let body = client.until(VIEW).await;
    let mut body = PacketReader::new(&body);
    let [room, count, code] = [(); 3].map(|()| body.read_i32().unwrap());
    assert_eq!((room, count), (1, 1));
    code
}

#[tokio::test]
async fn nobody_hears_whoever_is_shown_around_without_a_line_to_type_in() {
    let takes = r#"{"intParams":[1,0,0,200,0,1,1,0,0,0],"userSources":[0]}"#;
    let world = World::open(careful(), |tables| {
        a_stack("wf_act_cine_control_camera", takes)(tables);
        with(tables, 1, |account| grant(account, "cmd_setspeed"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "hi").await;
    assert_eq!(view(&mut one).await, 76);
    let said = line(&mut two, TALK).await.0;
    assert_eq!(said, "hi", "that was before");

    talk(&mut one, "is anybody there").await;
    whisper(&mut one, "user-2 are you").await;
    talk(&mut one, ":setspeed 3").await;
    talk(&mut two, "where are you").await;
    assert!(!two.before(TALK).await.contains(&TALK));
    // Moderators read it all the same.
    let has_line = |tables: &Tables| {
        let lines = tables.chatlog.iter();
        lines.filter(|line| line.text == "is anybody there").count()
    };
    world.keeps(has_line, 1).await;
    let speed = world.change(|tables| tables.rooms[&1].roller_speed);
    assert_ne!(speed, 3, "nor is anything done that they say");

    one.say(628, |_| {}).await;
    assert_eq!(view(&mut one).await, 70);
    talk(&mut one, "here I am").await;
    let said = line(&mut two, TALK).await.0;
    assert_eq!(said, "here I am");
}

/// Has somebody ask for their view back, and says whether they get it.
async fn skips(client: &mut Client) -> bool {
    // It is not heard more often than every half second.
    tokio::time::sleep(Duration::from_millis(520)).await;
    client.say(628, |_| {}).await;
    // The room answers this after it.
    client.say(9487, |body| body.write_i32(WINDOW)).await;
    client.before(FORM).await.contains(&VIEW)
}

#[tokio::test]
async fn whoever_tries_a_room_out_sits_a_scene_through_whatever_else_they_may() {
    // It does not let people skip it.
    let takes = r#"{"intParams":[1,0,0,200,0,1,0,0,0,0],"userSources":[0]}"#;
    let world = World::open(careful(), |tables| {
        a_stack("wf_act_cine_control_camera", takes)(tables);
        with(tables, 1, |account| grant(account, "acc_moverotate"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    like(&mut one, true).await;
    talk(&mut one, "hi").await;
    assert_eq!(view(&mut one).await, 76);
    assert!(!skips(&mut one).await);
    like(&mut one, false).await;
    assert!(skips(&mut one).await, "they set the boxes of the room");
}

/// Sends in what is to be in a window with two buttons.
async fn set_window(client: &mut Client, item: i32, title: &str) {
    set_window_to(client, item, [title, "One\nTwo", "Yes", "No"]).await;
}

async fn set_window_to(client: &mut Client, item: i32, texts: [&str; 4]) {
    wait().await;
    client
        .say(2196, |body| {
            body.write_i32(item);
            body.write_i16(2);
            body.write_string("").unwrap();
            for text in texts {
                body.write_string(text).unwrap();
            }
        })
        .await;
}

/// The title of the form that somebody is shown for a window.
async fn title(client: &mut Client, item: i32) -> String {
    wait().await;
    client.say(9487, |body| body.write_i32(item)).await;
    let body = client.until(FORM).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), item);
    assert_eq!(body.read_i16().unwrap(), 2);
    body.read_string().unwrap();
    body.read_string().unwrap().into_owned()
}

async fn answer(client: &mut Client, header: u16) -> [i32; 2] {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    [(); 2].map(|()| body.read_i32().unwrap())
}

#[tokio::test]
async fn a_window_is_kept_wherever_its_furniture_goes() {
    let world = World::open(careful(), a_stack("wf_act_open_ui", "")).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(title(&mut one, WINDOW).await, "Sure?");
    set_window(&mut one, WINDOW, "Sure now?").await;
    assert_eq!(answer(&mut one, KEPT).await, [WINDOW, 0]);
    // Whoever writes a word that is not for this hotel is told that it is gone.
    set_window(&mut one, WINDOW, "Darn sure?").await;
    let why = text(&mut one, NOTICE_SHOWN).await;
    assert_eq!(why, "content_moderation.message_blocked");
    assert_eq!(answer(&mut one, KEPT).await, [WINDOW, 0]);
    assert_eq!(title(&mut one, WINDOW).await, "bobba sure?");
    set_window(&mut one, LABEL, "Sure?").await;
    assert_eq!(answer(&mut one, KEPT).await, [LABEL, 7]);

    one.say(3456, |body| {
        body.write_i32(10);
        body.write_i32(WINDOW);
    })
    .await;
    let is_kept = |tables: &Tables| {
        let item = &tables.furniture[&WINDOW];
        (item.place.room, item.setup.contains("bobba sure?"))
    };
    world.keeps(is_kept, (0, true)).await;
    one.say(3150, |_| {}).await;
    one.until(994).await;
    for (item, y) in [(WINDOW, 1), (HELD, 3)] {
        wait().await;
        one.say(1258, |body| {
            body.write_string(&format!("{item} 3 {y} 0")).unwrap();
        })
        .await;
    }
    world.keeps(is_kept, (1, true)).await;
    assert_eq!(title(&mut one, WINDOW).await, "bobba sure?");
    assert_eq!(title(&mut one, HELD).await, "Mine");
}

#[tokio::test]
async fn nobody_holds_the_hotel_up_with_words_that_will_not_be_kept() {
    let world = World::open(careful(), |tables| {
        a_stack("wf_act_open_ui", "")(tables);
        let words = (0..5_000).map(|number| Word {
            text: format!("aaaaaaaaaaaaaaa{number}"),
            ..Word::default()
        });
        tables.words.extend(words);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    let much = "a".repeat(60_000);
    // Whoever sets boxes hears what is wrong with it, and whoever does not hears that. Clients wait for five seconds.
    set_window_to(&mut one, WINDOW, [&much; 4]).await;
    assert_eq!(answer(&mut one, KEPT).await, [WINDOW, 2]);
    set_window_to(&mut two, WINDOW, [&much; 4]).await;
    assert_eq!(answer(&mut two, KEPT).await, [WINDOW, 6]);
    two.say(2638, |body| {
        body.write_i32(LABEL);
        body.write_string(&much).unwrap();
    })
    .await;
    two.say(2281, |body| {
        body.write_i32(BOX);
        body.write_i32(0);
        body.write_string(&much[..32_000]).unwrap();
        for _ in 0..6 {
            body.write_i32(0);
        }
    })
    .await;
    assert!(!two.so_far().await.contains(&LABELS_NOW));
}

#[tokio::test]
async fn somebody_answers_a_window_that_a_box_opens() {
    let opens = r#"{"itemIds":[12],"userSource":0}"#;
    let world = World::with(a_stack("wf_act_open_ui", opens)).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "hi").await;
    let body = two.until(SHOWN).await;
    assert_eq!(PacketReader::new(&body).read_i32().unwrap(), WINDOW);
    assert!(!one.before(TALK).await.contains(&SHOWN));
    let press = async |client: &mut Client| {
        client
            .say(1372, |body| {
                body.write_i32(WINDOW);
                body.write_i32(7);
                body.write_string("secondary").unwrap();
                body.write_string("").unwrap();
            })
            .await;
        let body = client.until(ANSWERED).await;
        let mut body = PacketReader::new(&body);
        let numbers = [(); 2].map(|()| body.read_i32().unwrap());
        assert_eq!(numbers, [WINDOW, 7]);
        assert_eq!(body.read_string().unwrap(), "secondary");
        body.read_i32().unwrap()
    };
    assert_eq!(press(&mut two).await, 0);
    assert_eq!(press(&mut two).await, 1, "it is closed by then");
    // One that somebody shuts is as well.
    talk(&mut two, "hi").await;
    two.until(SHOWN).await;
    two.say(727, |body| body.write_i32(WINDOW)).await;
    assert_eq!(press(&mut two).await, 1);
}

/// The only label that somebody is told of: its text, its colour, who reads it and whether it stays open.
async fn label(client: &mut Client, header: u16) -> (String, [i32; 2], bool) {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    let [count, sort, id] = [(); 3].map(|()| body.read_i32().unwrap());
    assert_eq!((count, sort, id), (1, 0, LABEL));
    let text = body.read_string().unwrap().into_owned();
    let looks = [(); 2].map(|()| body.read_i32().unwrap());
    (text, looks, body.read_bool().unwrap())
}

#[tokio::test]
async fn what_is_written_on_a_label_is_read_by_everybody_and_kept() {
    let world = World::open(careful(), a_stack("wf_act_open_ui", "")).await;
    let [mut one, mut two] = together(&world).await;
    let green = 4_157_508;
    one.say(2638, |body| {
        body.write_i32(LABEL);
        // Nor does it help to have something in a word that nobody sees.
        body.write_string("da\u{1}rn\r\nit").unwrap();
    })
    .await;
    let first = label(&mut two, LABELS_NOW).await;
    assert_eq!(first, ("bobba\nit".to_owned(), [4_278_912, 0], false));
    wait().await;
    one.say(2970, |body| {
        body.write_i32(LABEL);
        body.write_i32(green);
        body.write_i32(0);
        body.write_bool(true);
    })
    .await;
    let then = ("bobba\nit".to_owned(), [green, 0], true);
    assert_eq!(label(&mut two, LABELS_NOW).await, then);
    let text = r#"{"text":"bobba\nit","color":4157508,"visibility":0,"alwaysOpen":true}"#;
    let kept = |tables: &Tables| tables.furniture[&LABEL].setup.clone();
    world.keeps(kept, text.to_owned()).await;

    let mut three = world.log_in(3).await;
    three.ask_for_room(1, "").await;
    three.until(1840).await;
    three.say(2300, |_| {}).await;
    assert_eq!(label(&mut three, LABELS).await, then);
}
