//! Photos: buying them, publishing them, and entering them into the competition.

use polaris_server::camera::{Exposure, Purchase};
use polaris_server::purse::{Booking, Currency};
use polaris_server::store::Store as _;

use super::fixture::Fixture;
use super::tasks::PEOPLE;

const PIECE: &str = "
DELETE FROM items_base WHERE id = 900;
INSERT INTO items_base (id, sprite_id, item_name, interaction_type, type) VALUES (900, 900, 'photo', 'external_image', 'i');
";

fn price(amount: i32) -> Vec<Booking> {
    let reason = "economy.api.credits";
    vec![Booking::grant(7, Currency::CREDITS, -amount, reason)]
}

#[test]
fn a_photo_is_bought_and_knows_its_number() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    hotel.run(PIECE);
    let purchase = |amount| Purchase {
        user: 7,
        article: 900,
        data: r#"{"u":"%id%"}"#.to_owned(),
        price: price(amount),
    };
    assert_eq!(hotel.store.buy_photo(&purchase(101)).unwrap(), None);
    let nobodys = hotel.ask("SELECT COUNT(*) FROM items");
    assert_eq!(nobodys, "0");

    let receipt = hotel.store.buy_photo(&purchase(30)).unwrap().unwrap();
    let photo = receipt.furniture.first().unwrap();
    assert_eq!((photo.owner, photo.article), (7, 900));
    assert_eq!(photo.state, format!(r#"{{"u":"{}"}}"#, photo.id));
    assert_eq!(receipt.paid.first().map(|paid| paid.2.after), Some(70));
    let copy = hotel.store.copy(photo.id).unwrap().unwrap();
    assert_eq!(copy.state, photo.state);
    assert!(hotel.store.copy(photo.id + 1).unwrap().is_none());
    let left = hotel.ask("SELECT credits FROM users WHERE id = 7");
    assert_eq!(left, "70");
}

#[test]
fn a_photo_is_published_and_entered() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PEOPLE);
    let photo = |now| Exposure {
        user: 7,
        room: 3,
        address: "http://photos/7_9.png".to_owned(),
        now,
    };
    let poor = hotel.store.publish_photo(&photo(100), &price(101));
    assert_eq!(poor.unwrap(), None);
    let paid = hotel.store.publish_photo(&photo(100), &price(1)).unwrap();
    assert_eq!(paid.unwrap().len(), 1);
    let free = hotel.store.publish_photo(&photo(101), &[]).unwrap();
    assert_eq!(free.unwrap(), []);
    let shown = hotel.ask(
        "SELECT GROUP_CONCAT(CONCAT_WS(' ', user_id, room_id, timestamp, url) ORDER BY id) \
         FROM camera_web",
    );
    let right = "7 3 100 http://photos/7_9.png,7 3 101 http://photos/7_9.png";
    assert_eq!(shown, right);

    let enter = |now| hotel.store.enter_photo(&photo(now), 1).unwrap();
    assert!(enter(1000));
    assert!(!enter(87_399), "that is within a day");
    assert!(enter(87_400));
    let entered =
        hotel.ask("SELECT GROUP_CONCAT(submitted_at ORDER BY id) FROM camera_competition_entries");
    assert_eq!(entered, "1000,87400");
}
