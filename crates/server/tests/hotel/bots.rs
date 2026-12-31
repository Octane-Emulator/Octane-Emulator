//! Having bots, and what becomes of them.

use std::time::Duration;

use octane_game::BotId;
use octane_game::room::bot::{Serve, Trade};
use octane_protocol::PacketReader;
use octane_server::bot::Visitor;
use octane_server::chat::Word;
use octane_server::room::Standing;
use octane_server::store::Store;
use octane_server::{House, sample};

use crate::memory::{Tables, Visit};
use crate::people::*;
use crate::world::{Client, World, number};

const REMOVED: u16 = 233;
const USERS: u16 = 374;
const REFUSED: u16 = 639;
const ADDED: u16 = 1352;
const SETTING: u16 = 1618;
const USER_LEFT: u16 = 2661;
const BOTS: u16 = 3086;
const OUT_OF_DATE: u16 = 3151;
const ALERT: u16 = 3801;
const NAME_CHANGED: u16 = 2182;

/// The usual rooms, and bots 5 and 6 of user 1, of which 6 is in their room 1.
fn two_bots(tables: &mut Tables) {
    rooms(tables);
    tables.lodge(sample::bot(5, 1), 0, 0, 0);
    tables.lodge(sample::bot(6, 1), 1, 1, 1);
}

/// The same, and user 1 holds these permissions.
fn two_bots_and(permissions: &'static [&'static str]) -> impl FnOnce(&mut Tables) {
    move |tables| {
        two_bots(tables);
        with(tables, 1, |account| {
            for permission in permissions {
                grant(account, permission);
            }
        });
    }
}

async fn put_down(client: &mut Client, bot: i32, x: i32, y: i32) {
    client
        .say(1592, |body| {
            for number in [bot, x, y] {
                body.write_i32(number);
            }
        })
        .await;
}

async fn pick_up(client: &mut Client, bot: i32) {
    client.say(3323, |body| body.write_i32(-bot)).await;
}

/// Has a bot changed, once the last change is long enough ago.
async fn teach(client: &mut Client, bot: i32, skill: i32, data: &str) {
    tokio::time::sleep(Duration::from_millis(210)).await;
    client
        .say(2624, |body| {
            body.write_i32(-bot);
            body.write_i32(skill);
            body.write_string(data).unwrap();
        })
        .await;
}

/// The numbers of every bot somebody has, as their client is told.
async fn inventory(client: &mut Client) -> Vec<i32> {
    client.say(3848, |_| {}).await;
    listed(&client.until(BOTS).await)
}

fn listed(told: &[u8]) -> Vec<i32> {
    let mut body = PacketReader::new(told);
    (0..body.read_i32().unwrap())
        .map(|_| {
            let id = body.read_i32().unwrap();
            // Name, motto, gender and figure.
            for _ in 0..4 {
                body.read_string().unwrap();
            }
            id
        })
        .collect()
}

#[tokio::test]
async fn people_have_the_bots_that_are_theirs_and_in_no_room() {
    let world = World::with(two_bots).await;
    assert_eq!(inventory(&mut world.log_in(1).await).await, [5]);
    assert_eq!(inventory(&mut world.log_in(2).await).await, [0; 0]);
}

#[tokio::test]
async fn a_bot_goes_into_a_room_and_comes_back() {
    let world = World::with(two_bots).await;
    let [mut one, mut two] = together(&world).await;

    put_down(&mut one, 5, 2, 2).await;
    let told = two.until(USERS).await;
    let mut body = PacketReader::new(&told);
    let told = (body.read_i32().unwrap(), body.read_i32().unwrap());
    assert_eq!(told, (1, -5), "everybody sees it");
    assert_eq!(number(&one.until(REMOVED).await), 5);
    let lodger = world.lodged(5, 1, |_| true).await;
    assert_eq!((lodger.position.x, lodger.position.y), (2, 2));
    assert_eq!(inventory(&mut one).await, [0; 0]);

    // It is theirs no longer to put down.
    put_down(&mut one, 5, 1, 2).await;
    assert!(!one.so_far().await.contains(&USERS));
    // Nor is it anybody's to pick up.
    pick_up(&mut two, 5).await;
    assert!(!two.so_far().await.contains(&USER_LEFT));

    pick_up(&mut one, 5).await;
    two.until(USER_LEFT).await;
    assert_eq!(number(&one.until(ADDED).await), 5);
    world.lodged(5, 0, |_| true).await;
    assert_eq!(inventory(&mut one).await, [5]);
}

#[tokio::test]
async fn a_bot_that_cannot_go_there_stays_with_its_owner() {
    let world = World::with(two_bots).await;
    let mut one = world.log_in(1).await;
    // There is no room to put it in.
    put_down(&mut one, 5, 2, 2).await;
    one.go_to(1).await;

    put_down(&mut one, 5, 1, 1).await;
    assert_eq!(number(&one.until(REFUSED).await), 3, "there is one already");
    assert_eq!(inventory(&mut one).await, [5]);
    put_down(&mut one, 5, 2, 2).await;
    one.until(REMOVED).await;
}

#[tokio::test]
async fn some_may_put_down_more_bots_than_others_and_anywhere() {
    let world = World::open(
        {
            let mut house = careful();
            house.bots.per_room = 1;
            house
        },
        |tables| {
            two_bots(tables);
            tables.lodge(sample::bot(7, 2), 0, 0, 0);
            tables.lodge(sample::bot(8, 3), 0, 0, 0);
            with(tables, 2, |account| {
                grant(account, "acc_placefurni");
                grant(account, "acc_unlimited_bots");
            });
            with(tables, 3, |account| grant(account, "acc_unlimited_bots"));
        },
    )
    .await;
    let [mut one, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;

    put_down(&mut one, 5, 2, 2).await;
    assert_eq!(number(&one.until(REFUSED).await), 2, "there are enough");
    put_down(&mut three, 8, 2, 2).await;
    assert!(!three.so_far().await.contains(&REMOVED), "not in this room");
    put_down(&mut two, 7, 2, 2).await;
    assert_eq!(number(&two.until(REMOVED).await), 7);
}

#[tokio::test]
async fn a_bot_goes_back_to_its_owner_whoever_picks_it_up() {
    let world = World::with(|tables| {
        two_bots(tables);
        with(tables, 2, |account| grant(account, "acc_placefurni"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    pick_up(&mut two, 6).await;
    assert_eq!(number(&one.until(ADDED).await), 6);
    assert_eq!(inventory(&mut one).await, [5, 6]);
    assert!(!two.so_far().await.contains(&ADDED));
}

#[tokio::test]
async fn nobody_takes_back_more_bots_than_they_may_keep() {
    let limited = || {
        let mut house = careful();
        house.bots.per_person = 1;
        house
    };
    let world = World::open(limited(), two_bots).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    pick_up(&mut one, 6).await;
    assert_eq!(
        text(&mut one, ALERT).await,
        "You can't buy or pickup anymore bots until you place some, the maximum amount of bots \
         you are allowed is 1."
    );
    put_down(&mut one, 5, 2, 2).await;
    one.until(REMOVED).await;
    pick_up(&mut one, 6).await;
    one.until(ADDED).await;

    let world = World::open(limited(), two_bots_and(&["acc_unlimited_bots"])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    pick_up(&mut one, 6).await;
    one.until(ADDED).await;
}

#[tokio::test]
async fn bots_taken_back_at_once_count_from_the_first() {
    let mut house = careful();
    house.bots.per_person = 2;
    let world = World::open(house, |tables| {
        two_bots(tables);
        for bot in 7..16 {
            tables.lodge(sample::bot(bot, 1), 1, 2, 1);
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // One that is not there leaves room for another as soon as that is known.
    pick_up(&mut one, 99).await;
    assert_eq!(inventory(&mut one).await, [5]);
    tokio::time::sleep(Duration::from_millis(100)).await;
    one.say_of_each(3323, (6..16).map(|bot: i32| -bot)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let told = one.so_far().await;
    assert_eq!(inventory(&mut one).await, [5, 6]);
    assert_eq!(told.iter().filter(|&&told| told == ALERT).count(), 9);
}

#[tokio::test]
async fn a_bot_is_moved_and_stays_there() {
    let world = World::with(two_bots).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(9498, |body| {
        for number in [-6, 2, 2, 4] {
            body.write_i32(number);
        }
    })
    .await;
    world
        .lodged(6, 1, |lodger| {
            (lodger.position.x, lodger.position.y) == (2, 2)
        })
        .await;
}

#[tokio::test]
async fn whoever_runs_the_room_makes_something_of_a_bot() {
    let world = World::open(careful(), |tables| {
        two_bots(tables);
        with(tables, 1, |account| account.figure = "hd-9".to_owned());
        let has_rights = Standing {
            has_rights: true,
            ..Standing::default()
        };
        tables.standings.insert((1, 2), has_rights);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            hides: true,
            ..Word::default()
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;

    // Having rights is not enough, and nobody tells them what would be wrong with the name.
    teach(&mut two, 6, 5, "Mine").await;
    teach(&mut two, 6, 5, "").await;
    assert!(!two.so_far().await.contains(&REFUSED));
    teach(&mut one, 6, 5, "Beppe").await;
    let changed = one.until(NAME_CHANGED).await;
    let mut body = PacketReader::new(&changed);
    // Whose number, which a bot has none of, and which unit.
    body.read_i32().unwrap();
    body.read_i32().unwrap();
    assert_eq!(body.read_string().unwrap(), "Beppe");

    teach(&mut one, 6, 1, "").await;
    teach(&mut one, 6, 2, "Oh <b>Darn</b>\rCiao;#;true;#;1;#;false").await;
    teach(&mut one, 6, 9, "I say &lt;b&gt;darn").await;
    let lodger = world
        .lodged(6, 1, |lodger| !lodger.bot.motto.is_empty())
        .await;
    let bot = lodger.bot;
    assert_eq!(bot.name, "Beppe");
    assert_eq!(bot.figure, "hd-9");
    assert_eq!(bot.motto, "I say bobba");
    assert_eq!(bot.patter.lines, ["Oh bobba", "Ciao"]);
    assert!(bot.patter.is_spoken);
    assert_eq!(bot.patter.every, 5, "it takes its time");

    // The client asks how it is before it offers to change it.
    one.say(1986, |body| {
        body.write_i32(-6);
        body.write_i32(5);
    })
    .await;
    let told = one.until(SETTING).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(
        (body.read_i32().unwrap(), body.read_i32().unwrap()),
        (-6, 5)
    );
    assert_eq!(body.read_string().unwrap(), "Beppe");
}

#[tokio::test]
async fn a_bot_does_not_go_by_every_name() {
    let world = World::open(careful(), |tables| {
        two_bots(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for name in ["", "  ", "<Beppe", "Beppe>", "Darned", "a-long-long-name"] {
        teach(&mut one, 6, 5, name).await;
        assert_eq!(number(&one.until(REFUSED).await), 4, "{name:?}");
    }
    teach(&mut one, 6, 5, "a-long-long-nam").await;
    one.until(NAME_CHANGED).await;

    // A motto that is too long is not cut, but not taken either.
    teach(&mut one, 6, 9, &"x".repeat(39)).await;
    teach(&mut one, 6, 9, &"y".repeat(38)).await;
    let lodger = world
        .lodged(6, 1, |lodger| !lodger.bot.motto.is_empty())
        .await;
    assert_eq!(lodger.bot.motto, "y".repeat(38));
}

#[tokio::test]
async fn whoever_may_write_any_word_does_so_in_a_motto_only() {
    let world = World::open(careful(), |tables| {
        two_bots_and(&["acc_chat_no_filter"])(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    teach(&mut one, 6, 2, "darn;#;false;#;7;#;false").await;
    teach(&mut one, 6, 9, "darn").await;
    let lodger = world
        .lodged(6, 1, |lodger| !lodger.bot.motto.is_empty())
        .await;
    assert_eq!(lodger.bot.motto, "darn");
    assert_eq!(lodger.bot.patter.lines, ["bobba"]);
}

fn bar(tables: &mut Tables) {
    rooms(tables);
    let mut bot = sample::bot(6, 1);
    bot.trade = Trade::Barkeeper;
    tables.lodge(bot, 1, 1, 1);
    tables.serves.push(Serve {
        word: "tea".to_owned(),
        item: 1,
    });
}

#[tokio::test]
async fn a_barkeeper_has_what_the_hotel_says() {
    const HAND_ITEM: u16 = 1474;
    let world = World::with(|tables| {
        bar(tables);
        with(tables, 1, |account| grant(account, "cmd_update_bots"));
        let served = ("bots.butler.given", "Ecco, %username%");
        tables
            .texts
            .insert(served.0.to_owned(), served.1.to_owned());
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "some tea please").await;
    assert_eq!(heard(&mut one).await, "some tea please");
    one.until(HAND_ITEM).await;
    assert_eq!(heard(&mut one).await, "Ecco, user-1");

    world.change(|tables| tables.serves[0].word = "coffee".to_owned());
    talk(&mut one, ":update_bots").await;
    told(&mut one, "Updated bots!").await;
    talk(&mut one, "more tea").await;
    assert_eq!(heard(&mut one).await, "more tea");
    talk(&mut one, "then coffee").await;
    assert_eq!(heard(&mut one).await, "then coffee");
    assert_eq!(heard(&mut one).await, "Ecco, user-1", "and only then");
}

/// A house whose doormen say the whole date.
fn dated() -> House {
    let mut house = careful();
    "Europe/Rome".clone_into(&mut house.timezone);
    house
}

fn door(tables: &mut Tables) {
    rooms(tables);
    let mut bot = sample::bot(6, 1);
    bot.trade = Trade::Doorman;
    tables.lodge(bot, 1, 1, 1);
    with(tables, 1, |account| account.last_here = 1_000);
}

#[tokio::test]
async fn a_doorman_tells_who_has_called() {
    let world = World::open(dated(), |tables| {
        door(tables);
        // The fifth of July 2026, a quarter past nine in the evening in London.
        for (user, came_at) in [(3, 999), (4, 1_783_282_507), (1, 1_783_282_600)] {
            tables.visits.push(Visit {
                room: 1,
                user,
                came_at,
                left_at: 0,
            });
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(
        heard(&mut one).await,
        "There were 1 visits since the last time you were away. If you want me to tell them say \
         Yes"
    );
    talk(&mut one, "yes").await;
    assert_eq!(heard(&mut one).await, "yes");
    assert_eq!(
        heard(&mut one).await,
        "Last 1 visits were: \ruser-4 at 2026-07-05 22:15"
    );
}

#[tokio::test]
async fn a_doorman_says_that_nobody_has_called() {
    let world = World::open(dated(), door).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(
        heard(&mut one).await,
        "There were no visitors when you were away."
    );
}

#[tokio::test]
async fn comings_and_goings_are_written_down() {
    let world = World::with(rooms).await;
    let before = now();
    let [mut one, mut two] = together(&world).await;
    two.go_to(2).await;
    one.until(USER_LEFT).await;
    let (store, ..) = tokio::join!(world.close(), one.farewell(), two.farewell());

    let callers = store.visitors(1, 1, before).unwrap();
    let names: Vec<&str> = callers.iter().map(|v: &Visitor| v.name.as_str()).collect();
    assert_eq!(names, ["user-2"]);
    let visits = store.tables.lock().unwrap().visits.clone();
    // Every room writes down its own, and none waits for another.
    let mut where_and_who: Vec<_> = visits.iter().map(|v| (v.room, v.user)).collect();
    where_and_who.sort_unstable();
    assert_eq!(where_and_who, [(1, 1), (1, 2), (2, 2)]);
    for visit in visits {
        assert!(visit.came_at >= before, "{visit:?}");
        assert!(visit.left_at >= visit.came_at, "it is over: {visit:?}");
    }
}

#[tokio::test]
async fn the_bots_of_a_room_are_listed_for_those_with_rights() {
    let world = World::with(|tables| {
        two_bots_and(&["cmd_bots"])(tables);
        with(tables, 2, |account| grant(account, "cmd_bots"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":bots").await;
    assert_eq!(
        text(&mut one, ALERT).await,
        "Total: 1\r<b>Bot</b>: bot-6 <b>ID</b>: 6"
    );
    talk(&mut two, ":bots").await;
    assert_eq!(heard(&mut one).await, ":bots", "it is only said");
}

#[tokio::test]
async fn bots_are_held_and_let_go() {
    const STATUS: u16 = 1640;
    let world = World::with(|tables| {
        rooms(tables);
        let mut bot = sample::bot(6, 1);
        bot.roams = true;
        tables.lodge(bot, 1, 1, 1);
        for user in [1, 2] {
            with(tables, user, |account| grant(account, "cmd_freeze_bots"));
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, ":freezebots").await;
    told(&mut two, "You cannot do that!").await;
    talk(&mut one, ":freezebots").await;
    told(&mut one, "Bots are now frozen.").await;
    // It takes the step it is on, if any, and no other.
    tokio::time::sleep(Duration::from_millis(1600)).await;
    one.so_far().await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(!one.so_far().await.contains(&STATUS));
    talk(&mut one, ":freezebots").await;
    told(&mut one, "Bots can now walk through your room.").await;
}

#[tokio::test]
async fn somebody_hears_no_more_of_bots() {
    let world = World::with(bar).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, ":mutebots").await;
    told(&mut two, "You are now ignoring bots.").await;
    talk(&mut one, "tea").await;
    assert_eq!(heard(&mut one).await, "tea");
    assert!(heard(&mut one).await.contains("user-1"));
    assert_eq!(heard(&mut two).await, "tea");
    assert!(!two.so_far().await.contains(&TALK), "nothing from the bot");

    talk(&mut two, ":mutebots").await;
    told(&mut two, "You are no longer ignoring bots.").await;
    talk(&mut one, "tea").await;
    assert_eq!(heard(&mut two).await, "tea");
    assert!(heard(&mut two).await.contains("user-1"));
    let book = world.book(4).await;
    assert_eq!(book[2..], ["2 ignores bots: true", "2 ignores bots: false"]);
}

#[tokio::test]
async fn bots_are_done_away_with_once_somebody_means_it() {
    let world = World::with(two_bots_and(&["cmd_empty_bots"])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for unsure in [":emptybots", ":emptybots yes", ":emptybots user-1"] {
        talk(&mut one, unsure).await;
        told(
            &mut one,
            "This will remove all bots from your inventory. Type :emptybots Yes to continue!",
        )
        .await;
    }
    assert_eq!(inventory(&mut one).await, [5]);

    // Those of others are not for everybody.
    talk(&mut one, ":emptybots Yes user-2").await;
    told(&mut one, "You cannot do that!").await;

    talk(&mut one, ":emptybots Yes").await;
    one.until(OUT_OF_DATE).await;
    assert_eq!(listed(&one.until(BOTS).await), [0; 0]);
    told(&mut one, "Bots inventory cleared!").await;
    let (store, _) = tokio::join!(world.close(), one.farewell());
    let left: Vec<BotId> = store.tables.lock().unwrap().bots.keys().copied().collect();
    assert_eq!(
        left,
        [BotId::new(6)],
        "the one in the room is not theirs to lose"
    );
}

#[tokio::test]
async fn staff_do_away_with_the_bots_of_others() {
    let world = World::with(|tables| {
        two_bots(tables);
        with(tables, 1, |account| {
            account.rank.id = 7;
            grant(account, "cmd_empty_bots");
            grant(account, "acc_empty_others");
        });
        with(tables, 2, |account| {
            grant(account, "cmd_empty_bots");
            grant(account, "acc_empty_others");
        });
        tables.lodge(sample::bot(7, 2), 0, 0, 0);
        tables.texts.insert(
            "commands.succes.cmd_empty_bots.cleared".to_owned(),
            "%username% has none".to_owned(),
        );
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    // Nothing is done away with before it is known what there is.
    assert_eq!(inventory(&mut two).await, [7]);
    talk(&mut one, ":emptybots Yes nobody").await;
    told(&mut one, "Target Habbo does not exist or is not online.").await;
    talk(&mut one, ":emptybots Yes USER-2").await;
    assert_eq!(listed(&two.until(BOTS).await), [0; 0]);
    told(&mut one, "user-2 has none").await;
    assert_eq!(inventory(&mut one).await, [5]);

    talk(&mut two, ":emptybots Yes user-1").await;
    told(
        &mut two,
        "The Habbo you want to ban has a higher rank than you.",
    )
    .await;
}

#[tokio::test]
async fn bots_nobody_could_look_up_are_looked_up_again() {
    let world = World::with(|tables| {
        two_bots(tables);
        tables.refuses_inventories = true;
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // It is not known what is theirs, so nothing of it can be put anywhere.
    put_down(&mut one, 5, 2, 2).await;
    assert!(!one.so_far().await.contains(&USERS));
    world.change(|tables| tables.refuses_inventories = false);
    assert_eq!(inventory(&mut one).await, [5]);
}

#[tokio::test]
async fn frank_answers_with_what_the_hotel_has_written_down() {
    let world = World::with(|tables| {
        rooms(tables);
        let mut bot = sample::bot(6, 1);
        bot.trade = Trade::Escort;
        tables.lodge(bot, 1, 1, 1);
        with(tables, 1, |account| grant(account, "cmd_update_bots"));
        tables.answers = vec![("movie; film".to_owned(), "Casablanca.\r\n".to_owned())];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "Which film?").await;
    assert_eq!(heard(&mut one).await, "Which film?");
    assert_eq!(heard(&mut one).await, "Casablanca.");

    world.change(|tables| tables.answers[0].1 = "None.".to_owned());
    talk(&mut one, ":update_bots").await;
    told(&mut one, "Updated bots!").await;
    talk(&mut one, "A movie!").await;
    assert_eq!(heard(&mut one).await, "A movie!");
    assert_eq!(heard(&mut one).await, "None.");
}
