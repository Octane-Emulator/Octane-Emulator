//! What people may do whatever their rank says, over a connection.

use std::time::Duration;

use polaris_server::account::{Grant, Rank, Ranks};
use polaris_server::permission::Own;
use tokio::time::sleep;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const ALERT: u16 = 3801;
const PERMISSIONS: u16 = 411;
const PERKS: u16 = 2586;

const BOSS: i32 = 7;
const REFUSAL: &str = "You do not have permission to use this command.";

/// The usual rooms, a rank for everybody, one for helpers and one that may type anything, which user 1 has.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    let rank = |id, name: &str, held: &[&str], denied: &[&str]| {
        let held = held.iter().map(|key| ((*key).to_owned(), Grant::Held));
        let denied = denied.iter().map(|key| ((*key).to_owned(), Grant::Denied));
        Rank {
            id,
            name: name.to_owned(),
            permissions: held.chain(denied).collect(),
            ..Rank::default()
        }
    };
    let ranks = [
        rank(1, "User", &["acc_chat_no_flood", "cmd_sit"], &["cmd_perm"]),
        rank(4, "Helper", &["acc_chat_no_flood", "cmd_perm"], &[]),
        rank(
            BOSS,
            "Boss",
            &["acc_chat_no_flood", "cmd_perm"],
            &["cmd_moonwalk"],
        ),
    ];
    for (user, rank) in [(1, 2), (2, 0), (3, 1)] {
        let rank: &Rank = &ranks[rank];
        tables.ranks_of.insert(user, rank.id);
        with(tables, user, |account| account.rank = rank.clone());
    }
    tables.ranks = Ranks::new(ranks, [].into());
}

async fn typed(client: &mut Client, exchange: &[(&str, &str)]) {
    for (line, answer) in exchange {
        talk(client, line).await;
        told(client, answer).await;
    }
}

async fn shown(client: &mut Client, line: &str) -> String {
    talk(client, line).await;
    text(client, ALERT).await
}

#[tokio::test]
async fn somebody_is_given_a_permission_of_their_own_and_loses_it() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let usage = ":perm check <user> <key> | log [user] | list <user> \
        | set <user> <key> <0|1|2> [30m|12h|7d|2w|perm] [reason] | unset <user> <key> \
        | rank <user> <rank> <30m|12h|7d|2w> [reason]";
    typed(
        &mut one,
        &[
            (":perm", usage),
            (":perm set user-2 cmd_perm", usage),
            (
                ":perm set user-2 cmd_perm 3",
                "The value is 0 (deny), 1 (allow) or 2 (only with room rights).",
            ),
            (
                ":perm set user-2 cmd_gone 1",
                "No rank defines cmd_gone. Check the key name.",
            ),
            (
                ":perm set user-2 cmd_moonwalk 1",
                "You can only grant keys you hold yourself.",
            ),
            (":perm set nobody cmd_perm 1", "No user called nobody."),
            (
                ":perm set user-1 cmd_perm 1",
                "You can only change users below your rank.",
            ),
            (
                ":perm unset user-2 cmd_perm",
                "user-2 has no own value for cmd_perm.",
            ),
            (
                ":perm set user-2 cmd_perm 1 perm for tonight",
                "user-2: cmd_perm = 1, permanent.",
            ),
        ],
    )
    .await;
    two.until(PERMISSIONS).await;
    two.until(PERKS).await;
    let own = shown(&mut two, ":perm list user-2").await;
    assert_eq!(
        own,
        "Own permission values of user-2\rcmd_perm = 1, permanent (for tonight)"
    );
    let why = shown(&mut one, ":perm check user-2 cmd_perm").await;
    assert!(why.ends_with("Result: ALLOWED (user override)"), "{why}");
    let why = shown(&mut one, ":perm check user-2 cmd_sit").await;
    assert!(
        why.ends_with("(the rank allows it)\rResult: ALLOWED"),
        "{why}"
    );

    typed(
        &mut one,
        &[(
            ":perm unset user-2 cmd_perm",
            "user-2: cmd_perm follows the rank again.",
        )],
    )
    .await;
    two.until(PERMISSIONS).await;
    talk(&mut two, ":perm list user-2").await;
    told(&mut two, REFUSAL).await;
    let log = shown(&mut one, ":perm log user-2").await;
    let lines: Vec<&str> = log.split('\r').collect();
    assert_eq!(lines[0], "Permission audit for user-2");
    assert!(lines[1].ends_with("user-1: user 2 cmd_perm - -> - (perm)"));
    assert!(lines[2].ends_with("user 2 cmd_perm - -> 1 (perm permanent)"));
}

#[tokio::test]
async fn a_permission_of_ones_own_ends_when_it_is_over() {
    let world = World::with(|tables| {
        hotel(tables);
        let own = Own {
            key: "cmd_perm".to_owned(),
            grant: Grant::Held,
            until: now() + 3,
            reason: String::new(),
            by: String::new(),
        };
        with(tables, 2, |account| {
            account.own = vec![own.clone()];
            account.rank = account.rank.with(&account.own);
        });
        tables.own_permissions.push((2, own));
    })
    .await;
    let [_one, mut two] = together(&world).await;
    let own = shown(&mut two, ":perm list user-2").await;
    assert!(own.contains("cmd_perm = 1, until "), "{own}");
    two.until(PERMISSIONS).await;
    sleep(Duration::from_millis(50)).await;
    talk(&mut two, ":perm").await;
    told(&mut two, REFUSAL).await;
}

#[tokio::test]
async fn a_rank_is_lent_for_a_while() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    typed(
        &mut one,
        &[
            (":perm rank user-2 Nothing 7d", "No rank Nothing."),
            (
                ":perm rank user-2 4 perm",
                "Give a time like 30m, 12h, 7d or 2w. For a lasting rank use :give_rank.",
            ),
        ],
    )
    .await;
    talk(&mut one, ":perm rank user-2 helper 7d to help").await;
    let (answer, _) = line(&mut one, WHISPER).await;
    assert!(answer.starts_with("user-2 is Helper until "), "{answer}");
    assert!(answer.ends_with(", then rank 1 again."), "{answer}");
    two.until(PERMISSIONS).await;
    world.keeps(|tables| tables.ranks_of[&2], 4).await;
    let own = shown(&mut one, ":perm list user-2").await;
    assert!(own.contains("\rNone: the rank decides everything.\rTemporary rank 4, until "));

    talk(&mut two, ":perm rank user-3 1 7d").await;
    told(
        &mut two,
        "You can only give ranks below yours, to users below your rank.",
    )
    .await;
}
