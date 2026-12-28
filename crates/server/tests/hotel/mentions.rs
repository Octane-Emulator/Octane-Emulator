//! Naming people in what is said, over a connection.

use polaris_protocol::PacketReader;

use crate::people::*;
use crate::world::{Client, World, number};

const NAMED: u16 = 4801;
const LIST: u16 = 4802;
const FURTHER: u16 = 4803;

/// Who is named, by the text, and whether it was one of many.
async fn named(client: &mut Client) -> (i32, String, i32) {
    let packet = client.until(NAMED).await;
    let mut body = PacketReader::new(&packet);
    let id = body.read_i32().unwrap();
    assert_eq!(body.read_i32().unwrap(), 1);
    assert_eq!(body.read_string().unwrap(), "user-1");
    body.read_string().unwrap();
    assert_eq!(body.read_i32().unwrap(), 1);
    body.read_string().unwrap();
    let text = body.read_string().unwrap().into_owned();
    (id, text, body.read_i32().unwrap())
}

#[tokio::test]
async fn whoever_is_named_hears_of_it_and_finds_it_later() {
    let mut house = World::house();
    house.mentions.pause = 0;
    let world = World::open(house, |tables| {
        rooms(tables);
        tables.absent.push((9, "gone".to_owned()));
        for user in 1..=2 {
            with(tables, user, |account| account.rank.permissions.clear());
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    talk(&mut one, "hey @USER-2!, and @gone").await;
    let (first, text, kind) = named(&mut two).await;
    assert_eq!((text.as_str(), kind), ("hey @USER-2!, and @gone", 0));
    talk(&mut one, "@room listen").await;
    assert_eq!(named(&mut two).await.2, 1);
    // A second one so soon to more than one tells nobody, and neither does everybody without a permission.
    talk(&mut one, "@room again").await;
    talk(&mut one, "@all of you").await;
    assert_eq!(
        line(&mut one, WHISPER).await.0,
        "You are not allowed to mention everyone or all your friends."
    );
    whisper(&mut one, "user-2 @user-2").await;

    two.say(4803, |_| {}).await;
    assert_eq!(number(&two.until(LIST).await), 2);
    // So soon it is not shown again.
    two.say(4803, |_| {}).await;
    for (header, numbers) in [
        (4804, [1, first]),
        (4805, [first + 2, 0]),
        (4806, [first + 2, 0]),
    ] {
        two.say(header, |body| {
            for number in &numbers[..if header == 4804 { 2 } else { 1 }] {
                body.write_i32(*number);
            }
        })
        .await;
    }
    assert_eq!(number(&two.until(FURTHER).await), 1);
    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());
    let tables = store.tables.lock().unwrap();
    let kept: Vec<_> = tables
        .mentions
        .iter()
        .map(|(user, mention)| (*user, mention.id, mention.is_read))
        .collect();
    assert_eq!(kept, [(2, first, true), (9, first + 1, false)]);
}

#[tokio::test]
async fn somebody_may_not_want_to_hear_of_it() {
    let mut house = World::house();
    house.mentions.pause = 0;
    house.mentions.crowd_pause = 0;
    let world = World::open(house, |tables| {
        rooms(tables);
        with(tables, 2, |two| {
            grant(two, "cmd_disablementions");
            grant(two, "cmd_disablemassmentions");
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, ":disablemassmentions").await;
    assert!(
        line(&mut two, WHISPER)
            .await
            .0
            .starts_with("Broadcast mentions")
    );
    talk(&mut one, "@room").await;
    talk(&mut one, "@user-2").await;
    assert_eq!(named(&mut two).await.1, "@user-2");
    talk(&mut two, ":togglementions").await;
    assert!(line(&mut two, WHISPER).await.0.contains("DISABLED for you"));
    talk(&mut one, "@user-2 again").await;
    assert_eq!(heard(&mut two).await, "@user-2 again");
    let book = world.book(2).await;
    assert!(
        book.contains(&"2 hears names: false, crowds: false".to_owned()),
        "{book:?}"
    );
}
