//! Trading: beginning it, what is on the table, and how it ends.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::{Crest, CrestLook, Kind, Mount};
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::account::{Rank, Ranks};
use octane_server::promise::Promise;
use octane_server::returning::ReturnCare;
use octane_server::sample;
use octane_server::trade::TradeCare;

use crate::doings::stack;
use crate::guilds;
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const CANNOT_BEGIN: u16 = 217;
const ITEMS: u16 = 994;
const WINDOW_CLOSED: u16 = 1001;
const STOPPED: u16 = 1373;
const OFFERS: u16 = 2024;
const NEW_THINGS: u16 = 2103;
const BEGUN: u16 = 2505;
const ACCEPTED: u16 = 2568;
const PERKS: u16 = 2586;
const CONFIRM: u16 = 2720;
const THROWN_AWAY: u16 = 2813;
const OVER: u16 = 3128;
const OUT_OF_DATE: u16 = 3151;
const CREDITS: u16 = 3475;
const COMES_IN: u16 = 2491;
const EFFECT: u16 = 1167;
const USER_DATA: u16 = 2725;

fn market() -> House {
    House {
        trading: TradeCare {
            is_open: true,
            is_logged: true,
            pays_out_credits: true,
            minds_blocks: false,
            pause: Duration::ZERO,
        },
        ..World::house()
    }
}

/// The usual rooms, where anybody may trade. User 1 has things 1 to 3 and a bar of 50 credits, which is
/// 4, and user 2 has 11 and 12, of which the last cannot be traded.
fn traders(tables: &mut Tables) {
    rooms(tables);
    for room in tables.rooms.values_mut() {
        room.trade_mode = 2;
    }
    for id in 1..=3 {
        let mut article = sample::article(id);
        let mut definition = (*article.definition).clone();
        ["chair", "CF_50_bar", "rug"][usize::try_from(id - 1).unwrap()]
            .clone_into(&mut definition.name);
        definition.mount = Mount::Floor;
        article.definition = definition.into();
        article.is_tradable = id != 3;
        tables.catalogue.push(article);
    }
    for (id, owner, article) in [
        (1, 1, 1),
        (2, 1, 1),
        (3, 1, 1),
        (4, 1, 2),
        (11, 2, 1),
        (12, 2, 3),
    ] {
        let mut item = sample::stored(id, owner);
        item.article = article;
        tables.furniture.insert(id, item);
    }
    for user in 1..=3 {
        with(tables, user, |_| {});
    }
}

async fn numbers(client: &mut Client, header: u16) -> Vec<i32> {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    std::iter::from_fn(|| body.read_i32().ok()).collect()
}

/// What each of the two offers, as a client is told.
async fn table(client: &mut Client) -> [(i32, Vec<i32>, i32); 2] {
    let body = client.until(OFFERS).await;
    let mut body = PacketReader::new(&body);
    let mut side = || {
        let user = body.read_i32().unwrap();
        let count = body.read_i32().unwrap();
        let items = (0..count).map(|_| {
            let id = body.read_i32().unwrap();
            assert_eq!(body.read_string().unwrap(), "S");
            assert_eq!(body.read_i32().unwrap(), id);
            let (_sprite, _category) = (body.read_i32().unwrap(), body.read_i32().unwrap());
            body.read_bool().unwrap();
            let (_format, _state) = (body.read_i32().unwrap(), body.read_string().unwrap());
            for _ in 0..4 {
                body.read_i32().unwrap();
            }
            id
        });
        let items: Vec<i32> = items.collect();
        assert_eq!(body.read_i32().unwrap(), count);
        (user, items, body.read_i32().unwrap())
    };
    [side(), side()]
}

/// Has the first ask the second to trade, who is the second in the room.
async fn begin(one: &mut Client, two: &mut Client) {
    one.say(1481, |body| body.write_i32(1)).await;
    assert_eq!(numbers(one, BEGUN).await, [1, 1, 2, 1]);
    assert_eq!(numbers(two, BEGUN).await, [1, 1, 2, 1]);
}

async fn offer(client: &mut Client, items: &[i32]) {
    client
        .say(1263, |body| {
            body.write_i32(i32::try_from(items.len()).unwrap());
            for &item in items {
                body.write_i32(item);
            }
        })
        .await;
}

/// What somebody has, as their client is told. It cannot ask twice in half a second.
async fn has(client: &mut Client) -> Vec<i32> {
    tokio::time::sleep(Duration::from_millis(510)).await;
    client.say(3150, |_| {}).await;
    let body = client.until(ITEMS).await;
    let mut body = PacketReader::new(&body);
    for _ in 0..2 {
        body.read_i32().unwrap();
    }
    let count = body.read_i32().unwrap();
    let mut ids = Vec::new();
    for _ in 0..count {
        ids.push(body.read_i32().unwrap());
        body.read_string().unwrap();
        for _ in 0..4 {
            body.read_i32().unwrap();
        }
        body.read_string().unwrap();
        for _ in 0..4 {
            body.read_bool().unwrap();
        }
        body.read_i32().unwrap();
        body.read_bool().unwrap();
        body.read_i32().unwrap();
        body.read_string().unwrap();
        body.read_i32().unwrap();
    }
    ids
}

/// Two in a room who know what they have.
async fn at_the_table(world: &World) -> [Client; 2] {
    let [mut one, mut two] = together(world).await;
    has(&mut one).await;
    has(&mut two).await;
    begin(&mut one, &mut two).await;
    [one, two]
}

async fn both_say(one: &mut Client, two: &mut Client, header: u16) {
    for client in [one, two] {
        client.say(header, |_| {}).await;
    }
}

#[tokio::test]
async fn what_two_agree_on_changes_hands() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;

    one.say(3107, |body| body.write_i32(1)).await;
    let offered = [(1, vec![1], 0), (2, vec![], 0)];
    assert_eq!(table(&mut one).await, offered);
    assert_eq!(table(&mut two).await, offered);
    offer(&mut one, &[4, 2]).await;
    offer(&mut two, &[11]).await;
    table(&mut two).await;
    let offered = [(1, vec![1, 4, 2], 50), (2, vec![11], 0)];
    assert_eq!(table(&mut two).await, offered);

    both_say(&mut one, &mut two, 3863).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    assert_eq!(numbers(&mut two, ACCEPTED).await, [2, 1]);
    two.until(CONFIRM).await;
    both_say(&mut one, &mut two, 2760).await;

    assert_eq!(text(&mut two, CREDITS).await, "50.0");
    assert_eq!(numbers(&mut two, NEW_THINGS).await, [1, 1, 2, 1, 2]);
    assert_eq!(numbers(&mut one, NEW_THINGS).await, [1, 1, 1, 11]);
    for client in [&mut one, &mut two] {
        client.until(OUT_OF_DATE).await;
        client.until(WINDOW_CLOSED).await;
        client.until(OVER).await;
    }
    assert_eq!(has(&mut one).await, [3, 11]);
    assert_eq!(has(&mut two).await, [1, 2, 12]);

    let deals = world.change(|tables| tables.deals.clone());
    assert_eq!(deals.len(), 1);
    assert_eq!(deals[0].parties[0].gives, [(1, 0), (4, 50), (2, 0)]);
    assert!(deals[0].logged_at.is_some());
    let owners: Vec<(i32, i32)> = world.change(|tables| {
        let items = tables.furniture.values();
        items.map(|item| (item.id, item.owner)).collect()
    });
    assert_eq!(owners, [(1, 2), (2, 2), (3, 1), (11, 1), (12, 2)]);

    // They can go on right away.
    begin(&mut one, &mut two).await;
}

#[tokio::test]
async fn a_promise_ends_when_its_statue_changes_hands() {
    let world = World::open(market(), |tables| {
        traders(tables);
        let definition = &mut tables.catalogue[0].definition;
        let definition = Arc::make_mut(definition);
        definition.kind = Kind::named("achievement_resolution");
        for (id, state) in [
            (1, "1\tA\tada\t1-1-2026\t2000000000"),
            (2, "2\tA\tada\t1-1-2026\t5"),
        ] {
            state.clone_into(&mut tables.furniture.get_mut(&id).unwrap().state);
            let promise = Promise {
                item: id,
                user: 1,
                achievement: id,
                level: 1,
                badge: "A".to_owned(),
                since: 1,
                until: 2_000_000_000,
                kept_at: 0,
            };
            tables.promises.0.insert(id, promise);
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    both_say(&mut one, &mut two, 3150).await;
    one.until(ITEMS).await;
    two.until(ITEMS).await;
    begin(&mut one, &mut two).await;
    offer(&mut one, &[1, 2]).await;
    both_say(&mut one, &mut two, 3863).await;
    one.until(CONFIRM).await;
    both_say(&mut one, &mut two, 2760).await;
    world.wait_for(|tables| tables.promises.0.is_empty()).await;
    world
        .wait_for(|tables| {
            let states = [1, 2].map(|id| tables.furniture[&id].state.as_str());
            states == ["0\tACH_0\t\t\t0", "2\tA\tada\t1-1-2026\t5"]
        })
        .await;
}

#[tokio::test]
async fn nobody_agrees_to_what_is_changed_afterwards() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1, 2]).await;
    table(&mut two).await;
    both_say(&mut one, &mut two, 3863).await;
    two.until(CONFIRM).await;
    two.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [1, 1]);

    // Whoever has accepted takes nothing back before they say that they do not.
    one.say(3845, |body| body.write_i32(1)).await;
    one.say(1444, |_| {}).await;
    one.say(3845, |body| body.write_i32(1)).await;
    let offered = [(1, vec![2], 0), (2, vec![], 0)];
    assert_eq!(table(&mut two).await, offered);

    // The other has to accept again before they can confirm.
    both_say(&mut one, &mut two, 2760).await;
    one.say(3863, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    let told = two.so_far().await;
    assert!(
        !told.contains(&CONFIRM) && !told.contains(&OVER),
        "{told:?}"
    );
    assert_eq!(has(&mut one).await, [1, 2, 3, 4], "it is all still theirs");
}

/// The emulator goes on as soon as the other has confirmed, whatever the first has said since.
#[tokio::test]
async fn whoever_takes_back_that_they_agree_has_confirmed_nothing() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1]).await;
    table(&mut one).await;
    both_say(&mut one, &mut two, 3863).await;
    one.until(CONFIRM).await;
    one.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [1, 1]);
    one.say(1444, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [1, 0]);
    two.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [2, 1]);
    // It is not over, and is once they have said both again.
    assert_eq!(world.change(|tables| tables.furniture[&1].owner), 1);
    one.say(3863, |_| {}).await;
    one.until(CONFIRM).await;
    both_say(&mut one, &mut two, 2760).await;
    one.until(OVER).await;
    assert_eq!(world.change(|tables| tables.furniture[&1].owner), 2);
}

#[tokio::test]
async fn only_what_is_somebodys_to_give_can_be_offered() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    for items in [&[][..], &[12], &[11, 12], &[11, 11], &[11, 1], &[-11]] {
        offer(&mut two, items).await;
    }
    offer(&mut two, &[11]).await;
    let offered = [(1, vec![], 0), (2, vec![11], 0)];
    assert_eq!(table(&mut one).await, offered);
    assert!(!one.so_far().await.contains(&OFFERS));

    // What is on the table cannot be put in the room.
    two.say(1258, |body| body.write_string("11 2 1 0").unwrap())
        .await;
    two.say(3863, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [2, 1]);
    assert!(!one.so_far().await.contains(&1534));
}

#[tokio::test]
async fn whoever_leaves_calls_it_off() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1]).await;
    table(&mut two).await;
    drop(two);
    one.until(OUT_OF_DATE).await;
    assert_eq!(table(&mut one).await, [(1, vec![], 0), (2, vec![], 0)]);
    assert_eq!(numbers(&mut one, STOPPED).await, [2, 0]);
    assert_eq!(has(&mut one).await, [1, 2, 3, 4]);

    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    one.say(1481, |body| body.write_i32(2)).await;
    two.until(BEGUN).await;
    two.say(2341, |_| {}).await;
    assert_eq!(numbers(&mut one, STOPPED).await, [2, 0]);
}

/// The emulator has one of each thing. Ours goes back as it is now, and not as it was put on the table.
#[tokio::test]
async fn what_changes_on_the_table_stays_changed() {
    let house = House {
        guilds: guilds::house().guilds,
        ..market()
    };
    let world = World::open(house, |tables| {
        guilds::with_guild(tables);
        tables.rooms.get_mut(&1).unwrap().trade_mode = 2;
        let mut article = sample::article(1);
        (article.is_of_a_guild, article.is_tradable) = (true, true);
        tables.catalogue = vec![article];
        let mut item = sample::stored(1, 1);
        item.article = 1;
        let look = CrestLook {
            badge: "b001030".to_owned(),
            colours: ("red".to_owned(), "blue".to_owned()),
        };
        item.crest = Some(Arc::new(Crest {
            guild: 3,
            look: Some(look),
        }));
        tables.furniture.insert(1, item);
        for user in [1, 7] {
            with(tables, user, |account| account.may_trade = true);
        }
    })
    .await;
    let [mut one, mut two] = guilds::enter(&world, [1, 7]).await;
    let has_badge = |body: &[u8]| body.windows(7).any(|sign| sign == b"b001030");
    one.say(3150, |_| {}).await;
    assert!(has_badge(&one.until(ITEMS).await));
    two.say(3150, |_| {}).await;
    two.until(ITEMS).await;
    one.say(1481, |body| body.write_i32(1)).await;
    one.until(BEGUN).await;
    offer(&mut one, &[1]).await;
    assert!(has_badge(&two.until(OFFERS).await));
    // Their group is no more, and neither is its badge.
    guilds::ask(&mut one, 1134, &[3]).await;
    world.wait_for(|tables| tables.guilds.is_empty()).await;
    one.so_far().await;
    two.say(2551, |_| {}).await;
    one.until(STOPPED).await;
    tokio::time::sleep(Duration::from_millis(510)).await;
    one.say(3150, |_| {}).await;
    assert!(!has_badge(&one.until(ITEMS).await));
}

#[tokio::test]
async fn boxes_know_who_is_trading() {
    let is_trading = r#"{"targetType":0,"variableToken":"internal:@is_trading","variableItemId":0,"itemIds":[],"userSource":0,"furniSource":0,"quantifier":0}"#;
    let boxes = [
        ("wf_trg_says_something", r#"{"key":"hi"}"#),
        ("wf_cnd_has_var", is_trading),
        ("wf_act_show_message", r#"{"message":"at the table"}"#),
        ("wf_act_neg_show_message", r#"{"message":"done"}"#),
    ];
    let world = World::open(market(), |tables| {
        traders(tables);
        stack(tables, 10, &boxes);
    })
    .await;
    let [mut one, mut two] = at_the_table(&world).await;
    talk(&mut one, "hi").await;
    assert_eq!(line(&mut one, WHISPER).await.0, "at the table");
    talk(&mut two, "hi").await;
    assert_eq!(line(&mut two, WHISPER).await.0, "at the table");
    two.say(2341, |_| {}).await;
    one.until(STOPPED).await;
    talk(&mut one, "hi").await;
    assert_eq!(line(&mut one, WHISPER).await.0, "done");
}

#[tokio::test]
async fn what_is_gone_by_then_is_not_traded() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1]).await;
    offer(&mut two, &[11]).await;
    world.change(|tables| tables.furniture.get_mut(&11).unwrap().owner = 9);
    table(&mut one).await;
    table(&mut one).await;
    both_say(&mut one, &mut two, 3863).await;
    one.until(CONFIRM).await;
    both_say(&mut one, &mut two, 2760).await;
    // The number of the unit, and not of the user.
    assert_eq!(numbers(&mut two, STOPPED).await, [0, 1]);
    two.until(WINDOW_CLOSED).await;
    assert_eq!(numbers(&mut one, STOPPED).await, [0, 1]);
    assert_eq!(has(&mut one).await, [1, 2, 3, 4]);
}

/// Why somebody cannot begin.
async fn refusal(client: &mut Client) -> (i32, String) {
    client.say(1481, |body| body.write_i32(1)).await;
    let body = client.until(CANNOT_BEGIN).await;
    let mut body = PacketReader::new(&body);
    (
        body.read_i32().unwrap(),
        body.read_string().unwrap().to_string(),
    )
}

#[tokio::test]
async fn who_may_trade_changes_at_once_with_what_a_room_is_listed_under() {
    let world = World::open(market(), |tables| {
        traders(tables);
        tables.directory.categories = vec![octane_server::navigator::Category {
            id: 3,
            min_rank: 1,
            caption: "Trading".to_owned(),
            saved_as: "trading".to_owned(),
            max_users: 100,
            order: 1,
        }];
    })
    .await;
    let [mut one, _two] = together(&world).await;
    one.say(1265, |body| {
        for number in [1, 3, 0] {
            body.write_i32(number);
        }
    })
    .await;
    // The room is saved.
    one.until(948).await;
    assert_eq!(refusal(&mut one).await.0, 6);
}

/// The answer the first gets who asks the second in a hotel like this.
async fn refused(house: House, change: impl FnOnce(&mut Tables)) -> (i32, String) {
    let world = World::open(house, |tables| {
        traders(tables);
        change(tables);
    })
    .await;
    let [mut one, _two] = together(&world).await;
    refusal(&mut one).await
}

#[tokio::test]
async fn there_are_reasons_not_to_trade() {
    assert_eq!(
        refused(World::house(), |_| {}).await,
        (1, String::new()),
        "nobody may in the hotel"
    );
    let in_no_room = |tables: &mut Tables| {
        for room in tables.rooms.values_mut() {
            room.trade_mode = 0;
        }
    };
    assert_eq!(refused(market(), in_no_room).await, (6, String::new()));
    let ignores = |tables: &mut Tables| with(tables, 2, |them| them.chat.ignored.push(1));
    assert_eq!(refused(market(), ignores).await, (4, "user-2".to_owned()));
    let may_not = |tables: &mut Tables| with(tables, 1, |me| me.may_trade = false);
    assert_eq!(refused(market(), may_not).await, (2, String::new()));
    let they_may_not = |tables: &mut Tables| with(tables, 2, |them| them.may_trade = false);
    assert_eq!(
        refused(market(), they_may_not).await,
        (4, "user-2".to_owned())
    );
}

#[tokio::test]
async fn whoever_is_trading_is_asked_no_more() {
    let world = World::open(market(), traders).await;
    let [mut one, _two] = at_the_table(&world).await;
    assert_eq!(refusal(&mut one).await, (7, String::new()));
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    assert_eq!(refusal(&mut three).await, (8, "user-2".to_owned()));
}

#[tokio::test]
async fn staff_may_anywhere_but_have_to_wait_as_well() {
    let mut house = market();
    house.trading.is_open = false;
    house.trading.pause = Duration::from_secs(10);
    let world = World::open(house, |tables| {
        traders(tables);
        with(tables, 1, |account| grant(account, "acc_trade_anywhere"));
    })
    .await;
    let [mut one, _two] = together(&world).await;
    one.say(1481, |body| body.write_i32(1)).await;
    told(
        &mut one,
        "Please wait a few seconds before you start another trade.",
    )
    .await;
}

#[tokio::test]
async fn the_staff_keep_somebody_from_trading() {
    let world = World::open(market(), |tables| {
        traders(tables);
        with(tables, 1, |account| {
            account.rank.id = 7;
            grant(account, "cmd_allow_trading");
            grant(account, "cmd_redeem");
        });
    })
    .await;
    let [mut one, mut two] = at_the_table(&world).await;
    talk(&mut one, ":redeem").await;
    told(&mut one, "You cannot do that!").await;
    both_say(&mut one, &mut two, 3863).await;
    one.until(CONFIRM).await;
    talk(&mut one, ":tradelock user-2 NO").await;
    two.until(PERKS).await;
    told(&mut one, "Trading has been disabled for user-2!").await;
    one.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut two, STOPPED).await, [1, 0]);

    for (typed, answer) in [
        (
            ":tradelock",
            "Please specify the user to enable / disable trading for.",
        ),
        (
            ":tradelock user-2",
            "Please specify if you want to enable trading for user-2.",
        ),
        (
            ":tradelock user-2 maybe",
            "Please use Yes to enable trading. Use No to disable trading.",
        ),
        (":tradelock nobody no", "Target Habbo does not exist."),
        (
            ":tradelock user-3 yes",
            "Trading has been enabled for user-3!",
        ),
    ] {
        talk(&mut one, typed).await;
        told(&mut one, answer).await;
    }
    // They are told before it is written down.
    let written = [(2, false), (3, true)].into();
    for _ in 0..500 {
        if world.change(|tables| tables.traders == written) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it is not written down");
}

#[tokio::test]
async fn nobody_lets_themselves_trade_again() {
    let world = World::open(market(), |tables| {
        traders(tables);
        tables.ranks = Ranks::new(
            [1, 7].map(|id| Rank {
                id,
                ..Rank::default()
            }),
            [].into(),
        );
        for (user, rank) in [(1, 7), (2, 1)] {
            with(tables, user, |account| {
                account.rank.id = rank;
                account.may_trade = false;
                grant(account, "cmd_allow_trading");
            });
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, ":tradelock user-2 yes").await;
    told(
        &mut two,
        "The Habbo you want to ban has a higher rank than you.",
    )
    .await;
    // Those of the highest rank answer to nobody.
    talk(&mut one, ":tradelock user-1 yes").await;
    told(&mut one, "Trading has been enabled for user-1!").await;
    world
        .wait_for(|tables| tables.traders == [(1, true)].into())
        .await;
}

#[tokio::test]
async fn whoever_is_trading_is_not_summoned_with_their_rank() {
    let world = World::open(market(), |tables| {
        traders(tables);
        tables.ranks = Ranks::new(
            [1, 7].map(|id| Rank {
                id,
                ..Rank::default()
            }),
            [].into(),
        );
        with(tables, 3, |staff| {
            staff.rank.id = 7;
            grant(staff, "cmd_summonrank");
        });
    })
    .await;
    let mut staff = world.log_in(3).await;
    staff.go_to(2).await;
    let mut four = world.log_in(4).await;
    four.so_far().await;
    let [mut one, mut two] = together(&world).await;
    one.say(1481, |body| body.write_i32(1)).await;
    one.until(BEGUN).await;
    two.until(BEGUN).await;
    talk(&mut staff, ":summonrank 0").await;
    assert_eq!(four.hear(1).await, [160]);
    for trader in [&mut one, &mut two] {
        // They may still be getting up from the door.
        let mut heard = trader.so_far().await;
        heard.retain(|&header| header != 1640);
        assert_eq!(heard, [0; 0]);
    }
}

#[tokio::test]
async fn what_lies_on_the_table_is_not_thrown_away() {
    let world = World::open(market(), traders).await;
    let [mut one, _two] = at_the_table(&world).await;
    offer(&mut one, &[1]).await;
    assert_eq!(table(&mut one).await[0].1, [1]);
    one.say(10_018, |body| {
        body.write_i32(1);
        body.write_i32(1);
    })
    .await;
    assert!(!one.so_far().await.contains(&THROWN_AWAY));
    assert_eq!(has(&mut one).await, [1, 2, 3, 4]);
}

/// The same, in a hotel that waits for whoever loses their line.
fn patient_market(waits_for: i32) -> House {
    House {
        returning: ReturnCare {
            waits_for,
            ..House::default().returning
        },
        ..market()
    }
}

/// Offers the ticket of somebody whose line has dropped, and reads until the hotel has let them back in.
async fn back(world: &World, user: i32) -> Client {
    let mut client = world.connect().await;
    client.offer(&format!("a-ticket-for-{user}")).await;
    client.until(COMES_IN).await;
    client
}

/// Has somebody lose their line, and waits until the other sees it.
async fn lose_line(client: Client, other: &mut Client) {
    drop(client);
    other.until(EFFECT).await;
}

#[tokio::test]
async fn whoever_comes_back_sees_what_is_on_the_table_by_now() {
    let world = World::open(patient_market(30), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1, 4]).await;
    offer(&mut two, &[11]).await;
    both_say(&mut one, &mut two, 3863).await;
    two.until(CONFIRM).await;
    two.so_far().await;

    lose_line(two, &mut one).await;
    one.say(1444, |_| {}).await;
    one.say(3845, |body| body.write_i32(4)).await;
    one.say(3863, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [1, 0]);
    assert_eq!(numbers(&mut one, ACCEPTED).await, [1, 1]);

    let mut two = back(&world, 2).await;
    two.until(USER_DATA).await;
    assert_eq!(numbers(&mut two, BEGUN).await, [1, 1, 2, 1]);
    let left = [(1, vec![1], 0), (2, vec![11], 0)];
    assert_eq!(table(&mut two).await, left);
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    // What they had accepted was something else, so it takes more than saying so once more.
    two.say(2760, |_| {}).await;
    one.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    two.say(3863, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [2, 1]);
    two.until(CONFIRM).await;
    both_say(&mut one, &mut two, 2760).await;
    two.until(OVER).await;
    assert_eq!(has(&mut two).await, [1, 12]);
}

#[tokio::test]
async fn whoever_comes_back_is_asked_once_more_if_both_have_accepted() {
    let world = World::open(patient_market(30), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1]).await;
    table(&mut two).await;
    two.say(3863, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [2, 1]);

    lose_line(two, &mut one).await;
    one.say(3863, |_| {}).await;
    one.until(CONFIRM).await;
    let mut two = back(&world, 2).await;
    two.until(BEGUN).await;
    assert_eq!(table(&mut two).await, [(1, vec![1], 0), (2, vec![], 0)]);
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    assert_eq!(numbers(&mut two, ACCEPTED).await, [2, 1]);
    two.until(CONFIRM).await;
    both_say(&mut one, &mut two, 2760).await;
    two.until(OVER).await;
}

#[tokio::test]
async fn whoever_comes_back_hears_how_a_trade_has_ended() {
    let world = World::open(patient_market(30), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut two, &[11]).await;
    table(&mut one).await;
    lose_line(two, &mut one).await;
    one.say(2341, |_| {}).await;
    one.until(STOPPED).await;
    let mut two = back(&world, 2).await;
    assert_eq!(numbers(&mut two, STOPPED).await, [1, 0]);
    two.until(OUT_OF_DATE).await;
    assert_eq!(has(&mut two).await, [11, 12]);

    // And the same of one that they had seen through before their line dropped.
    begin(&mut one, &mut two).await;
    offer(&mut two, &[11]).await;
    table(&mut one).await;
    both_say(&mut one, &mut two, 3863).await;
    one.until(CONFIRM).await;
    two.say(2760, |_| {}).await;
    one.until(ACCEPTED).await;
    lose_line(two, &mut one).await;
    one.say(2760, |_| {}).await;
    one.until(OVER).await;
    let mut two = back(&world, 2).await;
    two.until(WINDOW_CLOSED).await;
    two.until(OUT_OF_DATE).await;
    assert_eq!(has(&mut two).await, [12]);

    // Nobody knows whether they have heard it if that line drops as well.
    lose_line(two, &mut one).await;
    let mut two = back(&world, 2).await;
    two.until(WINDOW_CLOSED).await;
    two.until(OUT_OF_DATE).await;

    // Of what has begun since then they hear, and not of what is over.
    begin(&mut one, &mut two).await;
    lose_line(two, &mut one).await;
    let mut two = back(&world, 2).await;
    let told = two.so_far().await;
    assert!(told.contains(&BEGUN));
    assert!(!told.contains(&WINDOW_CLOSED) && !told.contains(&STOPPED));
}

#[tokio::test]
async fn whoever_comes_back_too_late_hears_how_their_trade_has_ended() {
    let world = World::open(patient_market(1), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut two, &[11]).await;
    table(&mut one).await;
    drop(two);
    assert_eq!(numbers(&mut one, STOPPED).await, [2, 0]);
    world.wait_for(|tables| !tables.online.contains(&2)).await;
    let mut two = back(&world, 2).await;
    assert_eq!(numbers(&mut two, STOPPED).await, [2, 0]);
    two.until(OUT_OF_DATE).await;
    assert_eq!(has(&mut two).await, [11, 12]);

    // Whoever was in none hears of none.
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    drop(three);
    world.wait_for(|tables| !tables.online.contains(&3)).await;
    let mut three = back(&world, 3).await;
    let told = three.so_far().await;
    assert!(!told.contains(&STOPPED) && !told.contains(&OUT_OF_DATE));
}

#[tokio::test]
async fn whoever_comes_back_hears_that_the_other_did_not() {
    let world = World::open(patient_market(2), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut two, &[11]).await;
    table(&mut one).await;
    drop(one);
    two.until(EFFECT).await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    drop(two);
    world.wait_for(|tables| !tables.online.contains(&1)).await;
    let mut two = back(&world, 2).await;
    assert_eq!(numbers(&mut two, STOPPED).await, [1, 0]);
    assert_eq!(has(&mut two).await, [11, 12]);
}

#[tokio::test]
async fn whoever_takes_back_their_yes_has_taken_back_that_it_was_for_good() {
    let world = World::open(market(), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &[1]).await;
    table(&mut two).await;
    one.say(3863, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    two.say(3863, |_| {}).await;
    one.until(CONFIRM).await;
    one.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [2, 1]);
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    // The other has the window open again, and whoever had confirmed does not want it any more.
    two.say(1444, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [2, 0]);
    one.say(1444, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 0]);
    both_say(&mut two, &mut one, 3863).await;
    two.until(CONFIRM).await;
    two.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [2, 1]);
    assert!(!two.so_far().await.contains(&OVER));
    assert_eq!(has(&mut one).await, [1, 2, 3, 4], "it is all still theirs");
    one.say(2760, |_| {}).await;
    two.until(OVER).await;
}

#[tokio::test]
async fn whoever_comes_back_has_to_confirm_what_they_are_asked_again() {
    let world = World::open(patient_market(30), traders).await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut two, &[11]).await;
    table(&mut one).await;
    both_say(&mut one, &mut two, 3863).await;
    two.until(CONFIRM).await;
    one.until(CONFIRM).await;
    two.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut one, ACCEPTED).await, [2, 1]);
    lose_line(two, &mut one).await;
    let mut two = back(&world, 2).await;
    two.until(CONFIRM).await;
    one.say(2760, |_| {}).await;
    assert_eq!(numbers(&mut two, ACCEPTED).await, [1, 1]);
    assert!(!two.so_far().await.contains(&OVER));
    two.say(2760, |_| {}).await;
    two.until(OVER).await;
}

#[tokio::test]
async fn an_offer_of_any_size_is_shown_or_not_taken() {
    // As many things as somebody may offer, with as much written on each as the database holds.
    let ids: Vec<i32> = (100..1600).collect();
    // And more than any database holds of a piece.
    let huge: Vec<i32> = (2000..2080).collect();
    let world = World::open(market(), |tables| {
        traders(tables);
        for &id in &ids {
            let mut item = sample::stored(id, 1);
            item.state = "x".repeat(1024);
            tables.furniture.insert(id, item);
        }
        for &id in &huge {
            let mut item = sample::stored(id, 2);
            item.state = "x".repeat(60_000);
            tables.furniture.insert(id, item);
        }
    })
    .await;
    let [mut one, mut two] = at_the_table(&world).await;
    offer(&mut one, &ids).await;
    let [(_, seen, _), _] = table(&mut two).await;
    assert_eq!(seen.len(), 1500);

    offer(&mut two, &[11]).await;
    table(&mut two).await;
    offer(&mut two, &huge).await;
    let [_, (_, left, _)] = table(&mut two).await;
    assert_eq!(left, [11], "whoever offers it sees that it is not taken");
    table(&mut one).await;
    table(&mut one).await;
    assert!(!one.so_far().await.contains(&OFFERS));
    // It is still theirs to give.
    offer(&mut two, &huge[..1]).await;
    let [_, (_, seen, _)] = table(&mut one).await;
    assert_eq!(seen, [11, 2000]);
}
