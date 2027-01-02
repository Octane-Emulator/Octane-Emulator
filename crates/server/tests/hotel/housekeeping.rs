//! What staff do from their own window.

use octane_protocol::{PacketReader, PacketWriter};
use octane_server::account::{Grant, Rank, Ranks};
use octane_server::likeness::Kind;
use octane_server::likeness::records::Likeness;
use octane_server::navigator::Category;
use octane_server::purse::{Currency, Purse};
use octane_server::room::Access;
use octane_server::sample;

use crate::commons::{self, shared};
use crate::creator;
use crate::links::{lights_up, linked};
use crate::memory::Tables;
use crate::people::{
    WHISPER, careful, grant, heard, line, now, rooms, talk, text, together, whisper, with,
};
use crate::world::{Client, World, number};

const HOTEL_VIEW: u16 = 122;
const PERMISSIONS: u16 = 411;
const MUTED: u16 = 826;
const CLOSING: u16 = 1050;
const HOTEL_ALERT: u16 = 2030;
const CLOSED: u16 = 2771;
const ROOM_CHANGED: u16 = 3297;
const NOT_LET_IN: u16 = 3728;
const ALERT: u16 = 3801;
const WIRED_RULES: u16 = 5102;
const CITIZEN: u16 = 9200;
const RESULT: u16 = 9201;
const ROOM: u16 = 9202;
const ROOMS: u16 = 9203;
const OVERVIEW: u16 = 9204;
const LOG: u16 = 9205;
const SHEET: u16 = 9206;
const MAINTENANCE: u16 = 9207;

/// The highest rank there is, the one that may use the window without that, and everybody's.
const HIGHEST: i32 = 7;
const HELPER: i32 = 5;
const FIRST: i32 = 1;

const EVERYTHING: [&str; 14] = [
    "acc_housekeeping",
    "acc_hk_users",
    "acc_hk_rooms",
    "acc_hk_economy",
    "acc_hk_bans",
    "acc_hk_hotel",
    "acc_hk_permissions",
    "acc_hk_view_private",
    "acc_hk_profile_images",
    "cmd_maintenance",
    "cmd_filterword",
    "cmd_update_permissions",
    "cmd_update_texts",
    "cmd_update_items",
];

/// The usual rooms and users up to 9. User 1 is of the highest rank, 8 helps, and both may do everything
/// that it takes a permission for.
fn staffed(tables: &mut Tables) {
    rooms(tables);
    ranked(tables);
}

/// The ranks of all these.
fn ranked(tables: &mut Tables) {
    let rank = |id, name: &str| {
        let mut rank = Rank {
            id,
            name: name.to_owned(),
            ..Rank::default()
        };
        if id > FIRST {
            let held = EVERYTHING.map(|permission| (permission.to_owned(), Grant::Held));
            rank.permissions.extend(held);
        }
        rank
    };
    let ranks = [(FIRST, "User"), (HELPER, "Helper"), (HIGHEST, "Boss")];
    let ranks = ranks.map(|(id, name)| rank(id, name));
    for user in 1..=9 {
        tables.ranks_of.insert(user, FIRST);
    }
    let [_, helper, boss] = &ranks;
    for (user, rank) in [(1, boss), (8, helper)] {
        tables.ranks_of.insert(user, rank.id);
        with(tables, user, |account| account.rank = rank.clone());
    }
    tables.ranks = Ranks::new(ranks, [(102, HIGHEST)].into());
    tables.permit("acc_housekeeping", &[HELPER, HIGHEST]);
    tables.permit("cmd_update_permissions", &[HIGHEST]);
    tables.permit("cmd_sit", &[FIRST]);
}

/// What came of something: what it was, whether it was done, a number, and what is said of it.
type Outcome = (String, bool, i32, String);

fn outcome(body: &[u8]) -> Outcome {
    let mut body = PacketReader::new(body);
    (
        body.read_string().unwrap().into_owned(),
        body.read_bool().unwrap(),
        body.read_i32().unwrap(),
        body.read_string().unwrap().into_owned(),
    )
}

/// Has somebody do something in the window, and says what came of it.
async fn order(client: &mut Client, header: u16, write: impl FnOnce(&mut PacketWriter)) -> Outcome {
    client.say(header, write).await;
    outcome(&client.until(RESULT).await)
}

fn done(action: &str, number: i32) -> Outcome {
    (action.to_owned(), true, number, String::new())
}

fn refused(action: &str, why: &str) -> Outcome {
    let why = format!("housekeeping.error.{why}");
    (action.to_owned(), false, 0, why)
}

/// Somebody, a text and a number.
fn about(user: i32, text: &'static str, numbers: &'static [i32]) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        body.write_i32(user);
        body.write_string(text).unwrap();
        for number in numbers {
            body.write_i32(*number);
        }
    }
}

fn these(numbers: &'static [i32]) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        for number in numbers {
            body.write_i32(*number);
        }
    }
}

/// Which sheet, of what, and whether nothing is to be covered.
fn sheet(name: &'static str, target: i32, reveals: bool) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        body.write_string(name).unwrap();
        body.write_i32(target);
        body.write_i32(i32::from(reveals));
    }
}

/// What is on a sheet: the columns and the rows, or why there is none.
async fn read(client: &mut Client) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let body = client.until(SHEET).await;
    let mut body = PacketReader::new(&body);
    body.read_string().unwrap();
    body.read_i32().unwrap();
    let is_there = body.read_bool().unwrap();
    let why = body.read_string().unwrap().into_owned();
    if !is_there {
        return Err(why);
    }
    let columns = body.read_i32().unwrap();
    let columns: Vec<String> = (0..columns)
        .map(|_| body.read_string().unwrap().into_owned())
        .collect();
    let rows = body.read_i32().unwrap();
    let rows = (0..rows)
        .map(|_| {
            let row = columns.iter();
            row.map(|_| body.read_string().unwrap().into_owned())
                .collect()
        })
        .collect();
    Ok((columns, rows))
}

fn has(tables: &Tables, what: &str) -> bool {
    tables.watch_book.iter().any(|line| line.contains(what))
}

#[tokio::test]
async fn the_window_is_for_those_who_may_use_it_and_each_part_of_it() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        with(tables, 3, |account| grant(account, "acc_housekeeping"));
    })
    .await;
    let mut nobody = world.log_in(2).await;
    let denied = refused("housekeeping.denied", "no_permission");
    assert_eq!(order(&mut nobody, 9101, these(&[1])).await, denied);
    // This one may use it, but may not do anything with people.
    let mut some = world.log_in(3).await;
    assert_eq!(order(&mut some, 9101, these(&[1])).await, denied);
    some.say(9122, |_| {}).await;
    let body = some.until(OVERVIEW).await;
    assert_eq!(number(&body), 2, "that many are here");

    // While it is locked, only those of the highest rank may.
    let mut helper = world.log_in(8).await;
    let mut boss = world.log_in(1).await;
    let lock = |is_on| move |body: &mut PacketWriter| body.write_bool(is_on);
    assert_eq!(
        order(&mut helper, 9132, lock(true)).await,
        refused("hotel.lockdown", "rank_too_high")
    );
    assert_eq!(
        order(&mut boss, 9132, lock(true)).await,
        done("hotel.lockdown", 1)
    );
    assert_eq!(
        order(&mut helper, 9123, these(&[5])).await,
        refused("housekeeping.denied", "lockdown")
    );
    boss.say(9123, these(&[5000])).await;
    boss.until(LOG).await;
    world
        .wait_for(|tables| {
            has(tables, "housekeeping.lockdown=1")
                && has(tables, "user-1 hotel.lockdown.on: ip=203.0.113.7")
                && has(tables, "reads 500 of the log")
        })
        .await;
}

#[tokio::test]
async fn somebody_is_looked_up_by_name_and_by_number() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        with(tables, 2, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 90)]);
        });
        with(tables, 4, |_| ());
    })
    .await;
    let mut boss = world.log_in(1).await;
    let _two = world.log_in(2).await;
    let look = |body: &[u8]| {
        let mut body = PacketReader::new(body);
        if !body.read_bool().unwrap() {
            return None;
        }
        let user = body.read_i32().unwrap();
        for _ in 0..3 {
            body.read_string().unwrap();
        }
        body.read_i32().unwrap();
        let rank = body.read_string().unwrap().into_owned();
        let is_here = body.read_bool().unwrap();
        body.read_i32().unwrap();
        let credits = body.read_i32().unwrap();
        body.read_i32().unwrap();
        body.read_i32().unwrap();
        let mail = body.read_string().unwrap().into_owned();
        let address = body.read_string().unwrap().into_owned();
        Some((user, rank, is_here, credits, mail, address))
    };
    let called =
        |name: &'static str| move |body: &mut PacketWriter| body.write_string(name).unwrap();
    boss.say(9100, called(" user-2 ")).await;
    let body = boss.until(CITIZEN).await;
    let here = look(&body).unwrap();
    assert_eq!((here.0, here.2, here.3), (2, true, 90));
    assert_eq!(here.5, "203.0.x.x");

    boss.say(9101, these(&[4])).await;
    let body = boss.until(CITIZEN).await;
    let away = look(&body).unwrap();
    assert_eq!((away.0, away.2, away.3), (4, false, 0));
    assert_eq!(away.5, "10.1.x.x");
    assert!(!away.4.contains("somebody"), "{}", away.4);

    tokio::time::sleep(std::time::Duration::from_millis(520)).await;
    boss.say(9100, called("nobody")).await;
    assert_eq!(look(&boss.until(CITIZEN).await), None);
}

#[tokio::test]
async fn people_are_muted_shown_away_and_cut_off() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        with(tables, 3, |account| grant(account, "acc_unkickable"));
    })
    .await;
    let mut helper = world.log_in(8).await;
    let [mut boss, mut two] = together(&world).await;
    let _three = world.log_in(3).await;

    assert_eq!(
        order(&mut helper, 9104, about(2, "Enough", &[5])).await,
        done("user.mute", 2)
    );
    assert_eq!(text(&mut two, ALERT).await, "Enough");
    talk(&mut two, "what?").await;
    assert!(number(&two.until(MUTED).await) > 290);

    for (user, why) in [
        (1, "rank_too_high"),
        (3, "target_unkickable"),
        (4, "user_offline"),
        (0, "invalid_input"),
    ] {
        assert_eq!(
            order(&mut helper, 9105, about(user, "Out", &[])).await,
            refused("user.kick", why)
        );
        tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    }
    assert_eq!(
        order(&mut boss, 9105, about(2, "", &[])).await,
        done("user.kick", 2)
    );
    two.until(HOTEL_VIEW).await;
    assert_eq!(
        order(&mut boss, 9106, about(2, "Bye", &[])).await,
        done("user.disconnect", 2)
    );
    let (heard, _) = two.farewell().await;
    assert!(heard.contains(&ALERT));
    world
        .wait_for(|tables| {
            has(
                tables,
                "user-8 user.mute: minutes=5 reason=Enough ip=203.0.113.7",
            ) && has(tables, "user-1 user.disconnect: reason=Bye")
        })
        .await;
}

#[tokio::test]
async fn a_ban_is_given_and_lifted() {
    let world = World::open(careful(), staffed).await;
    let mut helper = world.log_in(8).await;
    let mut two = world.log_in(2).await;
    assert_eq!(
        order(&mut helper, 9102, about(1, "Mine", &[2])).await,
        refused("user.ban", "rank_too_high")
    );
    tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    assert_eq!(
        order(&mut helper, 9102, about(2, "Rude", &[2])).await,
        done("user.ban", 2)
    );
    two.farewell().await;
    assert_eq!(
        order(&mut helper, 9103, these(&[3])).await,
        done("user.unban", 3)
    );
    assert_eq!(
        order(&mut helper, 9127, these(&[104])).await,
        done("ban.revoke", 104)
    );
    tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    assert_eq!(
        order(&mut helper, 9103, these(&[4])).await,
        refused("user.unban", "no_active_ban")
    );
    assert_eq!(
        order(&mut helper, 9127, these(&[101])).await,
        refused("ban.revoke", "rank_too_high")
    );
    world
        .wait_for(|tables| {
            has(tables, "2 banned by account by 8 for 7200, Rude")
                && has(tables, "user-3 unbanned by 8 of 4")
                && has(tables, "user.unban: username=user-3")
                && has(tables, "ban 104 is lifted")
        })
        .await;
}

#[tokio::test]
async fn a_rank_is_given_for_good_or_for_a_while() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        let ranks = tables.ranks.iter().cloned().map(|mut rank| {
            if rank.id == HELPER {
                let every_room = ("acc_anyroomowner".to_owned(), Grant::Held);
                rank.permissions.extend([every_room]);
            }
            rank
        });
        tables.ranks = Ranks::new(ranks.collect::<Vec<_>>(), [(102, HIGHEST)].into());
        // User 3 had a rank for a while that is over since before the hotel opened.
        tables.ranks_of.insert(3, HELPER);
        tables.temporary_ranks.insert(3, (100, FIRST));
    })
    .await;
    let mut boss = world.log_in(1).await;
    let mut helper = world.log_in(8).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(
        order(&mut boss, 9107, these(&[2, HELPER, 600])).await,
        done("user.set_rank", 2)
    );
    two.until(PERMISSIONS).await;
    // Every room is as good as theirs with that, and so is the one they are in.
    two.until(339).await;
    assert_eq!(creator::rules(&two.until(WIRED_RULES).await).2, [true; 3]);
    let (rank, term) = world.change(|tables| (tables.ranks_of[&2], tables.temporary_ranks[&2]));
    assert_eq!((rank, term.1), (HELPER, FIRST));
    assert!((now() + 590..=now() + 600).contains(&term.0));

    for (wish, why) in [
        (&[2, HELPER, 0], "rank_too_high"),
        (&[1, FIRST, 0], "rank_too_high"),
        (&[4, 3, 0], "rank_not_found"),
        (&[4, FIRST, -1], "invalid_input"),
    ] {
        assert_eq!(
            order(&mut helper, 9107, these(wish)).await,
            refused("user.set_rank", why)
        );
        tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    }
    // Nobody but user 1 can say who may do what.
    assert_eq!(
        order(&mut boss, 9107, these(&[1, HELPER])).await,
        refused("user.set_rank", "lockout")
    );
}

#[tokio::test]
async fn a_password_is_told_only_to_whoever_asked_for_it() {
    let world = World::open(careful(), staffed).await;
    let mut boss = world.log_in(1).await;
    let mut other = world.log_in(4).await;
    let (action, is_done, user, password) = order(&mut boss, 9109, these(&[4])).await;
    assert_eq!((&*action, is_done, user), ("user.reset_password", true, 4));
    assert_eq!(password.len(), 12);
    world
        .wait_for(|tables| has(tables, "user.reset_password: password_reset=1"))
        .await;
    world.change(|tables| {
        assert!(has(tables, "4 $2a$10$"));
        assert!(!has(tables, &password));
    });
    let (told, _): (Vec<u16>, _) = other.farewell().await;
    assert_eq!(
        told.last(),
        Some(&4000),
        "whoever was in with the old one is shown out"
    );
    tokio::time::sleep(std::time::Duration::from_millis(2020)).await;
    let (_, is_done, user, own) = order(&mut boss, 9109, these(&[1])).await;
    assert_eq!(
        (is_done, user, own.len()),
        (true, 1, 12),
        "and can still read their own"
    );
}

#[tokio::test]
async fn whoever_gets_another_password_while_their_line_is_down_does_not_come_back_with_the_old_ticket()
 {
    let mut house = careful();
    house.returning.waits_for = 30;
    let world = World::open(house, staffed).await;
    let mut boss = world.log_in(1).await;
    drop(world.log_in(4).await);
    let is_back = |tables: &Tables| tables.tickets.contains_key("a-ticket-for-4");
    world.wait_for(is_back).await;
    let (_, is_done, ..) = order(&mut boss, 9109, these(&[4])).await;
    assert!(is_done);
    world.wait_for(|tables| !tables.online.contains(&4)).await;
    world.wait_for(|tables| !is_back(tables)).await;
}

#[tokio::test]
async fn people_get_money_furniture_and_the_club() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        tables.catalogue.push(sample::article(12));
    })
    .await;
    let mut boss = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    assert_eq!(
        order(&mut boss, 9117, these(&[2, 50])).await,
        done("user.give_credits", 2)
    );
    assert_eq!(text(&mut two, 3475).await, "50.0");
    // Somebody who is not here gets it as well.
    assert_eq!(
        order(&mut boss, 9118, these(&[4, 5, 7])).await,
        done("user.give_currency_5", 4)
    );
    assert_eq!(
        order(&mut boss, 9119, these(&[2, 12, 500])).await,
        done("user.grant_item", 2)
    );
    assert_eq!(
        order(&mut boss, 9120, these(&[2, 3])).await,
        done("user.set_hc", 2)
    );
    two.until(PERMISSIONS).await;
    world
        .wait_for(|tables| has(tables, "2 gets 100 of 12") && has(tables, "days=3 expire="))
        .await;
    world.change(|tables| {
        assert_eq!((tables.has(2, -1), tables.has(4, 5)), (50, 7));
        assert!(tables.memberships[&2].runs(now()));
        let booking = tables.bookings.first().unwrap();
        assert_eq!(
            (booking.by, &*booking.reason),
            (Some(1), "housekeeping.user.give_credits")
        );
    });
    tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    assert_eq!(
        order(&mut boss, 9120, these(&[2, 0])).await,
        done("user.set_hc", 2)
    );
    two.until(PERMISSIONS).await;
    world.change(|tables| assert!(!tables.memberships[&2].runs(now() + 1)));
    assert_eq!(
        order(&mut boss, 9117, these(&[40, 50])).await,
        refused("user.give_credits", "db_failed")
    );
}

#[tokio::test]
async fn a_room_is_looked_up_and_set() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        tables.directory.categories.push(Category {
            id: 3,
            min_rank: 1,
            caption: String::new(),
            saved_as: String::new(),
            max_users: 100,
            order: 1,
        });
        tables.rooms.get_mut(&2).unwrap().name = "Garden".to_owned();
    })
    .await;
    let [mut boss, mut two] = together(&world).await;
    boss.say(9110, these(&[1])).await;
    let body = boss.until(ROOM).await;
    assert!(PacketReader::new(&body).read_bool().unwrap());
    boss.say(9111, |body| {
        body.write_string("Gar").unwrap();
        body.write_bool(false);
        body.write_i32(500);
    })
    .await;
    assert_eq!(number(&boss.until(ROOMS).await), 1);

    let wish = |name: &'static str, category| {
        move |body: &mut PacketWriter| {
            body.write_i32(1);
            body.write_string(name).unwrap();
            body.write_string("A place").unwrap();
            for number in [30, category, 2, 1] {
                body.write_i32(number);
            }
            body.write_string("cosy").unwrap();
        }
    };
    assert_eq!(
        order(&mut boss, 9124, wish("Hall", 3)).await,
        done("room.settings", 1)
    );
    two.until(ROOM_CHANGED).await;
    world.change(|tables| {
        let room = &tables.rooms[&1];
        assert_eq!(
            (&*room.name, room.max_users, room.trade_mode),
            ("Hall", 30, 2)
        );
        assert_eq!(room.tags, ["cosy"]);
    });
    tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    assert_eq!(
        order(&mut boss, 9124, wish("Hall", 4)).await,
        refused("room.settings", "invalid_category")
    );
    let shut = |body: &mut PacketWriter| {
        body.write_i32(1);
        body.write_bool(false);
    };
    assert_eq!(order(&mut boss, 9112, shut).await, done("room.close", 1));
    world.change(|tables| assert_eq!(tables.rooms[&1].access, Access::Doorbell));
}

#[tokio::test]
async fn a_link_is_not_heard_any_more_in_a_room_that_is_handed_to_somebody_else() {
    let world = World::open(careful(), |tables| {
        linked(tables);
        ranked(tables);
        tables.standing(3, 1).has_rights = false;
        tables.rooms.get_mut(&3).unwrap().owner_id = 1;
    })
    .await;
    let mut seven = world.log_in(7).await;
    seven.go_to(3).await;
    let mut other = world.log_in(9).await;
    other.go_to(1).await;
    assert!(lights_up(&mut other).await);
    assert_eq!(line(&mut seven, WHISPER).await.0, "heard: hi there");

    let mut boss = world.log_in(1).await;
    let handed_over = order(&mut boss, 9115, these(&[3, 7])).await;
    assert_eq!(handed_over, done("room.transfer", 3));
    // Whoever is told that it is theirs is told so a moment before word has gone round.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    seven.so_far().await;
    assert!(lights_up(&mut other).await);
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(!seven.so_far().await.contains(&WHISPER));
}

/// Has a room be somebody's, once it is long enough after the last.
async fn hand_over(boss: &mut Client, room: i32, owner: i32) {
    tokio::time::sleep(std::time::Duration::from_millis(2020)).await;
    let to = |body: &mut PacketWriter| {
        body.write_i32(room);
        body.write_i32(owner);
    };
    assert_eq!(order(boss, 9115, to).await, done("room.transfer", room));
}

#[tokio::test]
async fn rooms_go_by_each_other_only_as_long_as_they_are_of_the_same_owner() {
    let world = World::open(careful(), |tables| {
        shared(tables);
        ranked(tables);
    })
    .await;
    let mut boss = world.log_in(1).await;
    boss.go_to(1).await;
    assert_eq!(commons::told(&mut boss).await, "0 closed");
    // The other room is not open, so somebody else has to say that it has changed hands.
    hand_over(&mut boss, 3, 2).await;
    assert_eq!(commons::told(&mut boss).await, "0 as it was");
    hand_over(&mut boss, 3, 1).await;
    assert_eq!(commons::told(&mut boss).await, "0 closed");

    // It says so itself while it is open, and so does one that goes by others.
    let mut seven = world.log_in(7).await;
    seven.go_to(3).await;
    hand_over(&mut boss, 3, 2).await;
    assert_eq!(commons::told(&mut boss).await, "0 as it was");
    hand_over(&mut boss, 1, 2).await;
    assert_eq!(commons::told(&mut boss).await, "0 closed");
}

#[tokio::test]
async fn a_room_is_muted_handed_over_and_deleted() {
    let world = World::open(careful(), staffed).await;
    let [mut boss, mut two] = together(&world).await;
    let mut helper = world.log_in(8).await;
    assert_eq!(
        order(&mut helper, 9113, these(&[1, 5])).await,
        refused("room.mute", "rank_too_high")
    );
    assert_eq!(
        order(&mut boss, 9113, these(&[1, 5])).await,
        done("room.mute", 1)
    );
    talk(&mut two, "nobody hears this").await;
    whisper(&mut boss, "user-2 psst").await;
    assert_eq!(line(&mut two, WHISPER).await.0, "psst");
    tokio::time::sleep(std::time::Duration::from_millis(1020)).await;
    order(&mut boss, 9113, these(&[1, 0])).await;
    talk(&mut two, "but this").await;
    assert_eq!(heard(&mut boss).await, "but this");

    assert_eq!(
        order(&mut boss, 9115, these(&[1, 2])).await,
        done("room.transfer", 1)
    );
    // Those who own a room are told so, and that they say who sets its boxes.
    two.until(339).await;
    assert_eq!(creator::rules(&two.until(WIRED_RULES).await).2, [true; 3]);
    world.change(|tables| assert_eq!(tables.rooms[&1].owner_id, 2));
    assert_eq!(
        order(&mut boss, 9116, these(&[1])).await,
        done("room.delete", 1)
    );
    two.until(HOTEL_VIEW).await;
    world
        .wait_for(|tables| {
            !tables.rooms.contains_key(&1) && has(tables, "room.delete: roomId=1 owner=user-2")
        })
        .await;
    assert_eq!(
        order(&mut boss, 9114, these(&[1])).await,
        refused("room.kick_all", "room_not_found")
    );
}

#[tokio::test]
async fn everybody_is_shown_out_of_a_room_but_those_who_never_are() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        with(tables, 3, |account| grant(account, "acc_unkickable"));
    })
    .await;
    let [mut boss, mut two] = together(&world).await;
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    assert_eq!(
        order(&mut boss, 9114, these(&[1])).await,
        done("room.kick_all", 1)
    );
    two.until(HOTEL_VIEW).await;
    for stays in [&mut boss, &mut three] {
        let heard = stays.so_far().await;
        assert!(!heard.contains(&HOTEL_VIEW), "{heard:?}");
    }
    world
        .wait_for(|tables| has(tables, "user-1 room.kick_all: roomId=1"))
        .await;
}

#[tokio::test]
async fn an_alert_reaches_those_it_is_for() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        with(tables, 3, |account| {
            account.preferences.blocks_alerts = true;
        });
    })
    .await;
    let [mut boss, mut two] = together(&world).await;
    let _three = world.log_in(3).await;
    let alert = |whom: &'static str| {
        move |body: &mut PacketWriter| {
            body.write_string("Hello").unwrap();
            body.write_string(whom).unwrap();
        }
    };
    for (whom, reached) in [("", 2), ("user:user-2", 1), ("room:1", 2)] {
        assert_eq!(
            order(&mut boss, 9121, alert(whom)).await,
            done("hotel.alert", reached)
        );
        assert_eq!(text(&mut two, HOTEL_ALERT).await, "Hello\r\n-user-1");
        tokio::time::sleep(std::time::Duration::from_millis(2020)).await;
    }
    assert_eq!(
        order(&mut boss, 9121, alert("room:2")).await,
        refused("hotel.alert", "room_not_active")
    );
    world
        .wait_for(|tables| has(tables, "hotel.alert.room: reached=2 message=Hello"))
        .await;
}

#[tokio::test]
async fn sheets_cover_what_is_nobodys_business() {
    let world = World::open(careful(), staffed).await;
    let mut boss = world.log_in(1).await;
    let pause = async |client: &mut Client, name, target, reveals| {
        tokio::time::sleep(std::time::Duration::from_millis(520)).await;
        client.say(9125, sheet(name, target, reveals)).await;
        read(client).await
    };
    let (columns, rows) = pause(&mut boss, "hotel.online", 0, false).await.unwrap();
    assert_eq!(columns.last().unwrap(), "since");
    assert_eq!(rows[0][..3], ["1", "user-1", "Boss"]);
    assert_eq!(rows[0][5], "203.0.x.x");
    let (_, rows) = pause(&mut boss, "hotel.bans", 0, true).await.unwrap();
    assert_eq!(rows[0][7], "10.1.2.3");
    let (columns, rows) = pause(&mut boss, "user.private", 4, false).await.unwrap();
    assert_eq!(columns, ["ip_login", "ip_register", "email"]);
    assert_eq!(rows, [["10.1.2.3", "10.1.2.4", "somebody@example.com"]]);
    let (columns, rows) = pause(&mut boss, "hotel.permissions", 0, false)
        .await
        .unwrap();
    assert_eq!(
        columns[3..],
        ["rank:1:1:0:User", "rank:5:1:0:Helper", "rank:7:1:1:Boss"]
    );
    assert_eq!(rows[0], ["acc_housekeeping", "", "2", "0", "1", "1"]);
    let (columns, rows) = pause(&mut boss, "user.punishments", 4, false)
        .await
        .unwrap();
    assert_eq!((columns.len(), rows.len()), (1, 1));
    let why = pause(&mut boss, "user.private", 40, false).await;
    assert_eq!(why, Err("housekeeping.error.user_not_found".to_owned()));
    for (name, target) in [("user.chat", 0), ("user.shoes", 3)] {
        let why = pause(&mut boss, name, target, false).await;
        assert_eq!(
            why,
            Err("housekeeping.error.invalid_input".to_owned()),
            "{name}"
        );
    }
    world
        .wait_for(|tables| {
            has(tables, "user.view_private: list=user.private")
                && has(tables, "user.view_private: list=hotel.bans")
        })
        .await;
}

#[tokio::test]
async fn words_permissions_and_notes_are_changed() {
    let world = World::open(careful(), staffed).await;
    let mut boss = world.log_in(1).await;
    let mut helper = world.log_in(8).await;
    let words = |texts: [&'static str; 3]| {
        move |body: &mut PacketWriter| {
            for text in texts {
                body.write_string(text).unwrap();
            }
        }
    };
    assert_eq!(
        order(&mut boss, 9129, words(["add", "rude", ""])).await,
        done("hotel.wordfilter.add", 0)
    );
    assert_eq!(
        order(&mut helper, 9129, words(["remove", "unknown", ""])).await,
        refused("hotel.wordfilter.remove", "word_not_found")
    );

    let permit = |name: &'static str, rank, value| {
        move |body: &mut PacketWriter| {
            body.write_string(name).unwrap();
            body.write_i32(rank);
            body.write_i32(value);
        }
    };
    let set = "hotel.permission.set";
    assert_eq!(
        order(&mut boss, 9130, permit("cmd_sit", HELPER, 2)).await,
        done(set, 0)
    );
    for (name, rank, value, why) in [
        ("cmd_sit", HIGHEST, 1, "rank_too_high"),
        ("cmd_sit", FIRST, 1, "no_permission"),
        ("cmd_fly", FIRST, 1, "invalid_input"),
    ] {
        assert_eq!(
            order(&mut helper, 9130, permit(name, rank, value)).await,
            refused(set, why)
        );
        tokio::time::sleep(std::time::Duration::from_millis(320)).await;
    }
    assert_eq!(
        order(
            &mut boss,
            9130,
            permit("cmd_update_permissions", HIGHEST, 0)
        )
        .await,
        refused(set, "lockout")
    );

    let note = |action: &'static str, user, note, text: &'static str| {
        move |body: &mut PacketWriter| {
            body.write_string(action).unwrap();
            body.write_i32(user);
            body.write_i32(note);
            body.write_string(text).unwrap();
        }
    };
    assert_eq!(
        order(&mut boss, 9131, note("add", 2, 0, "Watch out")).await,
        done("user.note.add", 0)
    );
    assert_eq!(
        order(&mut helper, 9131, note("delete", 2, 1, "")).await,
        refused("user.note.delete", "note_not_yours")
    );
    world
        .wait_for(|tables| {
            has(tables, "rude is read as bobba")
                && has(tables, "hotel.wordfilter.add: word=rude replacement=bobba")
                && has(tables, "user-1 notes about 2: Watch out")
                && has(tables, "user.note.add: note_length=9")
        })
        .await;
}

#[tokio::test]
async fn what_the_hotel_goes_by_is_read_again() {
    let world = World::open(careful(), staffed).await;
    let mut boss = world.log_in(1).await;
    let what = |what: &'static str| move |body: &mut PacketWriter| body.write_string(what).unwrap();
    for (name, expected) in [
        ("texts", done("hotel.reload.texts", 0)),
        (
            "wordfilter",
            refused("hotel.reload.wordfilter", "no_permission"),
        ),
        ("items", done("hotel.reload.items", 0)),
        ("walls", refused("hotel.reload.walls", "reload_unknown")),
    ] {
        assert_eq!(order(&mut boss, 9126, what(name)).await, expected);
        tokio::time::sleep(std::time::Duration::from_millis(2020)).await;
    }
}

/// What is to be done about the hotel being closed, what is said of it, and in how many minutes.
fn close(
    action: &'static str,
    message: &'static str,
    minutes: i32,
) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        body.write_string(action).unwrap();
        body.write_string(message).unwrap();
        body.write_i32(minutes);
    }
}

/// Whether the hotel is closed, and whether it is said when it will be.
async fn closed(client: &mut Client) -> (bool, bool) {
    let body = client.until(MAINTENANCE).await;
    let mut body = PacketReader::new(&body);
    let is_on = body.read_bool().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    (is_on, body.read_i32().unwrap() > 0)
}

#[tokio::test]
async fn the_hotel_closes_and_opens_again() {
    let world = World::open(careful(), staffed).await;
    let mut boss = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let pause = || tokio::time::sleep(std::time::Duration::from_millis(1020));
    let start = "hotel.maintenance.start";
    assert_eq!(
        order(&mut boss, 9128, close("start", "", 10)).await,
        done(start, 0)
    );
    assert_eq!(closed(&mut boss).await, (false, true));
    assert_eq!(number(&two.until(CLOSING).await), 10);
    pause().await;
    order(&mut boss, 9128, close("cancel", "", 0)).await;
    assert_eq!(closed(&mut boss).await, (false, false));
    pause().await;
    assert_eq!(
        order(&mut boss, 9128, close("cancel", "", 0)).await,
        refused("hotel.maintenance.cancel", "no_countdown")
    );

    pause().await;
    boss.say(9128, close("start", "", 0)).await;
    // Whoever has the rank for it stays, and is told as well.
    boss.until(CLOSED).await;
    assert_eq!(outcome(&boss.until(RESULT).await), done(start, 0));
    assert_eq!(closed(&mut boss).await, (true, false));
    let (heard, _) = two.farewell().await;
    assert!(heard.contains(&CLOSED));

    let mut three = world.connect().await;
    world.change(|tables| with(tables, 3, |_| ()));
    three.offer("a-ticket-for-3").await;
    three.until(NOT_LET_IN).await;
    let mut helper = world.let_in(8).await;
    helper.until(CLOSED).await;

    pause().await;
    order(&mut boss, 9128, close("disable", "", 0)).await;
    assert_eq!(closed(&mut boss).await, (false, false));
    world.log_in(4).await;
    world
        .wait_for(|tables| {
            has(tables, "hotel.maintenance.enabled=1") && has(tables, "hotel.maintenance.enabled=0")
        })
        .await;
}

#[tokio::test]
async fn whether_the_hotel_is_closed_may_be_typed() {
    let world = World::open(careful(), staffed).await;
    let [mut boss, mut two] = together(&world).await;
    talk(&mut boss, ":maintenance").await;
    let said = line(&mut boss, WHISPER).await.0;
    assert!(
        said.starts_with("Maintenance mode is OFF (min rank 5): "),
        "{said}"
    );
    talk(&mut boss, ":maintenance on New rooms").await;
    let said = line(&mut boss, WHISPER).await.0;
    assert_eq!(
        said,
        "Maintenance mode enabled. Only rank 5+ can log in now."
    );
    // Nobody is sent home for it.
    talk(&mut two, "still here").await;
    assert_eq!(heard(&mut boss).await, "still here");
    let mut three = world.connect().await;
    world.change(|tables| with(tables, 3, |_| ()));
    three.offer("a-ticket-for-3").await;
    assert_eq!(text(&mut three, ALERT).await, "New rooms");
}

#[tokio::test]
async fn a_picture_on_a_profile_is_taken_down() {
    let world = World::open(careful(), |tables| {
        staffed(tables);
        for (id, user) in [(1, 2), (2, 1)] {
            tables.wall.all.push(Likeness {
                id,
                user,
                kind: Kind::Banner,
                file: format!("{user}_banner_0123456789abcdef.jpg"),
                made: 1,
            });
        }
    })
    .await;
    let mut helper = world.log_in(8).await;
    let remove = |picture: i32, bars: bool| {
        move |body: &mut PacketWriter| {
            body.write_i32(picture);
            body.write_bool(bars);
        }
    };
    let action = "profile_image.remove";
    let unknown = order(&mut helper, 9133, remove(3, true)).await;
    assert_eq!(unknown, refused(action, "invalid_input"));
    // Pictures cannot be taken faster than one in half a second.
    let pause = std::time::Duration::from_millis(600);
    tokio::time::sleep(pause).await;
    let theirs = order(&mut helper, 9133, remove(2, true)).await;
    assert_eq!(theirs, refused(action, "rank_too_high"));
    tokio::time::sleep(pause).await;
    let taken = order(&mut helper, 9133, remove(1, true)).await;
    assert_eq!(taken, done(action, 1));
    let (left, is_barred) = world.change(|tables| {
        let wall = &tables.wall;
        (wall.all.len(), wall.shown[&2].is_barred)
    });
    assert_eq!((left, is_barred), (1, true));
    world
        .wait_for(|tables| has(tables, "picture=1 block=1"))
        .await;
}
