//! Furniture that shows what people put there, over a connection.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::{grant, with};
use crate::world::{Client, World};

const CHANGED: u16 = 3776;
const LOOKS: u16 = 3920;
const THEMSELVES: u16 = 2725;
const ALERT: u16 = 3801;
const OWN_LOOKS: u16 = 2429;
const WHISPER: u16 = 2704;

/// Room 1 belongs to user 1, and has one thing in it: number 6.
pub(crate) fn furnished(kind: &'static str, state: &'static str) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        (room.owner_id, room.owner_name) = (1, "user-1".to_owned());
        tables.rooms.insert(1, room);
        let mut thing = sample::article(1);
        Arc::make_mut(&mut thing.definition).kind = Kind::named(kind);
        tables.catalogue = vec![thing];
        let mut thing = sample::stored(6, 1);
        thing.article = 1;
        (thing.place.room, thing.place.x, thing.place.y) = (1, 2, 2);
        state.clone_into(&mut thing.state);
        tables.furniture.insert(6, thing);
        with(tables, 1, |account| grant(account, "acc_ads_background"));
    }
}

pub(crate) async fn inside(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.ask_for_room(1, "").await;
    client.go_to(1).await;
    client
}

async fn becomes(world: &World, state: &str) {
    world
        .wait_for(|tables| tables.furniture[&6].state == state)
        .await;
}

pub(crate) async fn use_it(client: &mut Client) {
    client
        .say(99, |body| {
            body.write_i32(6);
            body.write_i32(0);
        })
        .await;
}

async fn set(client: &mut Client, name: &str, value: &str) {
    client
        .say(3608, |body| {
            body.write_i32(6);
            body.write_i32(2);
            body.write_string(name).unwrap();
            body.write_string(value).unwrap();
        })
        .await;
}

#[tokio::test]
async fn somebody_puts_on_what_a_mannequin_wears() {
    let world = World::with(furnished("mannequin", "M:ch-1-2:Red")).await;
    let mut two = inside(&world, 2).await;
    use_it(&mut two).await;
    let body = two.until(LOOKS).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    assert_eq!(body.read_string().unwrap(), "hd-180-1.ch-1-2");
    two.until(THEMSELVES).await;
    assert_eq!(world.book(2).await, ["2 in", "2 wears hd-180-1.ch-1-2"]);
}

#[tokio::test]
async fn the_owner_of_a_mannequin_dresses_and_names_it() {
    let world = World::with(furnished("mannequin", "m:ch-1-2:Red")).await;
    let mut one = inside(&world, 1).await;
    one.say(2209, |body| body.write_i32(6)).await;
    becomes(&world, "m::Red").await;
    for (said, name) in [
        ("  My:Own ", "MyOwn"),
        ("ab", "My look"),
        ("0123456789abcdef", "My look"),
        ("été", "été"),
    ] {
        one.say(2850, |body| {
            body.write_i32(6);
            body.write_string(said).unwrap();
        })
        .await;
        becomes(&world, &format!("m::{name}")).await;
    }
}

#[tokio::test]
async fn a_picture_goes_up_that_can_be_one() {
    let world = World::with(furnished("ads_bg", "0")).await;
    let mut one = inside(&world, 1).await;
    let mut two = inside(&world, 2).await;
    set(&mut two, "imageUrl", "http://two.nl/x.png").await;
    set(&mut one, "imageUrl", "x.png").await;
    one.until(WHISPER).await;
    tokio::time::sleep(std::time::Duration::from_millis(510)).await;
    set(&mut one, "imageUrl", " https://one.nl/x.png?a=1;b=2 ").await;
    becomes(
        &world,
        "clickUrl=;offsetX=0;scale=100;offsetZ=0;offsetY=0;\
         imageUrl=http://one.nl/x.png?a=1%3Bb=2;",
    )
    .await;
    one.until(CHANGED).await;
}

#[tokio::test]
async fn whoever_may_not_put_up_pictures_hears_so() {
    let world = World::with(|tables| {
        furnished("ads_bg", "0")(tables);
        tables.rooms.get_mut(&1).unwrap().owner_id = 2;
    })
    .await;
    let mut two = inside(&world, 2).await;
    set(&mut two, "imageUrl", "http://two.nl/x.png").await;
    two.until(ALERT).await;
}

#[tokio::test]
async fn somebody_colours_what_is_behind_their_room() {
    let world = World::with(furnished("background_toner", "0")).await;
    let mut one = inside(&world, 1).await;
    use_it(&mut one).await;
    becomes(&world, "1:126:126:126").await;
    one.say(2880, |body| {
        for number in [6, 10, 20, -1] {
            body.write_i32(number);
        }
    })
    .await;
    becomes(&world, "1:10:20:255").await;
}

#[tokio::test]
async fn two_people_lock_something_with_todays_date() {
    let world = World::with(furnished("love_lock", "0")).await;
    let mut one = inside(&world, 1).await;
    one.walk(1, 1).await;
    let mut two = inside(&world, 2).await;
    two.walk(1, 2).await;
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    for client in [&mut one, &mut two] {
        use_it(client).await;
        client.until(3753).await;
    }
    for client in [&mut one, &mut two] {
        client
            .say(3775, |body| {
                body.write_i32(6);
                body.write_bool(true);
            })
            .await;
    }
    one.until(770).await;
    two.until(770).await;
    world
        .wait_for(|tables| {
            let state = &tables.furniture[&6].state;
            state.starts_with("1\tuser-1\tuser-2\t") && state.matches('-').count() >= 6
        })
        .await;
}

#[tokio::test]
async fn everybody_may_show_somebody_out_while_a_switch_is_on() {
    let world = World::with(furnished("conf_kickwars_enable", "0")).await;
    let mut one = inside(&world, 1).await;
    let mut two = inside(&world, 2).await;
    let mut three = inside(&world, 3).await;
    let kick = async |by: &mut Client| {
        by.say(1320, |body| body.write_i32(3)).await;
    };
    kick(&mut two).await;
    use_it(&mut one).await;
    // Which room it is, once more, with who may show people out in it.
    two.until(687).await;
    becomes(&world, "1").await;
    kick(&mut two).await;
    three.until(122).await;
}

#[tokio::test]
async fn what_somebody_holds_is_put_away() {
    let world = World::with(furnished("conf_handitem_block", "1")).await;
    let mut one = inside(&world, 1).await;
    let mut two = inside(&world, 2).await;
    one.say(2814, |_| {}).await;
    use_it(&mut one).await;
    two.until(5105).await;
    one.say(2814, |_| {}).await;
    two.until(1474).await;
}

/// What the client of somebody hears of how they look.
async fn sees_themselves(client: &mut Client) -> String {
    let body = client.until(OWN_LOOKS).await;
    let mut body = PacketReader::new(&body);
    let figure = body.read_string().unwrap().into_owned();
    assert_eq!(body.read_string().unwrap(), "M");
    figure
}

#[tokio::test]
async fn a_kit_is_worn_in_the_room_and_only_what_is_somebodys_own_is_kept() {
    let world = World::with(|tables| {
        furnished("football_gate", "ch-1-1;ch-2-2")(tables);
        tables.rooms.insert(2, sample::room(2));
    })
    .await;
    let mut one = inside(&world, 1).await;
    let pick = |figure: &'static str| {
        move |body: &mut polaris_protocol::PacketWriter| {
            body.write_i32(6);
            body.write_string("M").unwrap();
            body.write_string(figure).unwrap();
        }
    };
    one.say(924, pick("no figure")).await;
    // It is not to be picked again at once.
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    one.say(924, pick("ch-5-6.lg-7-8")).await;
    becomes(&world, "ch-5-6.lg-7-8;ch-2-2").await;

    one.walk(2, 2).await;
    assert_eq!(sees_themselves(&mut one).await, "hd-180-1.ch-5-6.lg-7-8");
    assert_eq!(world.book(1).await, ["1 in"]);
    one.ask_for_room(2, "").await;
    assert_eq!(sees_themselves(&mut one).await, "hd-180-1");
}

#[tokio::test]
async fn clothes_from_furniture_are_kept() {
    let world = World::with(|tables| {
        furnished("default", "")(tables);
        let towel = tables
            .catalogue
            .iter_mut()
            .find(|article| article.behaviour == "default");
        let definition = Arc::make_mut(&mut towel.unwrap().definition);
        definition.service.clothes = "hd-99-1.ca-7-62".to_owned();
        definition.allows_walking = true;
    })
    .await;
    let mut one = inside(&world, 1).await;
    one.walk(2, 2).await;
    let worn = sees_themselves(&mut one).await;
    assert!(
        worn.ends_with(".hd-99-1.ca-7-62") || worn == ".hd-99-1.ca-7-62",
        "{worn}"
    );
    let kept = format!("1 wears {worn}");
    world.wait_for(|tables| tables.book.contains(&kept)).await;
}
