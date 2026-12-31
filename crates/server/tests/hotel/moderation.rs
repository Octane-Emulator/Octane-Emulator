//! Looking after the hotel.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::{Kind as Sort, Mount};
use octane_protocol::{PacketReader, PacketWriter};
use octane_server::house::House;
use octane_server::moderation::records::Sanction;
use octane_server::moderation::{
    Appeal, Condition, Handling, Heading, Kind, Line, Manual, Preset, Step, Ticket, Topic,
};
use octane_server::sample;

use crate::guilds::{ask, enter, house};
use crate::memory::Tables;
use crate::people::{grant, now, rooms, with};
use crate::world::{World, number};

const WITHDRAWN: u16 = 77;
const EVIDENCE: u16 = 607;
const CLOSED: u16 = 934;
const OPEN_CALLS: u16 = 1121;
const ROOM: u16 = 1333;
const UNHEARD: u16 = 1651;
const WARNING: u16 = 1683;
const STANDING: u16 = 2221;
const RESULT: u16 = 2335;
const TOOL: u16 = 2696;
const DUE: u16 = 2782;
const DOSSIER: u16 = 2866;
const TAKEN_BY: u16 = 3150;
const GONE: u16 = 3192;
const TICKET: u16 = 3609;
const CALL_TAKEN: u16 = 3635;
const ALERT: u16 = 3801;
const CAUTION: u16 = 1890;
const DISMISSED: u16 = 4000;
const BANNED: u16 = 9471;

/// As long as a client has to wait before it does the next thing to somebody.
const PAUSE: Duration = Duration::from_millis(2020);

/// Users 8 and 9 look after the hotel. Topic 1 is theirs, and 2 is answered by itself.
fn watched(tables: &mut Tables) {
    rooms(tables);
    for user in [8, 9] {
        with(tables, user, |account| {
            account.rank.id = 7;
            grant(account, "acc_supporttool");
            grant(account, "acc_modtool_ticket_q");
        });
    }
    let topic = |id, handling| Topic {
        id,
        name: format!("topic-{id}"),
        handling,
        reply: "Thank you".to_owned(),
        preset: 5,
    };
    tables.manual = Manual {
        presets: vec![Heading {
            id: 1,
            name: "Usual".to_owned(),
            under: vec![Preset {
                id: 5,
                name: "Quiet for a while".to_owned(),
                message: "Be quiet".to_owned(),
                mute: 2,
                ..Preset::default()
            }],
        }],
        topics: vec![Heading {
            id: 1,
            name: "Behaviour".to_owned(),
            under: vec![topic(1, Handling::Moderators), topic(2, Handling::Ignore)],
        }],
        steps: ["ALERT", "MUTE", "BAN"]
            .iter()
            .zip(1..)
            .map(|(kind, level)| Step {
                level,
                kind: (*kind).to_owned(),
                hours: 3,
                probation: 30,
            })
            .collect(),
        ..Manual::default()
    };
}

/// A hotel where it gets worse for whoever does not learn.
fn strict() -> House {
    let mut house = house();
    house.watch.has_steps = true;
    house
}

/// A call for help about a user in room 3.
fn report(user: i32, topic: i32) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        body.write_string("Help me").unwrap();
        for number in [topic, user, 3, 1, user] {
            body.write_i32(number);
        }
        body.write_string("a rude word").unwrap();
    }
}

/// Something that is to be done to somebody, because of ticket 1.
fn order(user: i32) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        body.write_i32(user);
        body.write_string("Enough").unwrap();
        body.write_i32(1);
        body.write_i32(1);
    }
}

/// Whether what a moderator wanted was done.
fn is_done(body: &[u8]) -> bool {
    let mut body = PacketReader::new(body);
    body.read_i32().unwrap();
    body.read_bool().unwrap()
}

fn text(body: &[u8]) -> String {
    PacketReader::new(body).read_string().unwrap().into_owned()
}

#[tokio::test]
async fn a_call_for_help_is_taken_looked_into_and_closed() {
    let world = World::open(house(), |tables| {
        watched(tables);
        tables.said = vec![Line {
            at: now(),
            user: 2,
            name: "user-2".to_owned(),
            text: "a rude word".to_owned(),
            is_marked: false,
        }];
    })
    .await;
    let mut caller = world.log_in(7).await;
    let mut one = world.log_in(8).await;
    let mut other = world.log_in(9).await;

    caller.say(1691, report(2, 1)).await;
    let taken = caller.until(CALL_TAKEN).await;
    let mut taken = PacketReader::new(&taken);
    assert_eq!(taken.read_i32().unwrap(), 0);
    assert_eq!(taken.read_string().unwrap(), "Thank you");
    assert_eq!(number(&one.until(TICKET).await), 1);
    other.until(TICKET).await;

    // Nobody calls twice for help while nobody has come.
    caller.say(1691, report(2, 1)).await;
    assert_eq!(number(&caller.until(OPEN_CALLS).await), 1);

    ask(&mut one, 15, &[1, 1]).await;
    one.until(DUE).await;
    ask(&mut other, 15, &[1, 1]).await;
    other.until(TAKEN_BY).await;
    ask(&mut one, 211, &[1]).await;
    let evidence = one.until(EVIDENCE).await;
    assert_eq!(evidence.last(), Some(&1), "the line is marked");

    // Somebody else's ticket is not theirs to close.
    ask(&mut other, 2067, &[3, 1, 1]).await;
    ask(&mut one, 2067, &[3, 1, 1]).await;
    assert_eq!(number(&caller.until(CLOSED).await), 0);
    assert_eq!(text(&one.until(GONE).await), "1");
    world
        .wait_for(|tables| {
            let call = &tables.calls[0];
            call.condition == Condition::Closed && call.is_acted_on && call.moderator.0 == 8
        })
        .await;
}

#[tokio::test]
async fn whoever_needs_no_help_any_more_says_so() {
    let world = World::open(house(), watched).await;
    let mut caller = world.log_in(7).await;
    caller.say(1691, report(-1, 1)).await;
    caller.until(CALL_TAKEN).await;
    ask(&mut caller, 3605, &[]).await;
    caller.until(WITHDRAWN).await;
    world
        .wait_for(|tables| {
            let call = &tables.calls[0];
            call.kind == Kind::ROOM && call.condition == Condition::Closed && !call.is_acted_on
        })
        .await;
}

#[tokio::test]
async fn nobody_who_is_muted_calls_for_help() {
    let world = World::open(house(), |tables| {
        watched(tables);
        with(tables, 7, |account| account.chat.muted_until = now() + 600);
    })
    .await;
    let mut caller = world.log_in(7).await;
    caller.say(1691, report(2, 1)).await;
    caller.until(UNHEARD).await;
}

#[tokio::test]
async fn whoever_asks_for_what_is_not_theirs_is_reported_to_moderators() {
    let world = World::open(house(), |tables| {
        watched(tables);
        tables.texts.insert(
            "scripter.warning.userinfo".to_owned(),
            "%username% is nosy".to_owned(),
        );
    })
    .await;
    let mut nosy = world.log_in(7).await;
    let mut staff = world.log_in(8).await;
    ask(&mut nosy, 3295, &[2]).await;
    staff.until(TICKET).await;
    let call = world.change(|tables| tables.calls[0].clone());
    assert_eq!(call.kind, Kind::AUTOMATIC);
    assert_eq!(call.sender, (0, "Scripter".to_owned()));
    assert_eq!(call.reported.0, 7);
    assert_eq!(call.text, "user-7 is nosy");

    ask(&mut staff, 3295, &[2]).await;
    assert_eq!(number(&staff.until(DOSSIER).await), 2);
}

#[tokio::test]
async fn a_moderator_mutes_warns_and_bans() {
    let world = World::open(house(), watched).await;
    let mut guest = world.log_in(7).await;
    let mut staff = world.log_in(8).await;

    staff.say(229, order(7)).await;
    assert_eq!(text(&guest.until(ALERT).await), "Enough");
    assert!(is_done(&staff.until(RESULT).await));

    // Nobody who is not here hears a warning, but they are muted for when they come.
    tokio::time::sleep(PAUSE).await;
    staff.say(229, order(3)).await;
    assert!(!is_done(&staff.until(RESULT).await));
    staff.say(1945, order(3)).await;
    assert!(is_done(&staff.until(RESULT).await));

    // A colleague is left alone.
    tokio::time::sleep(PAUSE).await;
    world.change(|tables| tables.ranks_of.insert(9, 7));
    staff.say(1945, order(9)).await;
    assert!(!is_done(&staff.until(RESULT).await));

    tokio::time::sleep(PAUSE).await;
    staff
        .say(2766, |body| {
            body.write_i32(7);
            body.write_string("Out").unwrap();
            body.write_i32(1);
            body.write_i32(3);
            body.write_bool(false);
        })
        .await;
    assert!(is_done(&staff.until(RESULT).await));
    guest.until(BANNED).await;
    assert_eq!(number(&guest.until(DISMISSED).await), 1);
    world
        .wait_for(|tables| {
            let book = &tables.watch_book;
            [
                "7 by 8: ALERT for 0 hours, Enough",
                "3 muted for 3600",
                "3 by 8: MUTE for 1 hours, Enough",
                "7 banned by account by 8 for 64800, Out",
                "7: one more of Bans",
            ]
            .iter()
            .all(|wanted| book.iter().any(|noted| noted == wanted))
        })
        .await;
}

#[tokio::test]
async fn it_gets_worse_for_whoever_does_not_learn() {
    let world = World::open(strict(), |tables| {
        watched(tables);
        tables.calls = vec![Ticket {
            id: 1,
            moderator: (8, "user-8".to_owned()),
            condition: Condition::Picked,
            ..Ticket::new(
                Kind::NORMAL,
                (6, "user-6".to_owned()),
                (7, "user-7".to_owned()),
                now(),
            )
        }];
        let before = Sanction {
            id: 1,
            level: 1,
            ..Sanction::default()
        };
        tables.sanctions.push((7, before));
    })
    .await;
    let mut guest = world.log_in(7).await;
    let mut staff = world.log_in(8).await;
    ask(&mut staff, 2717, &[1, 0, 0]).await;
    // They were warned before, so now they are muted.
    assert_eq!(text(&guest.until(ALERT).await), "Be quiet");
    assert!(is_done(&staff.until(RESULT).await));
    staff.until(GONE).await;
    ask(&mut guest, 2746, &[]).await;
    guest.until(STANDING).await;
    let (_, last) = world.change(|tables| tables.sanctions.last().unwrap().clone());
    assert_eq!((last.level, last.is_mute), (2, true));
    assert_eq!(last.reason, "Be quiet");
}

#[tokio::test]
async fn without_steps_only_whoever_has_nothing_against_them_hears_so() {
    let world = World::open(World::house(), |tables| {
        watched(tables);
        with(tables, 7, |_| {});
        with(tables, 6, |account| account.may_trade = false);
        with(tables, 5, |account| account.chat.muted_until = now() + 600);
        with(tables, 4, |account| account.chat.muted_until = now() - 600);
    })
    .await;
    // A mute that is over does not count.
    for user in [7, 4] {
        let mut guest = world.log_in(user).await;
        ask(&mut guest, 2746, &[]).await;
        let told = guest.until(STANDING).await;
        let mut told = PacketReader::new(&told);
        assert!(!told.read_bool().unwrap() && !told.read_bool().unwrap());
        assert_eq!(told.read_string().unwrap(), "ALERT");
        assert_eq!(
            (told.read_i32().unwrap(), told.read_i32().unwrap()),
            (0, 30)
        );
        assert_eq!(told.read_string().unwrap(), "cfh.reason.EMPTY");
    }
    for user in [5, 6] {
        let mut guest = world.log_in(user).await;
        ask(&mut guest, 2746, &[]).await;
        assert!(!guest.so_far().await.contains(&STANDING), "{user}");
    }
}

#[tokio::test]
async fn whoever_comes_in_still_has_what_was_done_to_them() {
    let world = World::open(strict(), |tables| {
        watched(tables);
        let long_ago = Sanction {
            id: 1,
            level: 1,
            counts_until: 100,
            trade_locked_until: 100,
            is_mute: true,
            muted_until: 100,
            ..Sanction::default()
        };
        with(tables, 7, |account| {
            account.may_trade = false;
            account.sanctions = vec![long_ago.clone()];
        });
        tables.sanctions.push((7, long_ago));
        let lately = Sanction {
            id: 2,
            level: 1,
            counts_until: now() + 600,
            ..Sanction::default()
        };
        with(tables, 6, |account| account.sanctions = vec![lately]);
    })
    .await;
    let mut on_probation = world.log_in(6).await;
    on_probation.until(STANDING).await;
    let _free = world.log_in(7).await;
    world
        .wait_for(|tables| {
            let (_, last) = &tables.sanctions[0];
            (last.counts_until, last.trade_locked_until, last.muted_until) == (0, 0, 0)
                && tables.traders.get(&7) == Some(&true)
        })
        .await;
}

#[tokio::test]
async fn a_moderator_locks_renames_and_empties_a_room() {
    let world = World::open(house(), |tables| {
        watched(tables);
        tables.ranks_of.insert(1, 1);
    })
    .await;
    let [mut staff, mut guest] = enter(&world, [8, 7]).await;
    let room = world.change(|tables| tables.rooms.values().map(|room| room.id).min().unwrap());
    ask(&mut staff, 707, &[room]).await;
    assert_eq!(number(&staff.until(ROOM).await), room);
    staff
        .say(3842, |body| {
            body.write_i32(1);
            body.write_string("Behave").unwrap();
        })
        .await;
    assert_eq!(text(&guest.until(WARNING).await), "Behave");
    ask(&mut staff, 3260, &[room, 1, 1, 0]).await;
    world
        .wait_for(|tables| tables.rooms[&room].name == "Inappropriate to hotel management.")
        .await;
}

#[tokio::test]
async fn moderators_have_their_tool_from_when_they_come_in() {
    let world = World::open(house(), watched).await;
    let mut staff = world.let_in(8).await;
    assert_eq!(number(&staff.until(TOOL).await), 0);
}

#[tokio::test]
async fn a_word_that_is_to_be_reported_is() {
    let mut house = crate::people::careful();
    house.watch.reports_forgery = false;
    let world = World::open(house, |tables| {
        watched(tables);
        tables.words.push(octane_server::chat::Word {
            text: "scam".to_owned(),
            is_reported: true,
            ..octane_server::chat::Word::default()
        });
    })
    .await;
    let [mut staff, mut guest] = enter(&world, [8, 7]).await;
    guest
        .say(1314, |body| {
            body.write_string("a scam").unwrap();
            body.write_i32(0);
            body.write_i32(-1);
        })
        .await;
    staff.until(TICKET).await;
    let call = world.change(|tables| tables.calls[0].clone());
    assert_eq!(call.sender.1, "Automatic WordFilter");
    assert_eq!((call.reported.0, &*call.text), (7, "a scam"));
}

#[tokio::test]
async fn what_somebody_appeals_against_is_back_with_the_moderators() {
    let world = World::open(house(), watched).await;
    let mut caller = world.log_in(7).await;
    let mut staff = world.log_in(8).await;
    caller.say(1691, report(2, 1)).await;
    staff.until(TICKET).await;
    ask(&mut staff, 15, &[1, 1]).await;
    // It is of no use, they say.
    ask(&mut staff, 2067, &[1, 1, 1]).await;
    assert_eq!(number(&caller.until(CLOSED).await), 1);
    staff.until(GONE).await;

    ask(&mut caller, 3063, &[1]).await;
    let back = staff.until(TICKET).await;
    assert_eq!(number(&back), 1);
    assert!(String::from_utf8_lossy(&back).contains("[Appeal] Help me"));
    // It does not keep them from calling for help about something else.
    tokio::time::sleep(PAUSE).await;
    caller.say(1691, report(3, 1)).await;
    assert_eq!(number(&staff.until(TICKET).await), 2);

    ask(&mut staff, 15, &[1, 1]).await;
    ask(&mut staff, 2067, &[3, 1, 1]).await;
    staff.until(GONE).await;
    world
        .wait_for(|tables| {
            let call = &tables.calls[0];
            (call.condition, call.appeal) == (Condition::Closed, Appeal::Heeded)
        })
        .await;
}

/// User 7 is banned for ever by user 8, in this way.
async fn banned_for_ever(way: i32, machine: &'static str) -> World {
    let world = World::open(house(), watched).await;
    let mut guest = world.log_in(7).await;
    guest
        .say(2490, |body| body.write_string(machine).unwrap())
        .await;
    let mut staff = world.log_in(8).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    staff
        .say(2766, |body| {
            body.write_i32(7);
            body.write_string("Out").unwrap();
            body.write_i32(1);
            body.write_i32(way);
            body.write_bool(false);
        })
        .await;
    assert!(is_done(&staff.until(RESULT).await));
    guest.until(BANNED).await;
    world
}

#[tokio::test]
async fn a_ban_for_ever_is_for_the_computer_if_it_is_known() {
    let cases = [
        (6, "known", "machine"),
        (6, "", "account"),
        (106, "known", "account"),
    ];
    for (way, machine, right) in cases {
        let world = banned_for_ever(way, machine).await;
        let right = format!("7 banned by {right} by 8");
        world
            .wait_for(|tables| {
                tables
                    .watch_book
                    .iter()
                    .any(|note| note.starts_with(&right))
            })
            .await;
    }
}

#[tokio::test]
async fn a_warning_can_lead_to_the_rules_of_the_hotel() {
    let mut house = house();
    house.watch.opens_rules = true;
    let world = World::open(house, watched).await;
    let mut guest = world.log_in(7).await;
    let mut staff = world.log_in(8).await;
    staff.say(229, order(7)).await;
    let told = guest.until(CAUTION).await;
    let mut told = PacketReader::new(&told);
    assert_eq!(told.read_string().unwrap(), "Enough");
    assert_eq!(told.read_string().unwrap(), "");
}

#[tokio::test]
async fn a_trade_lock_ends_in_a_hotel_without_steps_too() {
    let world = World::open(house(), |tables| {
        watched(tables);
        let long_ago = Sanction {
            id: 1,
            level: 1,
            counts_until: 100,
            trade_locked_until: 100,
            ..Sanction::default()
        };
        with(tables, 7, |account| {
            account.may_trade = false;
            account.sanctions = vec![long_ago.clone()];
        });
        tables.sanctions.push((7, long_ago));
    })
    .await;
    let _free = world.log_in(7).await;
    world
        .wait_for(|tables| {
            let (_, last) = &tables.sanctions[0];
            // Nobody is on probation there, so that is left as it is.
            (last.counts_until, last.trade_locked_until) == (100, 0)
                && tables.traders.get(&7) == Some(&true)
        })
        .await;
}

#[tokio::test]
async fn whoever_took_a_photo_is_to_blame_for_it() {
    let world = World::open(house(), |tables| {
        watched(tables);
        with(tables, 2, |_| {});
        let mut article = sample::article(7);
        let definition = Arc::make_mut(&mut article.definition);
        (definition.kind, definition.mount) = (Sort::named("external_image"), Mount::Wall);
        tables.catalogue.push(article);
        for (id, state) in [(70, r#"{"w":"http://x/2_99.png"}"#), (71, "{}")] {
            let mut photo = sample::stored(id, 1);
            (photo.article, photo.place.room) = (7, 1);
            photo.place.wall = ":w=1,1 l=1,1 r".to_owned();
            photo.state = state.to_owned();
            tables.furniture.insert(id, photo);
        }
    })
    .await;
    let mut two = world.let_in(2).await;
    let mut three = world.let_in(3).await;
    two.go_to(1).await;
    three.go_to(1).await;
    for (client, item) in [(&mut three, 70), (&mut two, 71)] {
        client
            .say(2492, |body| {
                body.write_string("an-id").unwrap();
                for number in [1, 0, 1, item] {
                    body.write_i32(number);
                }
                body.write_string(" Bob ").unwrap();
                body.write_string("b@example.com").unwrap();
            })
            .await;
        let told = client.until(CALL_TAKEN).await;
        assert_eq!(&told[4..], [0, 0], "there is no more to say to it");
    }
    let calls = |tables: &Tables| {
        let calls = tables.calls.iter();
        calls
            .map(|call| (call.kind, call.photo, call.reported.0, call.text.clone()))
            .collect::<Vec<_>>()
    };
    let text = "Reporter: Bob <b@example.com>".to_owned();
    let right = vec![
        (Kind::PHOTO, 70, 2, text.clone()),
        (Kind::PHOTO, 71, 1, text),
    ];
    world.keeps(calls, right).await;
}

/// What is due to somebody for something is to be done to them.
fn usual(user: i32) -> impl FnOnce(&mut PacketWriter) {
    move |body| {
        body.write_i32(user);
        body.write_i32(1);
        body.write_string("Enough").unwrap();
    }
}

/// A hotel that asks for every single thing moderators do, where user 8 may warn people, and 9 may ban them.
fn particular() -> House {
    let mut house = strict();
    house.watch.asks_each = true;
    house
}

fn divided(tables: &mut Tables) {
    watched(tables);
    for (user, permission) in [(8, "acc_modtool_user_alert"), (9, "acc_modtool_user_ban")] {
        with(tables, user, |account| {
            account.rank.permissions.remove("acc_modtool_ticket_q");
            grant(account, permission);
        });
    }
}

#[tokio::test]
async fn a_hotel_may_ask_for_each_thing_moderators_do() {
    let world = World::open(particular(), divided).await;
    let mut guest = world.log_in(7).await;
    let mut warns = world.log_in(8).await;
    let mut bans = world.log_in(9).await;

    warns.say(229, order(7)).await;
    assert_eq!(text(&guest.until(ALERT).await), "Enough");
    assert!(is_done(&warns.until(RESULT).await));
    bans.say(229, order(7)).await;
    assert!(!is_done(&bans.until(RESULT).await));

    tokio::time::sleep(PAUSE).await;
    // For a ban it is said how long.
    let ban = |body: &mut PacketWriter| {
        body.write_i32(3);
        body.write_string("Out").unwrap();
        body.write_i32(1);
        body.write_i32(3);
        body.write_bool(false);
    };
    warns.say(2766, ban).await;
    assert!(!is_done(&warns.until(RESULT).await));
    bans.say(2766, ban).await;
    assert!(is_done(&bans.until(RESULT).await));
}

#[tokio::test]
async fn what_is_due_to_somebody_takes_what_it_is() {
    let world = World::open(particular(), |tables| {
        divided(tables);
        let twice = Sanction {
            level: 2,
            ..Sanction::default()
        };
        tables.sanctions.push((3, twice));
    })
    .await;
    let mut warns = world.log_in(8).await;
    warns.say(1681, usual(3)).await;
    assert!(!is_done(&warns.until(RESULT).await), "a ban is next");
    tokio::time::sleep(PAUSE).await;
    warns.say(1681, usual(2)).await;
    assert!(is_done(&warns.until(RESULT).await), "and here a warning");
}

#[tokio::test]
async fn what_is_said_and_who_calls_for_help_takes_something_too() {
    let world = World::open(particular(), divided).await;
    let mut staff = world.log_in(8).await;
    for (request, numbers) in [
        (15, &[1, 1][..]),
        (211, &[1]),
        (2587, &[0, 1]),
        (707, &[1]),
        (1391, &[2]),
        (3260, &[1, 0, 0, 1]),
    ] {
        ask(&mut staff, request, numbers).await;
        let told = staff.until(CLOSED).await;
        let mut told = PacketReader::new(&told);
        assert_eq!(told.read_i32().unwrap(), 0);
        let why = told.read_string().unwrap();
        assert_eq!(why, "You have insufficient permissions.", "{request}");
    }
    // What there is to know of somebody is open to all of them.
    ask(&mut staff, 3295, &[2]).await;
    assert_eq!(number(&staff.until(DOSSIER).await), 2);
}
