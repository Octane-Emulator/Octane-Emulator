//! Boxes getting people further with what the whole hotel counts.

use std::time::Duration;

use octane_game::{Goal, OpenTo};
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::quest::Quest;
use octane_server::task::Task;
use octane_server::wired::progress::Policy;

use crate::achievements::achievement;
use crate::guilds::{self, tie, with_guild};
use crate::handouts::lay;
use crate::memory::Tables;
use crate::people::*;
use crate::quests::{on, quest, tracked};
use crate::tasks::{moved as done, reward, task};
use crate::tracks::{moved, track};
use crate::wired::set;
use crate::world::{Client, World, number};

const ENVIRONMENT: u16 = 347;
const NOT_SET: u16 = 156;
const INVITED: u16 = 1022;
const NOTICE: u16 = 1992;
const FURTHER: u16 = 2107;
const LIST_CHANGED: u16 = 2445;
const INFO: u16 = 1702;
const COMPLETED: u16 = 949;
const SET: u16 = 1155;
const FORM: u16 = 1434;

/// On a square of room 1 lie a box that waits for "hi" and, above it, these.
fn stack(tables: &mut Tables, boxes: &[(&str, &str)]) {
    lay_at(tables, 10, "hi", boxes);
}

/// The same, where the boxes are numbered from another number on and wait for another word.
fn lay_at(tables: &mut Tables, first: i32, word: &str, boxes: &[(&str, &str)]) {
    let says = format!(r#"{{"key":"{word}"}}"#);
    let says = [("wf_trg_says_something", says.as_str())];
    for (id, (behaviour, setup)) in (first..).zip(says.iter().chain(boxes)) {
        lay(tables, id, behaviour, (*setup).to_owned(), first % 7);
    }
}

/// A hotel that lets wired do something with this.
fn letting(achievements: &str, tracks: &str, most: i32) -> House {
    let mut house = guilds::house();
    house.wired.achievements = Policy::new(!achievements.is_empty(), achievements, most, 3600);
    house.wired.tracks = Policy::new(!tracks.is_empty(), tracks, most, 3600);
    house
}

/// What a client is told of the achievements wired can get people further with here.
fn achievements_here(body: &[u8]) -> Vec<String> {
    let mut body = PacketReader::new(body);
    body.read_bool().unwrap();
    let count = body.read_i32().unwrap();
    (0..count)
        .map(|_| body.read_string().unwrap().into_owned())
        .collect()
}

#[tokio::test]
async fn wired_gets_people_further_with_achievements_as_far_as_the_hotel_lets_it() {
    let advances = |mode, amount| {
        format!(
            r#"{{"achievement":"Tag","mode":{mode},"amount":{amount},"delay":0,"userSource":0}}"#
        )
    };
    let (adds, raises) = (advances(1, 3), advances(0, 100));
    let world = World::open(letting("Tag, Skate", "", 10), |tables| {
        rooms(tables);
        tables.achieved.achievements = vec![
            achievement(7, "Tag", &[(100, 0), (200, 0)]),
            achievement(8, "Login2", &[(100, 0)]),
        ];
        stack(
            tables,
            &[
                (
                    "wf_xtra_achievement_enabler",
                    r#"{"achievements":["Tag","Login2"]}"#,
                ),
                ("wf_act_progress_achievement", &adds),
            ],
        );
        let gives = r#"{"achievement":"Login2","delay":0,"userSource":0}"#;
        lay_at(tables, 20, "give", &[("wf_act_give_achievement", gives)]);
        lay_at(
            tables,
            30,
            "raise",
            &[("wf_act_progress_achievement", &raises)],
        );
    })
    .await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    one.until(1840).await;
    one.say(2300, |_| {}).await;
    // One that a box gives, and one that an extra names and the hotel lets wired progress.
    let here = ["Login2", "Tag"];
    assert_eq!(achievements_here(&one.until(ENVIRONMENT).await), here);
    let far = |name: &'static str| {
        move |tables: &Tables| tables.achieved.progress.get(&(1, name.to_owned())).copied()
    };

    talk(&mut one, "hi").await;
    one.until(FURTHER).await;
    world.keeps(far("Tag"), Some(3)).await;
    // This one is no concern of the policy, which is for boxes that say how far.
    talk(&mut one, "give").await;
    one.until(FURTHER).await;
    world.keeps(far("Login2"), Some(1)).await;
    // It would be 97 more, of which there are seven left for now.
    talk(&mut one, "raise").await;
    one.until(FURTHER).await;
    world.keeps(far("Tag"), Some(10)).await;
    talk(&mut one, "hi").await;
    talk(&mut one, "give").await;
    world.keeps(far("Login2"), Some(2)).await;
    assert_eq!(world.change(|tables| far("Tag")(tables)), Some(10));
}

#[tokio::test]
async fn open_rooms_hear_what_wired_can_get_people_further_with_from_now_on() {
    let more = changes(40, 1, 2);
    let world = World::open(letting("", "", 10), |tables| {
        rooms(tables);
        // They are on a quest the hotel does not know yet.
        on(tables, 1, 1, 0);
        let names = r#"{"achievements":["Tag"]}"#;
        let about = r#"{"targetValue":0,"variableName":"far","questName":"step1"}"#;
        lay(tables, 40, "wf_var_quest", about.to_owned(), 1);
        let boxes = [
            ("wf_xtra_achievement_enabler", names),
            ("wf_act_change_var_val", more.as_str()),
        ];
        stack(tables, &boxes);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    one.until(1840).await;
    one.say(2300, |_| {}).await;
    let before = achievements_here(&one.until(ENVIRONMENT).await);
    assert_eq!(before, Vec::<String>::new());

    world.change(|tables| {
        tables.rules.wired.achievements = Policy::new(true, "Tag", 10, 3600);
        tables.quests.all = vec![for_wired(1, 4)];
    });
    let read = |what: &str| world.order("reloadcontent", serde_json::json!({ "target": what }));
    assert_eq!(read("config").await.0, 0);
    assert_eq!(achievements_here(&one.until(ENVIRONMENT).await), ["Tag"]);
    assert_eq!(read("quests").await.0, 0);
    talk(&mut one, "hi").await;
    assert_eq!(tracked(&mut one).await, (1, true, 2));
}

#[tokio::test]
async fn wired_moves_people_on_a_track_and_back_again() {
    let does = |amount, adds: bool| {
        format!(
            r#"{{"trackId":"walks","taskId":"visit","addToExisting":{adds},"amount":{amount},"delay":0,"userSource":0,"amountFromVariable":false,"amountTarget":0,"amountVariableId":0}}"#
        )
    };
    let (one_more, five) = (does(1, true), does(5, false));
    let world = World::open(letting("", "walks:visit", 6), |tables| {
        rooms(tables);
        tables.tracks.all = vec![track("walks")];
        let reset = r#"{"trackId":"walks","delay":0,"userSource":0}"#;
        stack(tables, &[("wf_act_progress_reward_track", &one_more)]);
        lay_at(
            tables,
            20,
            "five",
            &[("wf_act_progress_reward_track", &five)],
        );
        lay_at(tables, 30, "reset", &[("wf_act_reset_reward_track", reset)]);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let at = |times, points| ("visit".to_owned(), times, points);
    talk(&mut one, "hi").await;
    assert_eq!(moved(&mut one).await, at(1, 10));
    talk(&mut one, "reset").await;
    assert_eq!(moved(&mut one).await, at(0, 10));
    // The first level was paid for, the last was not.
    talk(&mut one, "five").await;
    assert_eq!(moved(&mut one).await, at(5, 20));
    // They have had six by now, but there is always a way back.
    talk(&mut one, "hi").await;
    talk(&mut one, "reset").await;
    assert_eq!(moved(&mut one).await, at(0, 20));
    let kept = |tables: &Tables| tables.tracks.points[&(1, "walks".to_owned())];
    world.keeps(kept, (20, false)).await;
}

fn for_wired(id: i32, needed: i32) -> Quest {
    Quest {
        open_to: OpenTo::named("1"),
        ..quest(id, "chat", Goal::Wired, needed)
    }
}

/// A box that does something to the number of the variable another makes.
fn changes(variable: i32, operation: i32, by: i32) -> String {
    format!(
        r#"{{"destinationTargetType":0,"destinationVariableToken":"custom:{variable}","destinationVariableItemId":{variable},"operation":{operation},"referenceConstantValue":{by}}}"#
    )
}

#[tokio::test]
async fn a_quest_is_a_variable_of_whoever_is_on_it() {
    let (more, less) = (changes(40, 1, 2), changes(40, 2, 1));
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![for_wired(1, 4), for_wired(2, 9)];
        on(tables, 1, 1, 0);
        let about = r#"{"targetValue":0,"variableName":"far","questName":"step1"}"#;
        lay(tables, 40, "wf_var_quest", about.to_owned(), 1);
        stack(tables, &[("wf_act_change_var_val", &more)]);
        lay_at(tables, 20, "less", &[("wf_act_change_var_val", &less)]);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    assert_eq!(tracked(&mut one).await, (1, true, 2));
    talk(&mut one, "less").await;
    assert_eq!(tracked(&mut one).await, (1, true, 1));
    talk(&mut one, "hi").await;
    assert_eq!(tracked(&mut one).await, (1, true, 3));
    talk(&mut one, "hi").await;
    one.until(COMPLETED).await;
    world.keeps(|tables| tables.has(1, 0), 10).await;
    let kept = |tables: &Tables| {
        let pursuit = tables.quests.pursuits[&(1, 1)];
        (pursuit.progress, pursuit.is_accepted)
    };
    world.keeps(kept, (4, false)).await;
}

#[tokio::test]
async fn a_task_of_today_is_a_variable_of_everybody() {
    let more = changes(40, 1, 1);
    let world = World::with(|tables| {
        rooms(tables);
        let wanted = task(5, Goal::Wired, 2, reward("duckets", "", 7));
        let elsewhere = Task {
            open_to: OpenTo::named("2"),
            ..task(6, Goal::Wired, 2, reward("duckets", "", 7))
        };
        tables.tasks.all = vec![
            Task {
                open_to: OpenTo::All,
                ..wanted
            },
            elsewhere,
        ];
        for (id, code) in [(40, "task5"), (41, "task6")] {
            let about =
                format!(r#"{{"targetValue":0,"taskName":"{code}","variableName":"{code}"}}"#);
            lay(tables, id, "wf_var_daily_task", about, 1);
        }
        let not_here = changes(41, 1, 1);
        stack(
            tables,
            &[
                ("wf_act_change_var_val", &not_here),
                ("wf_act_change_var_val", &more),
            ],
        );
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    for repeats in [1, 2] {
        talk(&mut one, "hi").await;
        assert_eq!(done(&mut one).await.0, 5);
        let kept = |tables: &Tables| {
            let effort = tables.tasks.efforts.get(&(1, 5));
            effort.map(|effort| effort.repeats)
        };
        world.keeps(kept, Some(repeats)).await;
    }
    let other = |tables: &Tables| tables.tasks.efforts.contains_key(&(1, 6));
    assert!(!world.change(|tables| other(tables)));
}

const INVITES: &str = r#"{"itemIds":[],"itemIds2":[],"intParams":[3],"text":"","furniSources":[],"userSources":[0],"variableId":"","quantifier":0,"delay":0}"#;
const REMOVES: &str = r#"{"itemIds":[],"itemIds2":[],"intParams":[3,1],"text":"","furniSources":[],"userSources":[0],"variableId":"","quantifier":0,"delay":0}"#;

#[tokio::test]
async fn wired_asks_people_to_join_a_group_and_puts_them_out_of_it() {
    let world = World::open(guilds::house(), |tables| {
        with_guild(tables);
        stack(tables, &[("wf_act_invite_group", INVITES)]);
        lay_at(tables, 20, "out", &[("wf_act_remove_group", REMOVES)]);
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut guest = world.log_in(8).await;
    guest.go_to(1).await;
    let mut member = world.log_in(7).await;
    member.go_to(1).await;

    talk(&mut guest, "hi").await;
    assert_eq!(number(&guest.until(INVITED).await), 0);
    let invited = |tables: &Tables| {
        let all = tables.invitations.iter();
        all.map(|asked| (asked.user, asked.inviter, asked.room))
            .collect::<Vec<_>>()
    };
    assert_eq!(world.change(|tables| invited(tables)), [(8, 0, 1)]);
    talk(&mut guest, "out").await;
    assert_eq!(number(&guest.until(INVITED).await), 1);
    world.keeps(invited, Vec::new()).await;

    talk(&mut member, "hi").await;
    talk(&mut member, "out").await;
    assert_eq!(number(&member.until(INFO).await), 3);
    world
        .keeps(|tables| tables.ties.contains_key(&(3, 7)), false)
        .await;
    // Whoever has the group stays in it, and nobody is told to look at a list that has changed.
    talk(&mut owner, "out").await;
    owner.quiet(&[INFO, LIST_CHANGED, INVITED]).await;
    assert!(world.change(|tables| tables.ties.contains_key(&(3, 1))));
}

#[tokio::test]
async fn what_fails_for_one_is_nothing_to_the_others_a_box_is_about() {
    let everybody = r#"{"rootX":0,"rootY":0,"width":20,"height":20,"filterExisting":false,"invert":false,"delay":0}"#;
    let removes = REMOVES.replace(r#""userSources":[0]"#, r#""userSources":[200]"#);
    let world = World::open(guilds::house(), |tables| {
        with_guild(tables);
        for user in [8, 9] {
            tie(tables, user, octane_server::guild::Tie::Member);
        }
        let boxes = [
            ("wf_slc_users_area", everybody),
            ("wf_act_remove_group", removes.as_str()),
        ];
        stack(tables, &boxes);
    })
    .await;
    let mut first = world.log_in(7).await;
    first.go_to(1).await;
    let mut unknown = world.log_in(8).await;
    unknown.go_to(1).await;
    let mut last = world.log_in(9).await;
    last.go_to(1).await;
    world.change(|tables| tables.out_of_reach.insert(8));

    talk(&mut last, "hi").await;
    assert_eq!(number(&first.until(INFO).await), 3);
    assert_eq!(number(&last.until(INFO).await), 3);
    let members = |tables: &mut Tables| {
        let ties = tables.ties.keys();
        ties.map(|&(_, user)| user).collect::<Vec<_>>()
    };
    assert_eq!(world.change(members), [1, 8]);
    unknown.quiet(&[INFO]).await;
}

#[tokio::test]
async fn wired_that_asks_people_too_often_is_stopped() {
    let world = World::open(guilds::house(), |tables| {
        with_guild(tables);
        let both = [
            ("wf_act_invite_group", INVITES),
            ("wf_act_remove_group", REMOVES),
        ];
        with(tables, 8, |account| grant(account, "acc_chat_no_flood"));
        stack(tables, &both[..1]);
        lay_at(tables, 20, "out", &both[1..]);
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut guest = world.log_in(8).await;
    guest.go_to(1).await;
    owner.quiet(&[NOTICE]).await;
    for _ in 0..10 {
        // One person sets wired off five times a second at most.
        tokio::time::sleep(Duration::from_millis(450)).await;
        talk(&mut guest, "hi").await;
        assert_eq!(number(&guest.until(INVITED).await), 0);
        talk(&mut guest, "out").await;
        assert_eq!(number(&guest.until(INVITED).await), 1);
    }
    tokio::time::sleep(Duration::from_millis(550)).await;
    talk(&mut guest, "hi").await;
    let notice = owner.until(NOTICE).await;
    let notice = String::from_utf8_lossy(&notice).into_owned();
    assert!(notice.contains("wired.error") && notice.contains("group_invitation_limit"));
    assert!(world.change(|tables| tables.invitations.is_empty()));
}

#[tokio::test]
async fn only_the_groups_of_whoever_has_a_box_can_be_chosen() {
    let world = World::open(guilds::house(), |tables| {
        with_guild(tables);
        let mut other = tables.guilds[&3].clone();
        (other.id, other.owner) = (4, 7);
        tables.guilds.insert(4, other);
        tie(tables, 1, octane_server::guild::Tie::Owner);
        stack(tables, &[("wf_act_remove_group", REMOVES)]);
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    tokio::time::sleep(Duration::from_millis(210)).await;
    owner.say(768, |body| body.write_i32(11)).await;
    let form = owner.until(FORM).await;
    let form = String::from_utf8_lossy(&form);
    assert!(form.contains("Group"), "{form:?}");
    set(&mut owner, 2281, 11, &[4, 1], "").await;
    owner.until(NOT_SET).await;
    set(&mut owner, 2281, 11, &[3, 0], "").await;
    owner.until(SET).await;
    let setup = |tables: &Tables| tables.furniture[&11].setup.contains(r#""intParams":[3,0]"#);
    world.keeps(setup, true).await;
}

#[tokio::test]
async fn points_for_the_best_people_of_the_hotel_are_written_down() {
    let world = World::with(|tables| {
        rooms(tables);
        stack(
            tables,
            &[(
                "wf_act_give_hotelview_hof_points",
                r#"{"amount":12,"delay":0,"userSource":0}"#,
            )],
        );
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    talk(&mut one, "hi").await;
    world
        .keeps(|tables| tables.fame.get(&1).copied(), Some(24))
        .await;
}

impl Client {
    /// None of these comes for a while.
    async fn quiet(&mut self, headers: &[u16]) {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let told = self.so_far().await;
        assert!(
            !told.iter().any(|header| headers.contains(header)),
            "{told:?}"
        );
    }
}
