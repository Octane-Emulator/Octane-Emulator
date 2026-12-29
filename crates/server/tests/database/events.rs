//! Events in rooms, in the database.

use polaris_server::event::records::EventRecords as _;
use polaris_server::event::{Hosted, Hosting, LASTS};
use polaris_server::purse::Currency;
use polaris_server::store::Store as _;

use crate::fixture::Fixture;

const NOW: i64 = 1_700_000_000;

const HOTEL: &str = "\
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 100), (2, 'two', '', 0, '', '', 100);
INSERT INTO rooms (id, owner_id, owner_name, name, model, guild_id) VALUES
    (5, 1, 'one', 'Five', 'model_a', 0), (6, 1, 'one', 'Six', 'model_a', 9),
    (7, 2, 'two', 'Seven', 'model_a', 0), (8, 2, 'two', 'Eight', 'model_a', 8),
    (9, 2, 'two', 'Nine', 'model_a', 7);
INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items) VALUES
    ('model_a', 0, 0, 2, '000000', '');
INSERT INTO room_rights (room_id, user_id) VALUES (7, 1), (6, 1);
INSERT INTO guilds_members (guild_id, user_id, level_id, member_since) VALUES
    (8, 1, 0, 1), (7, 1, 1, 1), (9, 1, 0, 1);";

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(HOTEL);
    Some(hotel)
}

fn hosting() -> Hosting {
    Hosting {
        user: 1,
        room: 5,
        title: "Party 😀".to_owned(),
        text: "It's on".to_owned(),
        category: 2,
        lasts: LASTS,
        credits: 60,
        points: 0,
        currency: Currency::CREDITS,
        badge: Some("RADZZ".to_owned()),
    }
}

const LOOK: &str = "SELECT CONCAT_WS('|', p.title, p.description, p.start_timestamp, \
     p.end_timestamp, p.category, r.promoted, u.credits, \
     (SELECT COUNT(*) FROM users_badges WHERE user_id = 1)) \
     FROM room_promotions p JOIN rooms r ON r.id = p.room_id JOIN users u ON u.id = 1";

#[test]
fn an_event_is_paid_for_and_goes_on_for_longer_the_next_time() {
    let Some(hotel) = hotel() else { return };
    let Hosted::Done {
        event,
        is_new,
        paid,
        badge,
    } = hotel.store.host(&hosting(), NOW).unwrap()
    else {
        panic!("they can pay");
    };
    assert!(is_new && badge.is_some());
    assert_eq!((event.until, paid.len()), (NOW + LASTS, 1));
    let end = NOW + LASTS;
    assert_eq!(
        hotel.ask(LOOK),
        format!("Party 😀|It's on|{NOW}|{end}|2|1|40|1")
    );

    // They cannot pay for the next: nothing changes.
    assert_eq!(hotel.store.host(&hosting(), NOW).unwrap(), Hosted::TooPoor);
    let free = Hosting {
        credits: 0,
        title: "Other".to_owned(),
        category: 1,
        ..hosting()
    };
    let longer = hotel.store.host(&free, NOW + 100).unwrap();
    assert!(matches!(
        longer,
        Hosted::Done {
            is_new: false,
            badge: None,
            ..
        }
    ));
    let end = end + LASTS;
    assert_eq!(
        hotel.ask(LOOK),
        format!("Party 😀|It's on|{NOW}|{end}|2|1|40|1")
    );

    // Once it is over there is another.
    let next = hotel.store.host(&free, end).unwrap();
    assert!(matches!(next, Hosted::Done { is_new: true, .. }));
    let (since, end) = (end, end + LASTS);
    assert_eq!(
        hotel.ask(LOOK),
        format!("Other|It's on|{since}|{end}|1|1|40|1")
    );
}

#[test]
fn an_event_is_found_with_its_room_until_it_is_over() {
    let Some(hotel) = hotel() else { return };
    let found = || hotel.store.room(5, 1, NOW).unwrap().unwrap().0.event;
    assert_eq!(found(), None);
    hotel.store.host(&hosting(), NOW).unwrap();
    let mut event = found().unwrap();
    assert_eq!((event.title.as_str(), event.category), ("Party 😀", 2));
    event.text = "y".repeat(2000);
    event.until = NOW + 5;
    hotel.store.change_event(5, &event).unwrap();
    let kept = found().unwrap();
    assert_eq!((kept.text.len(), kept.until), (1024, NOW + 5));
    hotel.store.mark_event_over(5).unwrap();
    assert_eq!(hotel.ask("SELECT promoted FROM rooms WHERE id = 5"), "0");
}

#[test]
fn an_event_can_be_in_rooms_of_their_own_with_rights_and_of_their_groups() {
    let Some(hotel) = hotel() else { return };
    let places = hotel.store.places_for_events(1).unwrap();
    let rooms: Vec<i32> = places.iter().map(|(room, _)| *room).collect();
    assert_eq!(rooms, [6, 5, 7, 8]);
    assert_eq!(places[0].1, "Six");
}
