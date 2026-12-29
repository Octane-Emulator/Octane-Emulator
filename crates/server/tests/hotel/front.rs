//! What people see who are in no room, and what everybody works for, over a connection.

use polaris_protocol::{PacketReader, PacketWriter};
use polaris_server::front::{News, Slot, Winner};
use polaris_server::goal::{Goal, Share, Won};
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const LANDING: u16 = 9409;
const BEST: u16 = 3005;
const NEWS: u16 = 286;
const BADGE: u16 = 2998;
const NEW_BADGE: u16 = 2493;
const NEW_THINGS: u16 = 2103;
const GOAL: u16 = 2525;
const CROWD: u16 = 2737;
const WON: u16 = 3319;
const CHOSEN: u16 = 1435;

const OPTIONS: &str = r#"{"voteOptions":[{"id":1,"badgeCode":"ONE","furniId":4,"currencyType":5,"currencyAmount":9},{"id":2}]}"#;

/// A goal to choose for in front, which user 1 looks after.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    tables.catalogue = vec![sample::article(4)];
    tables.lobby.front.view.slots = vec![Slot {
        id: 1,
        is_on: true,
        kind: "communitygoal".to_owned(),
        config: OPTIONS.to_owned(),
        ..Slot::default()
    }];
    with(tables, 1, |account| grant(account, "acc_hotelview_edit"));
    with(tables, 2, |account| account.rank.permissions.clear());
}

/// Whether they may change it, and the title and the rest of what is in front first.
async fn landing(client: &mut Client) -> (bool, String, String) {
    let packet = client.until(LANDING).await;
    let mut body = PacketReader::new(&packet);
    let arranges = body.read_bool().unwrap();
    for _ in 0..4 {
        body.read_string().unwrap();
    }
    assert_eq!(body.read_i32().unwrap(), 1);
    body.read_i32().unwrap();
    body.read_bool().unwrap();
    let mut texts = Vec::new();
    for _ in 0..6 {
        texts.push(body.read_string().unwrap().into_owned());
    }
    body.read_i32().unwrap();
    body.read_string().unwrap();
    let config = body.read_string().unwrap().into_owned();
    (arranges, texts.swap_remove(1), config)
}

fn slot(body: &mut PacketWriter, title: &str) {
    body.write_i32(1);
    body.write_bool(true);
    for text in ["communitygoal", title, "text", "", "", ""] {
        body.write_string(text).unwrap();
    }
    body.write_i32(5);
    body.write_string("").unwrap();
    body.write_string(OPTIONS).unwrap();
}

#[tokio::test]
async fn everybody_sees_what_is_put_in_front_and_what_is_chosen_there() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;

    two.say(9410, |_| {}).await;
    let (arranges, title, _) = landing(&mut two).await;
    assert_eq!((arranges, title.as_str()), (false, ""));
    // Whoever does not look after it cannot change it.
    two.say(9411, |body| slot(body, "mine")).await;
    one.say(9411, |body| slot(body, " Choose! ")).await;
    let seen = landing(&mut one).await;
    assert_eq!((seen.0, seen.1.as_str()), (true, "Choose!"));
    assert_eq!(landing(&mut two).await.1, "Choose!");

    two.say(9413, |body| {
        body.write_i32(1);
        body.write_i32(1);
    })
    .await;
    two.until(NEW_BADGE).await;
    two.until(NEW_THINGS).await;
    let (.., config) = landing(&mut two).await;
    assert!(
        config.ends_with(r#","voteCounts":{"1":1},"userVote":1}"#),
        "{config}"
    );
    let (.., config) = landing(&mut one).await;
    assert!(config.ends_with(r#","voteCounts":{"1":1}}"#), "{config}");
    let has = world.change(|tables| {
        let money = tables.money.get(&(2, 5)).copied();
        (money, tables.lobby.choices[&2].clone())
    });
    assert_eq!(has.0, Some(9));
    assert_eq!(has.1.get(&1), Some(&1));

    one.say(9414, |body| body.write_i32(1)).await;
    let (.., config) = landing(&mut two).await;
    assert!(config.ends_with(r#","voteCounts":{}}"#), "{config}");
    tokio::join!(world.close(), one.farewell(), two.farewell());
}

#[tokio::test]
async fn a_badge_can_be_asked_for_by_its_name() {
    let mut house = World::house();
    let badges = &mut house.front.badges;
    badges.insert("easter".to_owned(), ("EGG".to_owned(), true));
    badges.insert("later".to_owned(), ("LATER".to_owned(), false));
    let world = World::open(house, hotel).await;
    let mut one = world.let_in(1).await;
    let ask = async |client: &mut Client, header, name: &str| {
        client
            .say(header, |body| body.write_string(name).unwrap())
            .await;
        let packet = client.until(BADGE).await;
        let mut body = PacketReader::new(&packet);
        let name = body.read_string().unwrap().into_owned();
        (name, body.read_bool().unwrap())
    };
    assert_eq!(
        ask(&mut one, 1364, "easter").await,
        ("easter".to_owned(), false)
    );
    assert_eq!(
        ask(&mut one, 3077, "later").await,
        ("later".to_owned(), false)
    );
    one.say(3077, |body| body.write_string("no.name").unwrap())
        .await;
    assert_eq!(
        ask(&mut one, 2318, "easter").await,
        ("EGG".to_owned(), true)
    );
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    one.say(3077, |body| body.write_string("easter").unwrap())
        .await;
    one.until(NEW_BADGE).await;
    assert_eq!(
        ask(&mut one, 1364, "easter").await,
        ("easter".to_owned(), true)
    );
    tokio::join!(world.close(), one.farewell());
}

#[tokio::test]
async fn everybody_works_for_a_goal_and_fetches_what_comes_of_it() {
    let mut house = World::house();
    house.front.goals.crowd = 1;
    let world = World::open(house, |tables| {
        hotel(tables);
        tables.lobby.goal = Some(Goal {
            id: 7,
            code: "summer".to_owned(),
            score: 30,
            levels: vec![100],
            options: vec![1],
            ..Goal::default()
        });
        tables.lobby.shares.insert(1, Share { score: 30, rank: 1 });
        let won = |goal, reward: &str| Won {
            goal,
            code: format!("goal{goal}"),
            rank: 2,
            reward: reward.to_owned(),
            is_badge: false,
            name: String::new(),
            inscription: String::new(),
        };
        let name = tables.catalogue[0].definition.name.clone();
        tables.lobby.prizes = vec![(1, won(3, &name)), (1, won(4, "nothing"))];
    })
    .await;
    let mut one = world.let_in(1).await;

    one.say(1145, |_| {}).await;
    let packet = one.until(GOAL).await;
    let mut body = PacketReader::new(&packet);
    assert!(!body.read_bool().unwrap());
    let numbers = [(); 6].map(|()| body.read_i32().unwrap());
    assert_eq!(numbers, [30, 1, 30, 0, 70, 30]);
    one.say(2167, |body| body.write_string("").unwrap()).await;
    let packet = one.until(BEST).await;
    let mut body = PacketReader::new(&packet);
    assert_eq!(body.read_string().unwrap(), "summer");
    assert_eq!(body.read_i32().unwrap(), 1);
    one.say(3536, |body| body.write_i32(1)).await;
    assert_eq!(one.until(CHOSEN).await, [1]);

    // The badge for being in at the same time.
    one.say(1343, |_| {}).await;
    assert_eq!(number(&one.until(CROWD).await), 2);
    one.say(3872, |_| {}).await;
    one.until(NEW_BADGE).await;
    assert_eq!(number(&one.until(CROWD).await), 3);

    one.say(90, |body| body.write_i32(4)).await;
    assert_eq!(number(&one.until(WON).await), 2);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    one.say(90, |body| body.write_i32(3)).await;
    one.until(NEW_THINGS).await;
    assert_eq!(number(&one.until(WON).await), 1);
    tokio::join!(world.close(), one.farewell());
}

#[tokio::test]
async fn the_front_is_read_again_when_somebody_wants_it() {
    let world = World::with(|tables| {
        hotel(tables);
        for permission in ["cmd_update_hotel_view", "cmd_update_all"] {
            with(tables, 1, |account| grant(account, permission));
        }
    })
    .await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    world.change(|tables| {
        tables.lobby.front.news = vec![News {
            id: 3,
            title: "New".to_owned(),
            text: String::new(),
            button: String::new(),
            is_inside: true,
            link: String::new(),
            picture: String::new(),
        }];
        tables.lobby.front.winners = vec![Winner {
            id: 1,
            name: "user-1".to_owned(),
            figure: String::new(),
            rank: 1,
            points: 5,
        }];
    });
    one.say(1827, |_| {}).await;
    assert_eq!(number(&one.until(NEWS).await), 0);
    talk(&mut one, ":update_hotel_view").await;
    landing(&mut one).await;
    told(&mut one, "Hotelview reloaded!").await;
    one.say(1827, |_| {}).await;
    one.until(BEST).await;
    assert_eq!(number(&one.until(NEWS).await), 1);
    talk(&mut one, ":update_all").await;
    landing(&mut one).await;
    told(&mut one, "Successfully updated everything!").await;
    tokio::join!(world.close(), one.farewell());
}
