//! Coming in and going out.

use octane_server::account::Ban;
use octane_server::housekeeping::Maintenance;
use octane_server::{House, RunError, sample};
use octane_session::Limits;

use crate::world::{World, number};

/// The client stays away after this one, and tries again after any other.
const STAY_AWAY: Option<u16> = Some(1000);
const COME_BACK: Option<u16> = Some(1001);

/// Logged in, home room, effects, clothing, the effect worn, how new they are, permissions, open, ping, notices, achievement points, games.
const WELCOME: [u16; 22] = [
    2491, 2875, 340, 1450, 9465, 3473, 3738, 411, 4050, 2033, 3928, 3284, 9477, 1968, 793, 2833,
    1452, 325, 151, 222, 2893, 954,
];

/// The hotel is closed, and when it is likely to open.
const CLOSED_FOR_NOW: u16 = 3728;

fn house() -> House {
    House {
        releases: "TEST".to_owned(),
        ..House::default()
    }
}

#[tokio::test]
async fn a_ticket_lets_its_owner_in() {
    let world = World::with(|tables| {
        tables
            .tickets
            .insert("ticket".to_owned(), sample::account(7));
    })
    .await;
    let mut client = world.connect().await;
    client.offer("ticket").await;
    assert_eq!(client.hear(22).await, WELCOME);

    client.say(357, |_| {}).await;
    assert_eq!(number(&client.until(2725).await), 7);
    assert_eq!(client.hear(3).await, [2586, 513, 946]);
    assert_eq!(world.book(1).await, ["7 in"]);
}

#[tokio::test]
async fn whoever_asks_who_they_are_hears_which_bubbles_they_have_bought() {
    let world = World::with(|tables| {
        let mut account = sample::account(7);
        account.chat.owned_bubbles = [2000, 1028].into();
        tables.tickets.insert("ticket".to_owned(), account);
        tables
            .tickets
            .insert("another".to_owned(), sample::account(8));
    })
    .await;
    for (ticket, right) in [("ticket", vec![2, 1028, 2000]), ("another", vec![0])] {
        let mut client = world.connect().await;
        client.offer(ticket).await;
        client.hear(22).await;
        client.say(357, |_| {}).await;
        let told = client.until(946).await;
        let told = told.chunks(4).map(number).collect::<Vec<_>>();
        assert_eq!(told, right, "{ticket}");
    }
}

#[tokio::test]
async fn nobody_learns_anything_before_logging_in() {
    let world = World::with(|tables| {
        tables.rooms.insert(1, sample::room(1));
    })
    .await;
    let mut client = world.connect().await;
    client.say(357, |_| {}).await;
    client
        .say(2230, |body| {
            body.write_i32(1);
            body.write_i32(1);
            body.write_i32(0);
        })
        .await;
    client.ask_for_room(1, "").await;
    client.say(2300, |_| {}).await;
    client.walk(1, 1).await;
    assert_eq!(client.so_far().await, [0; 0]);
}

#[tokio::test]
async fn a_ticket_is_good_once() {
    let world = World::with(|tables| {
        tables
            .tickets
            .insert("ticket".to_owned(), sample::account(7));
    })
    .await;
    let mut first = world.connect().await;
    first.offer("ticket").await;
    first.until(1937).await;

    let mut second = world.connect().await;
    second.offer("ticket").await;
    assert_eq!(second.farewell().await, (vec![], STAY_AWAY));
    assert_eq!(first.so_far().await, [0; 0], "the first is still in");
}

#[tokio::test]
async fn a_client_of_another_release_is_not_let_in() {
    let world = World::with(|tables| {
        tables
            .tickets
            .insert("ticket".to_owned(), sample::account(7));
    })
    .await;
    let mut client = world.connect().await;
    client
        .say(4000, |body| body.write_string("OTHER").unwrap())
        .await;
    client.offer("ticket").await;
    assert_eq!(client.farewell().await, (vec![], STAY_AWAY));
    assert!(
        world.change(|tables| tables.tickets.contains_key("ticket")),
        "it was not even looked at"
    );
}

#[tokio::test]
async fn guessing_tickets_gets_a_visitor_blocked() {
    let house = House {
        limits: Limits {
            max_failures: 2,
            ..Limits::default()
        },
        ..house()
    };
    let world = World::open(house, |tables| {
        tables
            .tickets
            .insert("ticket".to_owned(), sample::account(7));
    })
    .await;
    for _ in 0..2 {
        let mut client = world.connect().await;
        client.offer("guess").await;
        assert_eq!(client.farewell().await, (vec![], STAY_AWAY));
    }

    let mut client = world.connect().await;
    client.offer("ticket").await;
    assert_eq!(client.farewell().await, (vec![], STAY_AWAY));
    assert!(world.change(|tables| tables.tickets.contains_key("ticket")));
}

#[tokio::test]
async fn one_visitor_gets_only_so_many_connections() {
    let house = House {
        limits: Limits {
            max_connections: 2,
            ..Limits::default()
        },
        ..house()
    };
    let world = World::open(house, |_| {}).await;
    let mut first = world.connect().await;
    let mut second = world.connect().await;
    assert_eq!(first.so_far().await, [0; 0]);
    assert_eq!(second.so_far().await, [0; 0]);
    let mut third = world.connect().await;
    assert_eq!(third.farewell().await, (vec![], STAY_AWAY));

    let mut elsewhere = world.connect_from(Some("203.0.113.8")).await;
    assert_eq!(elsewhere.so_far().await, [0; 0]);

    // One that was turned away did not count, and one that leaves makes room for another.
    first.say(2445, |_| {}).await;
    assert_eq!(first.farewell().await, (vec![], STAY_AWAY));
    let mut fourth = world.connect().await;
    assert_eq!(fourth.so_far().await, [0; 0]);
}

#[tokio::test]
async fn clients_behind_a_proxy_nobody_is_told_of_are_not_counted_as_one() {
    let house = House {
        limits: Limits {
            max_connections: 1,
            ..Limits::default()
        },
        ..house()
    };
    let world = World::open(house, |_| {}).await;
    let mut first = world.connect_from(None).await;
    let mut second = world.connect_from(None).await;
    assert_eq!(first.so_far().await, [0; 0]);
    assert_eq!(second.so_far().await, [0; 0]);
}

#[tokio::test]
async fn somebody_banned_is_told_so_and_not_let_in() {
    let world = World::with(|tables| {
        tables
            .tickets
            .insert("ticket".to_owned(), sample::account(7));
        tables.bans.insert(
            7,
            Ban {
                user: Some(7),
                reason: "enough".to_owned(),
                until: i64::MAX,
            },
        );
    })
    .await;
    let mut client = world.connect().await;
    client.offer("ticket").await;
    assert_eq!(client.farewell().await, (vec![9471], STAY_AWAY));
    assert_eq!(world.close().await.tables.lock().unwrap().book, [""; 0]);
}

#[tokio::test]
async fn a_machine_that_is_banned_is_shown_out_however_late_it_says_so() {
    let world = World::with(|tables| {
        tables.banned_machines.insert("bad".to_owned());
    })
    .await;
    let mut client = world.log_in(7).await;
    client
        .say(2490, |body| body.write_string("good").unwrap())
        .await;
    assert_eq!(client.so_far().await, [0; 0]);
    client
        .say(2490, |body| body.write_string("bad").unwrap())
        .await;
    assert_eq!(client.farewell().await, (vec![], STAY_AWAY));
    assert_eq!(
        world.book(4).await,
        ["7 in", "7 on good", "7 on bad", "7 out"]
    );
}

#[tokio::test]
async fn only_staff_get_in_while_the_hotel_is_being_worked_on() {
    let house = House {
        maintenance: Maintenance {
            is_on: true,
            ..Maintenance::default()
        },
        ..house()
    };
    let world = World::open(house, |tables| {
        tables
            .tickets
            .insert("guest".to_owned(), sample::account(7));
        let mut staff = sample::account(8);
        staff.rank.id = 5;
        tables.tickets.insert("staff".to_owned(), staff);
    })
    .await;

    let mut guest = world.connect().await;
    guest.offer("guest").await;
    assert_eq!(guest.farewell().await, (vec![CLOSED_FOR_NOW], STAY_AWAY));

    let mut staff = world.connect().await;
    staff.offer("staff").await;
    assert_eq!(staff.hear(22).await, WELCOME);
}

#[tokio::test]
async fn whoever_comes_in_again_is_only_in_once() {
    let world = World::with(|tables| {
        tables.rooms.insert(1, sample::room(1));
    })
    .await;
    let mut resident = world.log_in(1).await;
    resident.go_to(1).await;
    let mut before = world.log_in(7).await;
    before.go_to(1).await;
    resident.until(374).await;

    let mut after = world.log_in(7).await;
    assert_eq!(number(&before.until(4000).await), 2);
    assert_eq!(before.farewell().await, (vec![], STAY_AWAY));
    resident.until(2661).await;

    after.go_to(1).await;
    resident.until(374).await;
    assert_eq!(
        world.book(4).await,
        ["1 in", "7 in", "7 out", "7 in"],
        "written down in the order it happened"
    );
}

#[tokio::test]
async fn a_second_login_on_one_connection_ends_it() {
    let world = World::with(|_| {}).await;
    let mut client = world.log_in(7).await;
    client.offer("another").await;
    assert_eq!(client.farewell().await, (vec![], STAY_AWAY));
    assert_eq!(world.book(2).await, ["7 in", "7 out"]);
}

#[tokio::test]
async fn a_hotel_that_does_not_know_its_furniture_does_not_open() {
    let opened = World::with(|tables| tables.is_down = true).await;
    assert!(matches!(
        opened.outcome().await,
        Err(RunError::Knowledge(_))
    ));
}

/// The client may try again: it is not the client's fault.
#[tokio::test]
async fn a_database_that_does_not_answer_is_no_reason_to_stay_away() {
    let world = World::with(|_| {}).await;
    let mut client = world.connect().await;
    world.change(|tables| tables.is_down = true);
    client.offer("ticket").await;
    assert_eq!(client.farewell().await, (vec![], COME_BACK));

    world.change(|tables| tables.is_down = false);
    let mut tripped = world.connect().await;
    tripped.offer("trips-up-the-clerk").await;
    assert_eq!(tripped.farewell().await, (vec![], COME_BACK));
    world.log_in(7).await;
}

#[tokio::test]
async fn whoever_goes_is_written_down_as_gone() {
    let world = World::with(|_| {}).await;
    let mut polite = world.log_in(1).await;
    polite.say(2445, |_| {}).await;
    assert_eq!(polite.farewell().await, (vec![], STAY_AWAY));
    assert_eq!(world.book(2).await, ["1 in", "1 out"]);

    drop(world.log_in(2).await);
    assert_eq!(world.book(4).await[2..], ["2 in", "2 out"]);
}

#[tokio::test]
async fn a_hotel_that_closes_writes_everybody_down_and_lets_them_come_back() {
    let world = World::with(|tables| {
        tables.rooms.insert(1, sample::room(1));
    })
    .await;
    let mut in_a_room = world.log_in(1).await;
    in_a_room.go_to(1).await;
    let mut at_the_front = world.log_in(2).await;
    let mut nobody_yet = world.connect().await;
    nobody_yet.so_far().await;

    let (store, in_a_room, at_the_front, nobody_yet) = tokio::join!(
        world.close(),
        in_a_room.farewell(),
        at_the_front.farewell(),
        nobody_yet.farewell()
    );
    for (_, code) in [in_a_room, at_the_front, nobody_yet] {
        assert_eq!(code, COME_BACK);
    }
    let mut book = store.tables.lock().unwrap().book.split_off(2);
    book.sort_unstable();
    assert_eq!(book, ["1 out", "2 out"]);
}
