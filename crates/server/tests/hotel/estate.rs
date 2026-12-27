//! Having rooms: making them, being rid of them, and liking those of others.

use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::navigator::Category;
use polaris_server::room::estate::Plan;
use polaris_server::room::{RoomGroup, Standing};
use polaris_server::{House, Settings, sample};

use crate::memory::Tables;
use crate::world::{Client, World, number};

const FRONT: u16 = 122;
const MAY_CREATE: u16 = 378;
const SCORE: u16 = 482;
const SAVED: u16 = 948;
const CREATED: u16 = 1304;
const NOTICE: u16 = 1992;
const FAVOURITE: u16 = 2524;
const HOME: u16 = 2875;
const CHANGED: u16 = 3297;
const ALERT: u16 = 3801;
const CHOOSE_CATEGORY: u16 = 3896;

/// Rooms 1 and 2 of user 1, room 3 of user 2, two categories, of which one is for staff, and a plan.
pub(crate) fn some_rooms(tables: &mut Tables) {
    for (id, min_rank) in [(1, 5), (2, 1)] {
        tables.directory.categories.push(Category {
            id,
            min_rank,
            caption: format!("Category {id}"),
            saved_as: format!("saved_{id}"),
            max_users: 100,
            order: id,
        });
    }
    tables.directory.plans.push(Plan {
        name: "model_a".to_owned(),
        is_for_club: false,
    });
    for id in 1..=3 {
        tables.rooms.insert(id, sample::room(id));
    }
    let other = tables.rooms.get_mut(&3).unwrap();
    other.owner_id = 2;
    "user-2".clone_into(&mut other.owner_name);
}

async fn wish(client: &mut Client, name: &str, category: i32) {
    client
        .say(2752, |body| {
            body.write_string(name).unwrap();
            body.write_string("a place").unwrap();
            body.write_string("model_a").unwrap();
            for number in [category, 30, 1] {
                body.write_i32(number);
            }
        })
        .await;
}

async fn ask(client: &mut Client, header: u16, number: i32) {
    client.say(header, |body| body.write_i32(number)).await;
}

fn word(body: &[u8]) -> String {
    PacketReader::new(body).read_string().unwrap().into_owned()
}

/// Somebody who comes in with a ticket there is, and which rooms they are told are their favourites.
async fn come_in(world: &World, user: i32) -> (Client, Vec<i32>) {
    let mut client = world.connect().await;
    client.offer(&format!("a-ticket-for-{user}")).await;
    let body = client.until(151).await;
    let mut body = PacketReader::new(&body);
    let (_most, count) = (body.read_i32(), body.read_i32().unwrap());
    let rooms = (0..count).map(|_| body.read_i32().unwrap()).collect();
    (client, rooms)
}

#[tokio::test]
async fn somebody_makes_a_room_and_goes_there() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    wish(&mut client, "My place", 2).await;
    let body = client.until(CREATED).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 4);
    assert_eq!(body.read_string().unwrap(), "My place");
    assert_eq!(client.so_far().await, [0; 0], "they need not choose");

    let made = world.change(|tables| tables.rooms[&4].clone());
    assert_eq!((made.owner_id, made.owner_name.as_str()), (7, "user-7"));
    assert_eq!((made.category, made.max_users, made.trade_mode), (2, 30, 1));
    client.go_to(4).await;
}

#[tokio::test]
async fn whoever_names_no_category_of_theirs_is_asked_for_one() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    wish(&mut client, "My place", 1).await;
    client.until(CREATED).await;
    assert_eq!(number(&client.until(CHOOSE_CATEGORY).await), 1);
    assert_eq!(world.change(|tables| tables.rooms[&4].category), 2);

    let classify = |category: i32, trade_mode: i32| {
        move |body: &mut polaris_protocol::PacketWriter| {
            for number in [4, category, trade_mode] {
                body.write_i32(number);
            }
        }
    };
    // Not there, and not like that.
    client.say(1265, classify(1, 0)).await;
    client.say(1265, classify(2, 3)).await;
    client.go_to(4).await;
    client.say(1265, classify(2, 0)).await;
    assert_eq!(number(&client.until(CHANGED).await), 4);
    assert_eq!(number(&client.until(SAVED).await), 4);
    assert_eq!(world.change(|tables| tables.rooms[&4].trade_mode), 0);

    let mut other = world.log_in(8).await;
    other.say(1265, classify(2, 2)).await;
    assert_eq!(other.so_far().await, [0; 0]);
    assert_eq!(world.change(|tables| tables.rooms[&4].trade_mode), 0);
}

#[tokio::test]
async fn nobody_has_more_rooms_than_they_may() {
    let settings = [("hotel.users.max.rooms".to_owned(), "2".to_owned())];
    let house = House {
        releases: "TEST".to_owned(),
        ..House::new(&Settings::new(settings.into()))
    };
    let world = World::open(house, some_rooms).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let answer = async |client: &mut Client| {
        let body = client.until(MAY_CREATE).await;
        let mut body = PacketReader::new(&body);
        (body.read_i32().unwrap(), body.read_i32().unwrap())
    };
    one.say(2128, |_| {}).await;
    assert_eq!(answer(&mut one).await, (1, 2));
    wish(&mut one, "Another", 2).await;
    assert_eq!(answer(&mut one).await, (1, 2));

    two.say(2128, |_| {}).await;
    assert_eq!(answer(&mut two).await, (0, 2));
    wish(&mut two, "Another", 2).await;
    two.until(CREATED).await;
    // Asked again right away, it is not heard.
    wish(&mut two, "One more", 2).await;
    assert_eq!(two.so_far().await, [0; 0]);
}

#[tokio::test]
async fn a_room_goes_and_everything_in_it_goes_back() {
    let settings = [("hotel.rooms.max.favorite".to_owned(), "1".to_owned())];
    let house = House {
        releases: "TEST".to_owned(),
        ..House::new(&Settings::new(settings.into()))
    };
    let world = World::open(house, |tables| {
        some_rooms(tables);
        tables.catalogue.push(sample::article(1));
        let mut note = sample::article(2);
        let mut definition = (*note.definition).clone();
        (definition.id, definition.kind) = (2, Kind::named("postit"));
        note.definition = definition.into();
        tables.catalogue.push(note);
        for (id, owner, article) in [(10, 1, 1), (11, 2, 1), (12, 1, 2)] {
            let mut item = sample::stored(id, owner);
            (item.article, item.place.room, item.place.x, item.place.y) = (article, 1, 1, 1);
            tables.furniture.insert(id, item);
        }
        tables.lodge(sample::bot(20, 1), 1, 1, 1);
        tables.shelter(sample::pet(30, 2), 1, 1, 2);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    ask(&mut two, 3817, 1).await;
    two.until(FAVOURITE).await;
    ask(&mut two, 1740, 1).await;
    two.until(HOME).await;
    two.go_to(1).await;

    ask(&mut one, 532, 1).await;
    // Whoever is in it is out, and calls another room home.
    two.until(FRONT).await;
    assert_eq!(two.until(HOME).await, [0; 8]);
    world.stored(10, 0).await;
    world.stored(11, 0).await;
    world.stored(12, 1).await;
    world.lodged(20, 0, |_| true).await;
    world.sheltered(30, 0, |_| true).await;
    assert!(world.change(|tables| !tables.rooms.contains_key(&1)));

    // Everybody has what is theirs again, and need not come back for it.
    one.say(3150, |_| {}).await;
    one.until(994).await;
    one.go_to(2).await;
    one.say(1258, |body| body.write_string("10 1 1 0").unwrap())
        .await;
    world.stored(10, 2).await;

    two.ask_for_room(1, "").await;
    two.until(FRONT).await;
    // The one favourite they may have can be another now.
    ask(&mut two, 3817, 3).await;
    assert_eq!(two.until(FAVOURITE).await, [0, 0, 0, 3, 1]);
}

#[tokio::test]
async fn a_room_goes_that_nobody_is_in() {
    let world = World::with(some_rooms).await;
    let mut one = world.log_in(1).await;
    ask(&mut one, 532, 2).await;
    let book = world.book(2).await;
    assert_eq!(book[1], "room 2 is gone");
}

#[tokio::test]
async fn whoever_is_waiting_at_the_door_of_a_room_that_goes_is_turned_back() {
    let world = World::with(|tables| {
        some_rooms(tables);
        let slow = Duration::from_millis(300);
        tables.slow_to_furnish.insert(1, slow);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    two.ask_for_room(1, "").await;
    two.until(1840).await;
    two.say(2300, |_| {}).await;
    two.so_far().await;
    ask(&mut one, 532, 1).await;
    two.until(FRONT).await;
    world.book(3).await;
    assert!(world.change(|tables| !tables.rooms.contains_key(&1)));
    assert!(world.change(|tables| tables.visits.is_empty()));
}

#[tokio::test]
async fn some_rooms_stay_and_their_owner_is_told_why() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.rooms.get_mut(&2).unwrap().group = Some(RoomGroup {
            id: 5,
            name: "The lab".to_owned(),
            badge: String::new(),
            members_decorate: false,
        });
        let mut locked = sample::account(2);
        locked.is_safety_locked = true;
        tables.tickets.insert("a-ticket-for-2".to_owned(), locked);
        let mut one = sample::account(1);
        one.home_room = 1;
        tables.tickets.insert("a-ticket-for-1".to_owned(), one);
        let name = "generic.room.delete.group".to_owned();
        tables.texts.insert(name, "It is of a group!".to_owned());
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let pause = || tokio::time::sleep(Duration::from_millis(510));
    ask(&mut one, 532, 1).await;
    let home = "This is your home room and cannot be deleted. Choose another home room first.";
    assert_eq!(word(&one.until(ALERT).await), home);
    pause().await;
    ask(&mut one, 532, 2).await;
    assert_eq!(word(&one.until(ALERT).await), "It is of a group!");
    pause().await;
    // Nor is one that is somebody else's.
    ask(&mut one, 532, 3).await;
    assert_eq!(one.so_far().await, [0; 0]);

    ask(&mut two, 532, 3).await;
    let locked = "Your account has a safety lock. Unlock it before you delete a room.";
    assert_eq!(word(&two.until(ALERT).await), locked);
    assert_eq!(world.change(|tables| tables.rooms.len()), 3);
}

#[tokio::test]
async fn favourites_come_and_go_as_long_as_there_are_not_too_many() {
    let settings = [("hotel.rooms.max.favorite".to_owned(), "2".to_owned())];
    let house = House {
        releases: "TEST".to_owned(),
        ..House::new(&Settings::new(settings.into()))
    };
    let world = World::open(house, |tables| {
        some_rooms(tables);
        let mut account = sample::account(7);
        account.favourites = vec![1, 99];
        tables.tickets.insert("a-ticket-for-7".to_owned(), account);
        tables.favourites = vec![(7, 1), (7, 99)];
    })
    .await;
    let (mut client, rooms) = come_in(&world, 7).await;
    assert_eq!(rooms, [1, 99]);
    let told = async |client: &mut Client| {
        let body = client.until(FAVOURITE).await;
        let mut body = PacketReader::new(&body);
        (body.read_i32().unwrap(), body.read_bool().unwrap())
    };

    // There is no room for another, and one that is gone can only be let go of.
    ask(&mut client, 3817, 2).await;
    ask(&mut client, 3817, 99).await;
    // Both were looked up once a room that was asked about after them is.
    client
        .say(2230, |body| {
            for number in [2, 0, 0] {
                body.write_i32(number);
            }
        })
        .await;
    client.until(687).await;
    ask(&mut client, 309, 0).await;
    ask(&mut client, 309, 99).await;
    assert_eq!(told(&mut client).await, (99, false));
    ask(&mut client, 3817, 2).await;
    assert_eq!(told(&mut client).await, (2, true));
    ask(&mut client, 3817, 1).await;
    assert_eq!(told(&mut client).await, (1, false));
    ask(&mut client, 309, 50).await;
    assert_eq!(told(&mut client).await, (50, false));
    // What is asked about them afterwards is only answered once all of it is written down.
    client.say(2128, |_| {}).await;
    client.until(MAY_CREATE).await;
    assert_eq!(world.change(|tables| tables.favourites.clone()), [(7, 2)]);
}

#[tokio::test]
async fn anything_can_be_called_home() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    ask(&mut client, 1740, 0).await;
    ask(&mut client, 1740, 99).await;
    assert_eq!(client.until(HOME).await, [0, 0, 0, 99, 0, 0, 0, 0]);
    ask(&mut client, 1740, 99).await;
    assert_eq!(client.so_far().await, [0; 0]);
    assert_eq!(world.change(|tables| tables.homes[&7]), 99);
}

#[tokio::test]
async fn a_room_is_liked_once_and_not_by_its_owner() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.rooms.get_mut(&1).unwrap().score = 5;
        let voted = Standing {
            has_voted: true,
            ..Standing::default()
        };
        tables.standings.insert((1, 8), voted);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(7).await;
    let mut three = world.log_in(8).await;
    ask(&mut two, 3582, 1).await;
    for client in [&mut one, &mut two, &mut three] {
        client.go_to(1).await;
    }
    for client in [&mut one, &mut two, &mut three] {
        client.so_far().await;
    }
    for client in [&mut one, &mut three] {
        ask(client, 3582, 1).await;
        assert_eq!(client.so_far().await, [0; 0]);
    }
    ask(&mut two, 3582, 2).await;
    assert_eq!(two.so_far().await, [0; 0]);
    ask(&mut two, 3582, 1).await;
    for client in [&mut one, &mut two, &mut three] {
        assert_eq!(client.until(SCORE).await, [0, 0, 0, 6, 0]);
    }
    ask(&mut two, 3582, 1).await;
    assert_eq!(two.so_far().await, [0; 0]);
    assert_eq!(world.change(|tables| tables.likes.clone()), [(7, 1)]);

    // Whoever comes in now hears of it, and those who have liked it cannot again.
    two.go_to(2).await;
    two.ask_for_room(1, "").await;
    assert_eq!(two.until(SCORE).await, [0, 0, 0, 6, 0]);
    let mut four = world.log_in(9).await;
    four.ask_for_room(1, "").await;
    assert_eq!(four.until(SCORE).await, [0, 0, 0, 6, 1]);
}

#[tokio::test]
async fn a_room_is_not_made_by_a_name_the_hotel_does_not_want_to_read() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.words.push(polaris_server::chat::Word {
            text: "rude".to_owned(),
            replacement: "nice".to_owned(),
            ..polaris_server::chat::Word::default()
        });
    })
    .await;
    let mut client = world.log_in(7).await;
    wish(&mut client, "A rude room", 2).await;
    let told = word(&client.until(NOTICE).await);
    assert_eq!(told, "room.create.unacceptable_name");
    assert_eq!(world.change(|tables| tables.rooms.len()), 3);
}
