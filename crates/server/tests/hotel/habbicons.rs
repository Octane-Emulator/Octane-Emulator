//! Habbicons over a connection: owning them, showing them, and everywhere else they come from and go to.

use std::time::Duration;

use polaris_game::Goal;
use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::chat::OnFlood;
use polaris_server::friend::FriendCare;
use polaris_server::habbicon::{Collection, Found, Icon, Price, Standing};
use polaris_server::purse::{Currency, Purse};
use polaris_server::shop::{Deal, StoredEdition, StoredOffer};
use polaris_server::track::{Prize, Track};
use serde_json::json;

use crate::buying::{buy, quick, shop};
use crate::friends::{nothing, people};
use crate::memory::Tables;
use crate::people::{grant, rooms, with};
use crate::tasks::{moved, reward, task};
use crate::world::{Client, World, number};

const OWNED: u16 = 9465;
const CHANGED: u16 = 9466;
const SHOP: u16 = 9467;
const ONE: u16 = 9463;
const SHOWN: u16 = 9410;
const ROOM_MUTED: u16 = 2533;
const SILENT_FOR: u16 = 826;
const NEW_THINGS: u16 = 2103;
const BOUGHT: u16 = 869;
const FAILED: u16 = 1404;
const UNAVAILABLE: u16 = 3770;
const CREDITS: u16 = 3475;
const ALL_ELSE: u16 = 2018;
const ALERT: u16 = 3801;
const CLAIMED: u16 = 9451;
const NOTED: u16 = 4902;
const UNSENT: u16 = 4903;
const LETTER: u16 = 4904;

/// Two of a collection for five credits each, or seven together, with a third for whoever has both. Of another everybody has
/// one, and one is there for the asking.
fn habbicons(tables: &mut Tables) {
    let price = |credits| Price {
        credits,
        points: 0,
        currency: 5,
    };
    let one = |id: i32, collection, credits| Found {
        icon: Icon {
            id,
            name: format!("icon_{id}"),
            collection,
            standing: Standing::Missing,
            price: price(credits),
        },
        kept: None,
        is_everybodys: false,
        is_available: true,
        is_unseen: false,
    };
    tables.habbicons.icons = vec![
        one(61, 6, 5),
        one(62, 6, 5),
        one(71, 6, 0),
        Found {
            is_everybodys: true,
            ..one(28, 7, 5)
        },
        one(29, 7, 0),
    ];
    let collection = |id, reward, credits| Collection {
        id,
        name: format!("collection {id}"),
        reward,
        price: price(credits),
        is_complete: false,
        reward_standing: Standing::Unavailable,
        icons: Vec::new(),
    };
    tables.habbicons.collections = vec![collection(6, 71, 7), collection(7, 0, 0)];
}

fn has_credits(tables: &mut Tables, user: i32, credits: i32) {
    tables
        .money
        .insert((user, Currency::CREDITS.get()), credits);
    with(tables, user, |account| {
        account.purse = Purse::new([(Currency::CREDITS, credits)]);
    });
}

/// The same with two rooms, and ten credits for everybody.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    habbicons(tables);
    for user in 1..=3 {
        has_credits(tables, user, 10);
    }
}

/// The next packet with what somebody has: the habbicons with how they stand with each, and those they have used last.
async fn owned(client: &mut Client) -> (Vec<(i32, i32)>, Vec<i32>) {
    read_owned(&client.until(OWNED).await)
}

fn read_owned(body: &[u8]) -> (Vec<(i32, i32)>, Vec<i32>) {
    let mut body = PacketReader::new(body);
    let mut next = || body.read_i32().unwrap();
    let have = (0..next()).map(|_| (next(), next())).collect();
    let recent = (0..next()).map(|_| next()).collect();
    (have, recent)
}

fn numbers(body: &[u8]) -> Vec<i32> {
    let mut body = PacketReader::new(body);
    std::iter::from_fn(|| body.read_i32().ok()).collect()
}

async fn ask(client: &mut Client, header: u16, id: i32) {
    client.breathe().await;
    client.say(header, |body| body.write_i32(id)).await;
}

/// Sleeps for as long as a client waits before it shows another.
async fn a_second() {
    tokio::time::sleep(Duration::from_millis(1050)).await;
}

#[tokio::test]
async fn whoever_comes_in_hears_which_habbicons_they_have() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.habbicons.had = [((1, 62), (Standing::Favourite, true))].into();
        tables.habbicons.used = vec![(1, 28), (1, 62), (2, 28)];
    })
    .await;
    let mut one = world.connect().await;
    one.offer("a-ticket-for-1").await;
    let has = vec![(62, 3), (28, 2), (29, 1)];
    assert_eq!(owned(&mut one).await, (has, vec![62, 28]));
    let (header, body) = one.next().await.unwrap();
    assert_eq!((header, numbers(&body)), (NEW_THINGS, vec![1, 8, 1, 62]));
    // The effect they wear comes next.
    assert_eq!(one.hear(1).await, [3473]);

    let mut two = world.connect().await;
    two.offer("a-ticket-for-2").await;
    owned(&mut two).await;
    assert_eq!(two.hear(1).await, [3473], "there is nothing new");
}

#[tokio::test]
async fn the_shop_for_habbicons_has_every_collection() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.say(9460, |_| {}).await;
    assert_eq!(owned(&mut one).await.0, [(28, 2), (29, 1)]);
    let (header, body) = one.next().await.unwrap();
    assert_eq!(header, SHOP);
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 2);
    assert_eq!(body.read_i32().unwrap(), 6);
    assert_eq!(body.read_string().unwrap(), "collection 6");
    assert!(!body.read_bool().unwrap());
    let rest = [(); 6].map(|()| body.read_i32().unwrap());
    assert_eq!(
        rest,
        [71, 5, 7, 0, 5, 2],
        "the reward, the price and how many"
    );

    ask(&mut one, 9461, 61).await;
    let body = one.until(ONE).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 61);
    assert_eq!(body.read_string().unwrap(), "icon_61");
    assert_eq!([(); 5].map(|()| body.read_i32().unwrap()), [6, 0, 5, 0, 5]);
    ask(&mut one, 9461, 9).await;
    assert!(!one.so_far().await.contains(&ONE), "there is no such one");
}

#[tokio::test]
async fn somebody_buys_a_collection_and_claims_what_there_is_for_it() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    ask(&mut one, 9463, 6).await;
    let told = one.all_before(BOUGHT).await;
    let headers: Vec<u16> = told.iter().map(|(header, _)| *header).collect();
    let theirs = [CHANGED, CHANGED, CHANGED, OWNED, NEW_THINGS, CREDITS];
    assert_eq!(headers, theirs);
    let changed: Vec<_> = told[..3].iter().map(|(_, body)| numbers(body)).collect();
    assert_eq!(changed, [[61, 2], [62, 2], [71, 1]]);
    let has = vec![(61, 2), (62, 2), (71, 1), (28, 2), (29, 1)];
    assert_eq!(read_owned(&told[3].1), (has, vec![]));
    assert_eq!(numbers(&told[4].1), [1, 8, 3, 61, 62, 71]);
    world.change(|tables| assert_eq!(tables.has(1, -1), 3));

    ask(&mut one, 9464, 71).await;
    assert_eq!(numbers(&one.until(CHANGED).await), [71, 2]);
    assert_eq!(
        one.before(BOUGHT).await,
        [OWNED, NEW_THINGS],
        "it costs nothing"
    );
    ask(&mut one, 9464, 71).await;
    assert_eq!(number(&one.until(FAILED).await), 4);

    ask(&mut one, 9465, 71).await;
    assert_eq!(numbers(&one.until(CHANGED).await), [71, 3]);
    owned(&mut one).await;
    ask(&mut one, 9466, 71).await;
    assert_eq!(numbers(&one.until(CHANGED).await), [71, 2]);
    ask(&mut one, 9466, 71).await;
    assert_eq!(one.so_far().await, [OWNED, NEW_THINGS, OWNED, NEW_THINGS]);
}

#[tokio::test]
async fn whoever_cannot_have_one_is_told_why() {
    let world = World::with(|tables| {
        hotel(tables);
        has_credits(tables, 1, 4);
        with(tables, 2, |two| two.is_safety_locked = true);
    })
    .await;
    let mut one = world.log_in(1).await;
    for (header, id, why) in [
        (9462, 61, 2),
        (9463, 6, 2),
        (9462, 28, 4),
        (9462, 71, 1),
        (9462, 9, 1),
        (9463, 7, 4),
        (9464, 61, 4),
    ] {
        ask(&mut one, header, id).await;
        assert_eq!(number(&one.until(FAILED).await), why, "{header} {id}");
    }
    ask(&mut one, 9465, 61).await;
    assert!(
        !one.so_far().await.contains(&FAILED),
        "nobody waits for that"
    );

    let mut two = world.log_in(2).await;
    two.so_far().await;
    ask(&mut two, 9462, 61).await;
    assert_eq!(two.hear(2).await, [ALERT, FAILED]);
    ask(&mut two, 9464, 29).await;
    two.until(BOUGHT).await;
}

#[tokio::test]
async fn new_ones_are_new_until_they_are_looked_at() {
    let world = World::with(|tables| {
        hotel(tables);
        let new = |id| ((1, id), (Standing::Owned, true));
        tables.habbicons.had = [new(61), new(62), new(71)].into();
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut see = async |kind: i32, count: i32, ids: &[i32]| {
        one.breathe().await;
        one.say(2343, |body| {
            body.write_i32(kind);
            body.write_i32(count);
            for &id in ids {
                body.write_i32(id);
            }
        })
        .await;
    };
    // It is of furniture, there are fewer than it says, and there are too many.
    see(1, 1, &[61]).await;
    see(8, 2, &[61]).await;
    see(8, 1001, &[61]).await;
    see(8, 2, &[62, 62]).await;
    let new = |tables: &Tables| tables.album_of(1).unseen;
    world.keeps(new, vec![61, 71]).await;
    ask(&mut one, 3493, 1).await;
    ask(&mut one, 3493, 8).await;
    world.keeps(new, vec![]).await;
}

#[tokio::test]
async fn everybody_in_the_room_sees_a_habbicon() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.tasks.all = vec![task(1, Goal::UseHabbicon, 1, reward("credits", "", 5))];
    })
    .await;
    let mut one = world.log_in(1).await;
    // There is nobody to see it.
    ask(&mut one, 9417, 28).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    a_second().await;
    ask(&mut one, 9417, 28).await;
    assert_eq!(numbers(&two.until(SHOWN).await)[1], 28);
    assert_eq!(moved(&mut one).await, (1, 1, 1));
    world
        .keeps(|tables| tables.habbicons.used.clone(), vec![(1, 28)])
        .await;

    // Theirs only for the asking, not theirs, not there, and too soon.
    for id in [29, 61, 0, 1_000_001] {
        a_second().await;
        ask(&mut one, 9417, id).await;
    }
    ask(&mut one, 9417, 28).await;
    assert!(!two.so_far().await.contains(&SHOWN));
    world.change(|tables| assert_eq!(tables.habbicons.used.len(), 1));
}

#[tokio::test]
async fn whoever_may_say_nothing_shows_nothing() {
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 1, |one| one.chat.muted_until = i64::MAX);
        with(tables, 3, |three| grant(three, "acc_nomute"));
        tables.rooms.get_mut(&2).unwrap().owner_id = 1;
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    ask(&mut one, 9417, 28).await;
    // User 1 owns the room, and has it keep quiet.
    one.say(3637, |_| {}).await;
    two.until(ROOM_MUTED).await;
    ask(&mut two, 9417, 28).await;
    ask(&mut three, 9417, 28).await;
    let unit = numbers(&three.until(SHOWN).await)[0];
    assert_eq!(numbers(&one.until(SHOWN).await)[0], unit);
    world
        .keeps(|tables| tables.habbicons.used.clone(), vec![(3, 28)])
        .await;
}

#[tokio::test]
async fn whoever_is_muted_in_one_room_shows_habbicons_in_another() {
    let world = World::with(hotel).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    owner
        .say(3485, |body| {
            for number in [2, 1, 5] {
                body.write_i32(number);
            }
        })
        .await;
    two.until(SILENT_FOR).await;
    ask(&mut two, 9417, 28).await;
    two.so_far().await;
    a_second().await;
    two.go_to(2).await;
    ask(&mut two, 9417, 28).await;
    two.until(SHOWN).await;
    world.change(|tables| assert_eq!(tables.habbicons.used, [(2, 28)]));
}

/// Which stroke it is of the clock by which a hotel gives out another line.
fn stroke() -> u128 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap().as_millis().div_euclid(600)
}

#[tokio::test]
async fn a_habbicon_is_a_line_where_lines_are_counted_out() {
    let mut house = World::house();
    house.chat.flood.on_flood = OnFlood::Drop;
    house.chat.flood.asks_for_a_pause = false;
    let world = World::open(house, hotel).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    // It says nothing if another line was given out while they were at it.
    let mut before = 0;
    let mut is_at_once = false;
    for _ in 0..20 {
        a_second().await;
        before = world.change(|tables| tables.habbicons.used.len());
        let begun = stroke();
        for text in ["one", "two"] {
            two.say(1314, |body| {
                body.write_string(text).unwrap();
                body.write_i32(0);
            })
            .await;
        }
        two.say(9417, |body| body.write_i32(28)).await;
        two.so_far().await;
        is_at_once = stroke() == begun;
        if is_at_once {
            break;
        }
    }
    assert!(is_at_once, "it always takes too long");
    a_second().await;
    let used = |tables: &mut Tables| tables.habbicons.used.len();
    assert_eq!(world.change(used), before, "there was no line left");
    assert!(!two.so_far().await.contains(&SHOWN));
    ask(&mut two, 9417, 28).await;
    two.until(SHOWN).await;
    assert_eq!(world.change(used), before + 1);
}

fn offers(tables: &mut Tables) {
    shop(tables);
    habbicons(tables);
    let offer = |id: i32, icon| StoredOffer {
        id,
        contents: "0".to_owned(),
        page: 1,
        name: format!("offer {id}"),
        credits: 3,
        points: 2,
        currency: 5,
        amount: 1,
        is_cheaper_by_the_dozen: true,
        icon,
        ..StoredOffer::default()
    };
    let limited = StoredOffer {
        edition: 2,
        ..offer(23, 62)
    };
    let sold = [offer(21, 61), offer(22, 71), limited];
    tables.assortment.offers.extend(sold);
    let edition = StoredEdition {
        total: 2,
        left: vec![1, 2],
    };
    tables.assortment.editions.insert(23, edition);
    tables.assortment.deals = vec![Deal {
        id: 1,
        ends: i64::MAX,
        credits: 10,
        most: 5,
        offer: 21,
        ..Deal::default()
    }];
}

#[tokio::test]
async fn the_ordinary_shop_sells_a_habbicon_once() {
    let mut house = quick();
    house.money.shown = vec!["0".to_owned(), "5".to_owned()];
    let world = World::open(house, offers).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    buy(&mut one, 1, 21, "", 1).await;
    let told = one.all_before(BOUGHT).await;
    let headers: Vec<u16> = told.iter().map(|(header, _)| *header).collect();
    assert_eq!(headers, [CHANGED, OWNED, NEW_THINGS, CREDITS, ALL_ELSE]);
    world.change(|tables| {
        assert_eq!((tables.has(1, -1), tables.has(1, 5)), (97, 48));
        assert_eq!(tables.orders[0].charge(), (3, 2));
    });
    // They have it, it is a reward, there is an end to it, and there is only one.
    for (offer, amount, header) in [
        (21, 1, FAILED),
        (22, 1, FAILED),
        (23, 1, UNAVAILABLE),
        (21, 2, UNAVAILABLE),
    ] {
        buy(&mut one, 1, offer, "", amount).await;
        assert_eq!(number(&one.until(header).await), 0, "{offer} {amount}");
    }
    world.change(|tables| assert_eq!(tables.has(1, -1), 97));
}

#[tokio::test]
async fn a_deal_with_a_habbicon_is_paid_for_once() {
    let house = House {
        shop: polaris_server::shop::ShopCare {
            deal: 1,
            ..quick().shop
        },
        ..quick()
    };
    let world = World::open(house, offers).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    one.say(1826, |body| {
        body.write_i32(1);
        body.write_i32(3);
    })
    .await;
    owned(&mut one).await;
    one.until(BOUGHT).await;
    assert_eq!(number(&one.until(FAILED).await), 0);
    world.change(|tables| assert_eq!(tables.has(1, -1), 90));
}

#[tokio::test]
async fn habbicons_are_prizes_and_whoever_has_one_gets_nothing_more() {
    let world = World::with(|tables| {
        hotel(tables);
        let one = |id: &str, extra| Prize {
            id: id.to_owned(),
            reward: reward("habbicon", extra, 1),
            ..Prize::default()
        };
        tables.tracks.all = vec![Track {
            id: "icons".to_owned(),
            is_on: true,
            prizes: vec![one("first", "71"), one("again", " 71 "), one("odd", "x")],
            ..Track::default()
        }];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    let mut claim = async |prize: &str| {
        one.breathe().await;
        one.say(1111, |body| {
            body.write_string("icons").unwrap();
            body.write_string(prize).unwrap();
        })
        .await;
        let told = one.all_before(CLAIMED).await;
        told.into_iter()
            .map(|(header, _)| header)
            .collect::<Vec<_>>()
    };
    assert_eq!(claim("first").await, [CHANGED, OWNED, NEW_THINGS]);
    assert_eq!(claim("again").await, [0; 0]);
    let has = |tables: &Tables| tables.habbicons.had.get(&(1, 71)).copied();
    world.keeps(has, Some((Standing::Owned, true))).await;
}

#[tokio::test]
async fn a_website_gives_somebody_a_habbicon() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    })
    .await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    let give = |user: i32, habbicon: i32| {
        let data = json!({"user_id": user, "habbicon_id": habbicon});
        world.order("givehabbicon", data)
    };
    let told = |status: u8, message: &str| (status, message.to_owned());
    assert_eq!(give(1, 61).await, told(0, ""));
    assert_eq!(one.hear(3).await, [CHANGED, OWNED, NEW_THINGS]);
    assert_eq!(give(1, 61).await, told(1, "habbicon already owned"));
    assert_eq!(give(1, 29).await, told(1, "habbicon already owned"));
    assert_eq!(give(1, 9).await, told(1, "habbicon not found"));
    assert_eq!(give(1, 0).await, told(1, "invalid habbicon"));
    assert_eq!(give(0, 61).await, told(1, "invalid user"));
    assert_eq!(give(2, 62).await, told(0, "offline"));
    assert_eq!(give(77, 62).await, told(2, "user not found"));
    world.change(|tables| tables.is_down = true);
    assert_eq!(give(1, 71).await, told(4, "failed to give habbicon"));
}

#[tokio::test]
async fn friends_send_each_other_habbicons_they_have() {
    let house = House {
        friends: FriendCare {
            filters: true,
            keeps_log: true,
            ..World::house().friends
        },
        ..World::house()
    };
    let world = World::open(house, |tables| {
        people(&[(1, &[2]), (2, &[1])], nothing)(tables);
        habbicons(tables);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let mut send = async |(conversation, user): (i32, i32), text: &str, extra: &str| {
        tokio::time::sleep(Duration::from_millis(800)).await;
        one.say(4902, |body| {
            for number in [conversation, user, 7, 4] {
                body.write_i32(number);
            }
            body.write_string(text).unwrap();
            body.write_string(extra).unwrap();
        })
        .await;
        loop {
            match one.next().await.unwrap() {
                (UNSENT, body) => break Err(numbers(&body)[1]),
                (NOTED, _) => break Ok(owned(&mut one).await.1),
                _ => {}
            }
        }
    };
    assert_eq!(send((0, 2), "28", "").await, Ok(vec![28]));
    let letter = numbers(&two.until(LETTER).await);
    assert_eq!(letter[..4], [1, 1, 1, 4], "it is a habbicon");
    world
        .keeps(
            |tables| tables.letter_book.clone(),
            vec!["1 to 2: :icon_28:".to_owned()],
        )
        .await;
    assert_eq!(send((1, 0), "28", "").await, Ok(vec![28]));

    for (to, text, extra, why) in [
        ((0, 2), "61", "", 6),
        ((0, 2), "28", "more", 6),
        ((0, 2), "9", "", 1),
        ((0, 2), "+28", "", 1),
        ((0, 2), "hello", "", 1),
        ((0, 3), "28", "", 6),
        ((9, 0), "hello", "", 6),
    ] {
        assert_eq!(send(to, text, extra).await, Err(why), "{text} {extra}");
    }
}
