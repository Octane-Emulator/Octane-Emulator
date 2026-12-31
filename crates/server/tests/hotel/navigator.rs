//! Finding a room to go to.

use octane_protocol::{PacketReader, PacketWriter};
use octane_server::friend::Friend;
use octane_server::navigator::{Category, ListMode, PublicCategory, Saved, Shown};
use octane_server::room::{Access, RoomRecord, Standing};
use octane_server::{House, Settings, sample};

use crate::memory::Tables;
use crate::people::with;
use crate::world::{Client, World, number};

const RESULTS: u16 = 2690;
const SEARCHES: u16 = 3984;
const FORWARD: u16 = 160;

fn category(id: i32, min_rank: i32) -> Category {
    Category {
        id,
        min_rank,
        caption: format!("Category {id}"),
        saved_as: format!("saved_{id}"),
        max_users: 100,
        order: id,
    }
}

/// Rooms 1 to 3 of user 1, of which the last is hidden, and room 4 of user 2, in two categories.
fn some_rooms(tables: &mut Tables) {
    tables.directory.categories = vec![category(1, 1), category(2, 5)];
    for id in 1..=4 {
        let room = RoomRecord {
            category: if id == 2 { 2 } else { 1 },
            access: if id == 3 {
                Access::Invisible
            } else {
                Access::Open
            },
            ..sample::room(id)
        };
        tables.rooms.insert(id, room);
    }
    let other = tables.rooms.get_mut(&4).unwrap();
    other.owner_id = 2;
    "user-2".clone_into(&mut other.owner_name);
}

async fn look(client: &mut Client, view: &str, text: &str) -> Vec<(String, Vec<i32>)> {
    // The same may not be asked again right away.
    tokio::time::sleep(std::time::Duration::from_millis(210)).await;
    client
        .say(249, |body| {
            body.write_string(view).unwrap();
            body.write_string(text).unwrap();
        })
        .await;
    blocks(&client.until(RESULTS).await)
}

/// Which rooms there are under which heading.
fn blocks(body: &[u8]) -> Vec<(String, Vec<i32>)> {
    let mut body = PacketReader::new(body);
    body.read_string().unwrap();
    body.read_string().unwrap();
    let mut blocks = Vec::new();
    for _ in 0..body.read_i32().unwrap() {
        let code = body.read_string().unwrap().into_owned();
        body.read_string().unwrap();
        body.read_i32().unwrap();
        body.read_bool().unwrap();
        body.read_i32().unwrap();
        let count = body.read_i32().unwrap();
        blocks.push((code, (0..count).map(|_| room(&mut body)).collect()));
    }
    blocks
}

fn room(body: &mut PacketReader<'_>) -> i32 {
    let id = body.read_i32().unwrap();
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    for _ in 0..3 {
        body.read_i32().unwrap();
    }
    body.read_string().unwrap();
    for _ in 0..4 {
        body.read_i32().unwrap();
    }
    assert_eq!(body.read_i32().unwrap(), 0, "these rooms have no tags");
    assert_eq!(body.read_i32().unwrap() & 6, 0, "nor groups or events");
    id
}

fn block(code: &str, rooms: &[i32]) -> (String, Vec<i32>) {
    (code.to_owned(), rooms.to_vec())
}

#[tokio::test]
async fn opening_the_navigator_tells_all_but_the_rooms() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    client.say(2110, |_| {}).await;
    let told = [518, 3052, 3104, 1543, 3984, 3244, 1455];
    assert_eq!(client.hear(7).await, told);

    client.say(1782, |_| {}).await;
    assert_eq!(client.hear(2).await, [518, 3244]);
}

#[tokio::test]
async fn the_hotel_shows_where_people_are_and_whose_owners_are_in() {
    let world = World::with(some_rooms).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(7).await;
    one.go_to(2).await;

    // Room 3 is hidden, and the owner of room 4 is not in.
    let shown = look(&mut two, "hotel_view", "").await;
    let expected = [
        block("popular", &[2]),
        block("Category 1", &[1]),
        block("Category 2", &[2]),
    ];
    assert_eq!(shown, expected);

    let mut three = world.log_in(2).await;
    let shown = look(&mut three, "Category 1", "").await;
    assert_eq!(shown, [block("Category 1", &[1, 4])]);
}

#[tokio::test]
async fn a_text_finds_rooms_nobody_is_in() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    assert_eq!(
        look(&mut client, "hotel_view", "owner:USER-2").await,
        [block("query", &[4])]
    );
    assert_eq!(
        look(&mut client, "hotel_view", "room").await,
        [block("query", &[1, 2, 4])]
    );
    assert_eq!(look(&mut client, "hotel_view", "nothing").await, []);
}

#[tokio::test]
async fn people_find_their_own_rooms_and_those_with_friends_in_them() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.friends.push((2, 1));
        tables.favourites.push((1, 4));
        let has_rights = Standing {
            has_rights: true,
            ..Standing::default()
        };
        tables.standings.insert((4, 1), has_rights);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(4).await;

    let expected = [
        block("my", &[1, 2, 3]),
        block("favorites", &[4]),
        block("with_friends", &[4]),
        block("with_rights", &[4]),
    ];
    assert_eq!(look(&mut one, "myworld_view", "").await, expected);
}

#[tokio::test]
async fn what_staff_have_picked_is_under_its_heading_once_the_navigator_is_read_again() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    let official = [block("official-root", &[])];
    assert_eq!(look(&mut client, "official_view", "").await, official);

    let staff = |tables: &mut Tables| {
        let mut account = sample::account(1);
        let permission = "cmd_update_navigator".to_owned();
        let everywhere = octane_server::account::Grant::Held;
        account.rank.permissions.insert(permission, everywhere);
        tables.tickets.insert("a-ticket-for-1".to_owned(), account);
        tables.directory.publics.push(PublicCategory {
            id: 1,
            name: "Staff picks".to_owned(),
            mode: ListMode::List,
            order: 1,
            rooms: Vec::new(),
        });
        tables.directory.picks = vec![4];
    };
    world.change(staff);
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(1314, |body| {
        body.write_string(":update_navigator").unwrap();
        body.write_i32(0);
    })
    .await;
    // It is whispered that it has been done.
    one.until(2704).await;
    let official = [block("official-root", &[]), block("", &[4])];
    assert_eq!(look(&mut client, "official_view", "").await, official);
}

#[tokio::test]
async fn a_navigator_stays_as_somebody_leaves_it() {
    let world = World::with(some_rooms).await;
    let mut client = world.log_in(7).await;
    client
        .say(3159, |body| {
            for number in [10, -20, 300, 400] {
                body.write_i32(number);
            }
            body.write_bool(true);
            body.write_i32(0);
        })
        .await;
    client
        .say(1202, |body| {
            body.write_string("category 1").unwrap();
            body.write_i32(1);
        })
        .await;
    let fold = |body: &mut PacketWriter| {
        body.write_string("Category 1").unwrap();
    };
    client.say(1834, fold).await;
    client.say(637, fold).await;

    let book = world.book(5).await;
    let kept = [
        "7 has the navigator at 10,-20",
        "7 has saved_1 as Thumbnails, closed: false",
        "7 has saved_1 as Thumbnails, closed: true",
        "7 has saved_1 as Thumbnails, closed: false",
    ];
    assert_eq!(book[1..], kept);

    client.say(1782, |_| {}).await;
    assert_eq!(number(&client.until(518).await), 10);
}

#[tokio::test]
async fn searches_are_kept_up_to_fifty_and_forgotten_by_whose_they_are() {
    let world = World::with(|tables| {
        let mut account = sample::account(7);
        account.navigator.searches = (1..=49)
            .map(|id| Saved {
                id: -id,
                view: String::new(),
                text: String::new(),
            })
            .collect();
        tables.tickets.insert("a-ticket-for-7".to_owned(), account);
    })
    .await;
    let mut client = world.log_in(7).await;
    let keep = |body: &mut PacketWriter| {
        body.write_string(" hotel_view ").unwrap();
        body.write_string("ada").unwrap();
    };
    client.say(2226, keep).await;
    assert_eq!(number(&client.until(SEARCHES).await), 50);
    tokio::time::sleep(std::time::Duration::from_millis(1010)).await;
    client.say(2226, keep).await;
    assert_eq!(number(&client.until(SEARCHES).await), 50);
    assert_eq!(world.book(2).await, ["7 in", "7 keeps hotel_view ada"]);

    // There is no such search, and nothing is said of it.
    client.say(1954, |body| body.write_i32(12)).await;
    tokio::time::sleep(std::time::Duration::from_millis(510)).await;
    client.say(1954, |body| body.write_i32(2)).await;
    assert_eq!(number(&client.until(SEARCHES).await), 49);
    assert_eq!(world.book(3).await[2], "7 forgets 2");
}

#[tokio::test]
async fn the_hotel_sends_people_where_there_is_somebody_to_meet() {
    let settings = [("hotel.room.nooblobby".to_owned(), "3".to_owned())];
    let house = House {
        releases: "TEST".to_owned(),
        ..House::new(&Settings::new(settings.into()))
    };
    let world = World::open(house, some_rooms).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(7).await;
    let what = |what: &'static str| move |body: &mut PacketWriter| body.write_string(what).unwrap();

    two.say(1703, what("random_friending_room")).await;
    assert_eq!(two.until(1210).await, [0]);
    // The category of this one is not for them.
    one.go_to(2).await;
    two.say(1703, what("random_friending_room")).await;
    assert_eq!(two.until(1210).await, [0]);
    one.go_to(1).await;
    two.say(1703, what("random_friending_room")).await;
    assert_eq!(number(&two.until(FORWARD).await), 1);
    // Nobody is sent where they are.
    one.say(1703, what("random_friending_room")).await;
    assert_eq!(one.until(1210).await, [0]);

    two.say(1703, what("Predefined_Noob_Lobby")).await;
    assert_eq!(number(&two.until(FORWARD).await), 3);
    two.say(1703, what("home")).await;
    assert_eq!(two.until(2875).await, [0; 8]);
}

#[tokio::test]
async fn it_is_written_down_how_many_people_are_in_a_room() {
    let world = World::with(some_rooms).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(7).await;
    one.go_to(1).await;
    two.go_to(1).await;
    world.people_in(1, 2).await;
    two.say(105, |_| {}).await;
    world.people_in(1, 1).await;
    drop(one);
    world.people_in(1, 0).await;
}

#[tokio::test]
async fn how_somebody_has_a_block_is_how_they_see_it() {
    let world = World::with(|tables| {
        some_rooms(tables);
        let mut account = sample::account(1);
        let shown = Shown {
            mode: ListMode::Thumbnails,
            is_closed: true,
        };
        account.navigator.blocks.insert("my".to_owned(), shown);
        tables.tickets.insert("a-ticket-for-1".to_owned(), account);
    })
    .await;
    let mut client = world.log_in(1).await;
    client
        .say(249, |body| {
            body.write_string("my").unwrap();
            body.write_string("").unwrap();
        })
        .await;
    let body = client.until(RESULTS).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), "my");
    assert_eq!(body.read_string().unwrap(), "");
    assert_eq!(body.read_i32().unwrap(), 1);
    assert_eq!(body.read_string().unwrap(), "my");
    assert_eq!(body.read_string().unwrap(), "");
    assert_eq!(body.read_i32().unwrap(), 0);
    assert!(body.read_bool().unwrap());
    assert_eq!(body.read_i32().unwrap(), 1);
}

/// Room 3 of user 1, which is hidden, with people in it, and with room 4 among the hotel's own under a heading.
fn a_hidden_room_among_others(tables: &mut Tables) {
    some_rooms(tables);
    for id in [3, 4] {
        tables.rooms.get_mut(&id).unwrap().is_public = true;
    }
    tables.rooms.get_mut(&3).unwrap().score = 9;
    tables.directory.publics.push(PublicCategory {
        id: 1,
        name: "Ours".to_owned(),
        mode: ListMode::List,
        order: 1,
        rooms: vec![3, 4],
    });
}

#[tokio::test]
async fn a_hidden_room_is_hidden_in_a_list_by_itself_and_from_a_text_as_well() {
    let world = World::with(|tables| {
        a_hidden_room_among_others(tables);
        with(tables, 2, |staff| {
            let held = octane_server::account::Grant::Held;
            let permission = "acc_enteranyroom".to_owned();
            staff.rank.permissions.insert(permission, held);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut staff = world.log_in(2).await;
    let mut seven = world.log_in(7).await;
    one.go_to(3).await;

    for (view, text, listed) in [
        ("official-root", "", vec![4]),
        ("official_view", "room", vec![4]),
        ("official-root", "room", vec![4]),
        ("highest_score", "", vec![1, 2, 4]),
    ] {
        let of = |blocks: Vec<(String, Vec<i32>)>| -> Vec<i32> {
            blocks.into_iter().flat_map(|(_, rooms)| rooms).collect()
        };
        assert_eq!(of(look(&mut seven, view, text).await), listed, "{view}");
        assert!(
            of(look(&mut staff, view, text).await).contains(&3),
            "{view}"
        );
    }
    // What is theirs is still listed for them.
    assert_eq!(look(&mut one, "my", "").await, [block("my", &[3, 1, 2])]);
}

#[tokio::test]
async fn a_hidden_room_does_not_take_the_place_of_another() {
    let settings = [
        ("hotel.navigator.popular.amount", "1"),
        ("hotel.navigator.popular.category.maxresults", "1"),
    ];
    let settings = settings.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let house = House {
        releases: "TEST".to_owned(),
        ..House::new(&Settings::new(settings.into()))
    };
    let world = World::open(house, some_rooms).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let mut seven = world.log_in(7).await;
    let mut eight = world.log_in(8).await;
    // More people are in the hidden one.
    one.go_to(3).await;
    world.change(|tables| tables.standing(3, 7).has_rights = true);
    seven.go_to(3).await;
    two.go_to(4).await;

    let expected = [block("popular", &[4]), block("Category 1", &[4])];
    assert_eq!(look(&mut eight, "hotel_view", "").await[..2], expected);
    assert_eq!(look(&mut eight, "popular", "").await, expected[..1]);
}

#[tokio::test]
async fn older_clients_are_shown_no_hidden_rooms_and_nobody_hops_to_one() {
    let world = World::with(|tables| {
        a_hidden_room_among_others(tables);
        with(tables, 7, |account| {
            let friend = Friend::new(&sample::account(1));
            account.friends.friends.insert(friend.id, friend);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut seven = world.log_in(7).await;
    one.go_to(3).await;
    assert_eq!(listed(&mut seven, 1786, |_| {}).await, [0; 0]);
    assert_eq!(listed(&mut seven, 2266, |_| {}).await, [1, 2]);
    let liked = listed(&mut seven, 2939, |body| body.write_i32(0)).await;
    assert_eq!(liked, [1, 2, 4]);
    seven.say(1229, |body| body.write_i32(0)).await;
    // A heading and the one room under it that is not hidden.
    assert_eq!(number(&seven.until(438).await), 2);

    // Even if it is the one they would rather go to.
    seven
        .say(3736, |body| {
            body.write_i32(1);
            body.write_i32(3);
        })
        .await;
    assert_eq!(number(&seven.until(FORWARD).await), 4);
}

/// The rooms in a list for older clients.
async fn listed(
    client: &mut Client,
    header: u16,
    write: impl FnOnce(&mut PacketWriter),
) -> Vec<i32> {
    client.say(header, write).await;
    let packet = client.until(52).await;
    let mut body = PacketReader::new(&packet);
    assert_eq!(body.read_i32().unwrap(), 2);
    assert_eq!(body.read_string().unwrap(), "");
    (0..body.read_i32().unwrap())
        .map(|_| room(&mut body))
        .collect()
}

#[tokio::test]
async fn older_clients_ask_for_one_list_at_a_time() {
    let world = World::with(|tables| {
        some_rooms(tables);
        with(tables, 1, |account| {
            let friend = Friend::new(&sample::account(2));
            account.friends.friends.insert(friend.id, friend);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    assert_eq!(listed(&mut one, 2277, |_| {}).await, [3, 2, 1]);
    two.go_to(4).await;
    assert_eq!(listed(&mut one, 1786, |_| {}).await, [4]);
    assert_eq!(listed(&mut one, 2266, |_| {}).await, [4]);
    let popular = listed(&mut one, 2758, |body| {
        body.write_string("").unwrap();
        body.write_i32(0);
    })
    .await;
    // The third is hidden, though it is theirs: they have it among their own.
    assert_eq!(popular, [4, 1, 2]);
    let named = listed(&mut two, 3943, |body| {
        body.write_string("owner:USER-1").unwrap();
    })
    .await;
    // The third is hidden.
    assert_eq!(named, [2, 1]);

    one.say(314, |body| body.write_string(" 77 ").unwrap())
        .await;
    assert_eq!(number(&one.until(160).await), 77);
    one.say(1229, |body| body.write_i32(0)).await;
    one.until(438).await;
    one.say(826, |_| {}).await;
    assert!(number(&one.until(2012).await) > 0);
    tokio::join!(world.close(), one.farewell(), two.farewell());
}
