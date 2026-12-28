//! Setting wired boxes, and what comes of it.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_game::{Definition, ItemId, Keeper};
use polaris_protocol::{PacketReader, PacketWriter};
use polaris_server::chat::Word;
use polaris_server::furniture::StoredItem;
use polaris_server::room::Standing;
use polaris_server::wired::Masks;
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const NOT_SET: u16 = 156;
const TRIGGER: u16 = 383;
const EFFECT: u16 = 1434;
const SET: u16 = 1155;
const STATES: u16 = 1453;
const PUT_DOWN: u16 = 1534;
const PICKED_UP: u16 = 2703;
const OPEN: u16 = 1830;

/// The numbers of the furniture there is.
const SAYS: i32 = 10;
const TELLS: i32 = 11;
const SPARE: i32 = 12;

/// The usual rooms. On a square of room 1 lie a box that waits for something to be said, on which
/// nobody has set what, and one that says something to whoever has set that off. User 1 has another.
fn boxes(tables: &mut Tables) {
    rooms(tables);
    for (id, behaviour) in [(1, "wf_trg_says_something"), (2, "wf_act_show_message")] {
        let mut article = sample::article(id);
        article.definition = Arc::new(Definition {
            kind: Kind::named(behaviour),
            service: polaris_game::furniture::Service::default(),
            height: 0.5,
            allows_walking: true,
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
    }
    let copies = [(SAYS, 1, 1), (TELLS, 2, 1), (SPARE, 2, 0)];
    for (id, article, room) in copies {
        let mut item = sample::stored(id, 1);
        item.article = article;
        item.place.room = room;
        (item.place.x, item.place.y) = (2, 2);
        item.place.z = f64::from(id - SAYS) * 0.5;
        tables.furniture.insert(id, item);
    }
}

/// The boxes, which are set already: whoever says "hi" is told this.
fn set_to(message: &'static str) -> impl FnOnce(&mut Tables) {
    move |tables| {
        boxes(tables);
        let mut set = |id: i32, setup: String| {
            tables.furniture.get_mut(&id).unwrap().setup = setup;
        };
        set(SAYS, "{\"key\":\"hi\"}".to_owned());
        set(TELLS, format!("{{\"message\":\"{message}\"}}"));
    }
}

/// Sends in a form for a box, once it is long enough after the last.
pub(crate) async fn set(client: &mut Client, header: u16, id: i32, numbers: &[i32], text: &str) {
    tokio::time::sleep(Duration::from_millis(210)).await;
    client
        .say(header, |body| {
            body.write_i32(id);
            body.write_i32(numbers.len().try_into().unwrap());
            for &number in numbers {
                body.write_i32(number);
            }
            body.write_string(text).unwrap();
            // No furniture, and for an effect no delay.
            body.write_i32(0);
            if header == 2281 {
                body.write_i32(0);
            }
            // No sources, variables, nor furniture of another sort.
            for _ in 0..4 {
                body.write_i32(0);
            }
        })
        .await;
}

async fn open(client: &mut Client, id: i32) {
    client.say(768, |body| body.write_i32(id)).await;
}

/// What is typed on the form a client is shown.
fn typed(form: &[u8]) -> String {
    let mut body = PacketReader::new(form);
    body.read_i32().unwrap();
    for _ in 0..2 {
        let picks = body.read_i32().unwrap();
        for _ in 0..picks {
            body.read_i32().unwrap();
        }
    }
    body.read_i32().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap().into_owned()
}

/// A copy as it is stored, once what it is set to has this in it.
async fn stored(world: &World, id: i32, what: &str) -> StoredItem {
    for _ in 0..500 {
        let stored = world.change(|tables| tables.furniture[&id].clone());
        if stored.setup.contains(what) {
            return stored;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what:?} is not written down for {id}");
}

#[tokio::test]
async fn a_box_does_what_it_is_set_to_and_still_does_when_the_room_opens_again() {
    let world = World::with(boxes).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;

    open(&mut owner, SAYS).await;
    assert_eq!(typed(&owner.until(TRIGGER).await), "");
    set(&mut owner, 1520, SAYS, &[0, 0, 0], "hi").await;
    owner.until(SET).await;
    let message = "%user% is one of %online_count%, and this is one of %room_count%";
    set(&mut owner, 2281, TELLS, &[0, 0, 0], message).await;
    owner.until(SET).await;
    stored(&world, SAYS, "\"key\":\"hi\"").await;
    stored(&world, TELLS, "one of").await;

    talk(&mut owner, "hi there").await;
    let mut lit = owner.until(STATES).await;
    assert_eq!(number(&lit), 2, "both light up");
    let told = "user-1 is one of 1, and this is one of 1";
    assert_eq!(line(&mut owner, WHISPER).await.0, told);
    assert_eq!(heard(&mut owner).await, "hi there");

    // It closes when nobody is there any more.
    owner.go_to(2).await;
    owner.go_to(1).await;
    open(&mut owner, TELLS).await;
    assert_eq!(typed(&owner.until(EFFECT).await), message);
    talk(&mut owner, "hi").await;
    lit = owner.until(STATES).await;
    assert_eq!(number(&lit), 2);
    assert_eq!(line(&mut owner, WHISPER).await.0, told);
}

#[tokio::test]
async fn a_command_sets_wired_off_though_nobody_hears_it() {
    let world = World::with(|tables| {
        set_to("have a seat")(tables);
        let says = tables.furniture.get_mut(&SAYS).unwrap();
        says.setup = "{\"key\":\"sit\"}".to_owned();
    })
    .await;
    let [_one, mut two] = together(&world).await;
    talk(&mut two, ":sit").await;
    assert_eq!(line(&mut two, WHISPER).await.0, "have a seat");
    talk(&mut two, "ah").await;
    assert_eq!(heard(&mut two).await, "ah");
}

#[tokio::test]
async fn only_those_the_owner_lets_at_the_boxes_are_shown_them() {
    let world = World::with(|tables| {
        set_to("welcome")(tables);
        let room = tables.rooms.get_mut(&1).unwrap();
        room.wired = Some(Masks {
            inspect: 1,
            modify: 2,
        });
        let with_rights = Standing {
            has_rights: true,
            ..Standing::default()
        };
        tables.standings.insert((1, 3), with_rights);
    })
    .await;
    let [_one, mut two] = together(&world).await;
    open(&mut two, SAYS).await;
    assert_eq!(typed(&two.until(TRIGGER).await), "hi", "everybody may look");
    set(&mut two, 1520, SAYS, &[0, 0, 0], "mine").await;
    assert!(!two.so_far().await.contains(&SET));

    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    set(&mut three, 1520, SAYS, &[0, 0, 0], "ours").await;
    three.until(SET).await;
    stored(&world, SAYS, "ours").await;

    // There is less in this than there should be.
    tokio::time::sleep(Duration::from_millis(210)).await;
    three.say(1520, |body| body.write_i32(SAYS)).await;
    let why = text(&mut three, NOT_SET).await;
    assert_eq!(why, "Invalid wired trigger settings");
    let after = stored(&world, SAYS, "ours").await;
    assert!(after.setup.contains("ours"));
}

#[tokio::test]
async fn a_box_that_is_taken_away_forgets_what_it_was_set_to() {
    let world = World::with(set_to("welcome")).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner
        .say(1258, |body| {
            body.write_string(&format!("{SPARE} 1 1 0")).unwrap();
        })
        .await;
    assert_eq!(number(&owner.until(PUT_DOWN).await), SPARE);
    let asked = number(&owner.until(OPEN).await);
    assert_eq!(asked, SPARE, "they are about to set it");

    tokio::time::sleep(Duration::from_millis(110)).await;
    owner
        .say(3456, |body| {
            body.write_i32(10);
            body.write_i32(SAYS);
        })
        .await;
    owner.until(PICKED_UP).await;
    assert_eq!(world.stored(SAYS, 0).await.setup, "");
    talk(&mut owner, "hi").await;
    // A box that goes off lights up before the line is heard.
    assert!(!owner.before(TALK).await.contains(&STATES));
}

#[tokio::test]
async fn boxes_say_what_the_hotel_wants_to_read() {
    let mut house = House {
        releases: "TEST".to_owned(),
        ..House::default()
    };
    house.wired.message_length = 12;
    let world = World::open(house, |tables| {
        set_to("welcome")(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
        with(tables, 2, |account| {
            account.preferences.no_wired_whispers = true;
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "hi").await;
    assert_eq!(line(&mut one, WHISPER).await.0, "welcome");

    set(&mut one, 2281, TELLS, &[0, 0, 0], "darn, and too much more").await;
    one.until(SET).await;
    stored(&world, TELLS, "bobba, and t\"").await;

    // The other one has said that they do not want to be told anything.
    two.so_far().await;
    talk(&mut two, "hi").await;
    two.until(TALK).await;
    assert!(!two.so_far().await.contains(&WHISPER));
}

#[tokio::test]
async fn clicks_reach_the_boxes() {
    let world = World::with(|tables| {
        boxes(tables);
        let click = tables.catalogue.first_mut().unwrap();
        click.definition = Arc::new(Definition {
            kind: Kind::named("wf_trg_click_furni"),
            service: polaris_game::furniture::Service::default(),
            ..(*click.definition).clone()
        });
        let trigger = tables.furniture.get_mut(&SAYS).unwrap();
        trigger.setup = format!("{{\"itemIds\":[{TELLS}],\"furniSource\":100}}");
        let effect = tables.furniture.get_mut(&TELLS).unwrap();
        effect.setup = "{\"message\":\"click\"}".to_owned();
    })
    .await;
    let [_one, mut two] = together(&world).await;
    two.say(6002, |body| {
        body.write_i32(TELLS);
        body.write_i32(0);
    })
    .await;
    assert_eq!(line(&mut two, WHISPER).await.0, "click");
}

#[tokio::test]
async fn a_client_hears_of_curves_once_it_says_that_it_understands_them() {
    const BENT: u16 = 5110;
    const MOVED: u16 = 3999;
    const LAMP: i32 = 13;
    let world = World::with(|tables| {
        boxes(tables);
        for (article, behaviour) in [
            (1, "wf_trg_click_furni"),
            (2, "wf_act_rel_mov"),
            (3, "wf_xtra_mov_curve"),
            (4, "default"),
        ] {
            let mut made = sample::article(article);
            made.definition = Arc::new(Definition {
                kind: Kind::named(behaviour),
                height: 0.5,
                ..(*made.definition).clone()
            });
            let others = &mut tables.catalogue;
            others.retain(|other| other.definition.id != article);
            tables.catalogue.push(made);
        }
        let mut lamp = sample::stored(LAMP, 1);
        lamp.article = 4;
        (lamp.place.room, lamp.place.x, lamp.place.y) = (1, 1, 1);
        tables.furniture.insert(LAMP, lamp);

        let curve = tables.furniture.get_mut(&SPARE).unwrap();
        (curve.article, curve.place.room) = (3, 1);
        curve.setup = "{\"curveType\":4,\"intensity\":50}".to_owned();
        let mut set = |id: i32, setup: String| {
            tables.furniture.get_mut(&id).unwrap().setup = setup;
        };
        set(
            SAYS,
            format!("{{\"itemIds\":[{LAMP}],\"furniSource\":100}}"),
        );
        set(
            TELLS,
            format!(
                "{{\"horizontalDirection\":1,\"horizontalDistance\":1,\"itemIds\":[{LAMP}],\"furniSource\":100}}"
            ),
        );
    })
    .await;
    let [_one, mut two] = together(&world).await;
    let click = |body: &mut PacketWriter| {
        body.write_i32(LAMP);
        body.write_i32(0);
    };
    two.say(6002, click).await;
    two.until(MOVED).await;

    two.say(10029, |body| {
        body.write_i32(1);
        body.write_i32(2);
    })
    .await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    two.say(6002, click).await;
    let bent = two.until(BENT).await;
    let mut body = PacketReader::new(&bent);
    let numbers: Vec<i32> = std::iter::from_fn(|| body.read_i32().ok()).collect();
    assert_eq!(numbers, [1, LAMP, 4, 50, 0, 0]);
    two.until(MOVED).await;
}

#[tokio::test]
async fn a_box_from_the_database_pushes_whoever_says_the_word() {
    const MOVED: u16 = 3999;
    let world = World::with(|tables| {
        set_to("")(tables);
        let push = tables.catalogue.last_mut().unwrap();
        push.definition = Arc::new(Definition {
            kind: Kind::named("wf_act_move_rotate_user"),
            ..(*push.definition).clone()
        });
        // To the right, without a turn.
        tables.furniture.get_mut(&TELLS).unwrap().setup =
            "{\"movementDirection\":2,\"rotationDirection\":-1,\"userSource\":0}".to_owned();
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, "hi").await;
    let moved = two.until(MOVED).await;
    let mut body = PacketReader::new(&moved);
    let numbers: Vec<i32> = (0..6).map(|_| body.read_i32().unwrap()).collect();
    assert_eq!(numbers, [1, 0, 0, 1, 1, 1], "one slides, from the door");
}

#[tokio::test]
async fn a_selector_finds_the_members_of_the_group_it_is_set_to() {
    let world = World::with(|tables| {
        set_to("member")(tables);
        let mut article = sample::article(3);
        article.definition = Arc::new(Definition {
            kind: Kind::named("wf_slc_users_group"),
            height: 0.5,
            ..(*article.definition).clone()
        });
        tables.catalogue.retain(|other| other.definition.id != 3);
        tables.catalogue.push(article);
        let selector = tables.furniture.get_mut(&SPARE).unwrap();
        (selector.article, selector.place.room) = (3, 1);
        tables.furniture.get_mut(&TELLS).unwrap().setup =
            "{\"message\":\"member\",\"userSource\":200}".to_owned();
        // It has been left lit, which is not how it begins.
        tables.furniture.get_mut(&SAYS).unwrap().state = "1".to_owned();
        with(tables, 2, |account| account.guilds = vec![9]);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    tokio::time::sleep(Duration::from_millis(210)).await;
    one.say(3883, |body| {
        body.write_i32(SPARE);
        body.write_i32(1);
        body.write_i32(1);
        body.write_string("9").unwrap();
        body.write_i32(0);
        // It adds what it finds, and does not leave all but that.
        body.write_bool(false);
        body.write_bool(false);
        for _ in 0..4 {
            body.write_i32(0);
        }
    })
    .await;
    one.until(SET).await;
    stored(&world, SPARE, "9").await;

    one.so_far().await;
    talk(&mut one, "hi").await;
    let lit = one.until(STATES).await;
    let mut body = PacketReader::new(&lit);
    assert_eq!(body.read_i32().unwrap(), 3);
    assert_eq!(body.read_i32().unwrap(), SAYS);
    body.read_i32().unwrap();
    assert_eq!(body.read_string().unwrap(), "1");
    assert_eq!(line(&mut two, WHISPER).await.0, "member");
    assert!(!one.so_far().await.contains(&WHISPER));
}

/// Has a box behave in another way.
fn behaves(tables: &mut Tables, id: i32, article: i32, behaviour: &str) {
    let mut other = sample::article(article);
    other.definition = Arc::new(Definition {
        kind: Kind::named(behaviour),
        height: 0.5,
        ..(*other.definition).clone()
    });
    tables.catalogue.retain(|old| old.definition.id != article);
    tables.catalogue.push(other);
    let stored = tables.furniture.get_mut(&id).unwrap();
    (stored.article, stored.place.room) = (article, 1);
}

#[tokio::test]
async fn whoever_a_box_gives_rights_has_them_for_good() {
    const RIGHTS: u16 = 780;
    const GIVEN: u16 = 2088;
    let world = World::with(|tables| {
        set_to("")(tables);
        behaves(tables, TELLS, 3, "wf_act_give_var");
        tables.furniture.get_mut(&TELLS).unwrap().setup =
            r#"{"internalVariableKey":"@has_rights","targetType":0,"overrideExisting":true}"#
                .to_owned();
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut guest = world.log_in(7).await;
    guest.go_to(1).await;
    guest.so_far().await;
    owner.so_far().await;
    assert!(!world.change(|tables| tables.standing(1, 7).has_rights));

    talk(&mut guest, "hi").await;
    assert_eq!(number(&guest.until(RIGHTS).await), 1);
    owner.until(GIVEN).await;
    assert!(world.change(|tables| tables.standing(1, 7).has_rights));
}

#[tokio::test]
async fn a_variable_is_named_given_and_still_there_when_the_room_opens_again() {
    const SUM: u16 = 1646;
    const CHANGED: u16 = 2498;
    let world = World::with(|tables| {
        set_to("")(tables);
        behaves(tables, TELLS, 3, "wf_act_give_var");
        behaves(tables, SPARE, 4, "wf_var_user");
        tables.furniture.get_mut(&TELLS).unwrap().setup =
            format!("{{\"variableItemId\":{SPARE},\"targetType\":0,\"initialValue\":7}}");
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner.say(1735, |_| {}).await;
    let empty = number(&owner.until(SUM).await);

    // A number goes with it, and it is for good.
    set(&mut owner, 2310, SPARE, &[10, 1], "points").await;
    owner.until(SET).await;
    stored(&world, SPARE, "points").await;
    owner.say(1735, |_| {}).await;
    let sum = number(&owner.until(SUM).await);
    assert_ne!(sum, empty, "there is another on the list");
    owner.say(1497, |body| body.write_i32(0)).await;
    let (mut listed, mut is_all) = (0, false);
    while !is_all {
        let list = owner.until(CHANGED).await;
        let mut body = PacketReader::new(&list);
        assert_eq!(body.read_i32().unwrap(), sum);
        is_all = body.read_bool().unwrap();
        let [gone, new, _digest] = [(); 3].map(|()| body.read_i32().unwrap());
        assert_eq!(gone, 0);
        if listed == 0 {
            assert_eq!(body.read_string().unwrap(), format!("user:{SPARE}"));
        }
        listed += new;
    }
    assert!(listed > 100, "those that are there by themselves are too");

    let held = || world.change(|tables| tables.variables.clone());
    talk(&mut owner, "hi").await;
    heard(&mut owner).await;
    let place = (1, Keeper::Somebody(1), ItemId::new(SPARE));
    let mut first = held();
    for _ in 0..500 {
        if first.contains_key(&place) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        first = held();
    }
    assert_eq!(first[&place].number, Some(7));

    // They still have it when they come back, and so do not get it again.
    owner.go_to(2).await;
    owner.go_to(1).await;
    talk(&mut owner, "hi").await;
    heard(&mut owner).await;
    owner.go_to(2).await;
    assert_eq!(held(), first);
}

#[tokio::test]
async fn a_message_has_written_into_it_what_a_box_beside_it_says() {
    const NOTICE: u16 = 1992;
    let world = World::with(|tables| {
        set_to("$(who) says $(trigger_text)")(tables);
        behaves(tables, SPARE, 3, "wf_xtra_text_output_username");
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.ask_for_room(1, "").await;
    owner.until(1840).await;
    owner.say(2300, |_| {}).await;
    let notice = owner.until(NOTICE).await;
    let kind = PacketReader::new(&notice).read_string().unwrap();
    assert_eq!(kind, "wired.error", "what is said here is read");

    // Nobody can write anything where there is no name for it.
    set(&mut owner, 1883, SPARE, &[0], "").await;
    owner.until(NOT_SET).await;
    set(&mut owner, 1883, SPARE, &[0], "who").await;
    owner.until(SET).await;
    stored(&world, SPARE, "\"placeholderName\":\"who\"").await;
    talk(&mut owner, "hi").await;
    assert_eq!(line(&mut owner, WHISPER).await.0, "user-1 says hi");

    owner.go_to(2).await;
    owner.go_to(1).await;
    talk(&mut owner, "hi").await;
    assert_eq!(line(&mut owner, WHISPER).await.0, "user-1 says hi");
}
