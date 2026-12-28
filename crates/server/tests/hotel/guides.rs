//! Guides and guardians, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::moderation::Line;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{World, number};

const CASE: u16 = 143;
const DETACHED: u16 = 138;
const INVITED: u16 = 219;
const REFUSED: u16 = 673;
const CALLED: u16 = 735;
const SAID: u16 = 841;
const ENDED: u16 = 1456;
const DUTY: u16 = 1548;
const OFFERED: u16 = 1591;
const ROOM: u16 = 1847;
const DECIDED: u16 = 2674;
const BEGUN: u16 = 3209;
const VERDICT: u16 = 3276;
const REPORTED: u16 = 3285;
const MAY_REPORT: u16 = 3463;
const TICKET: u16 = 3609;
const CALL_TAKEN: u16 = 3635;

/// User 1 is a guide and a guardian, and user 2 a moderator.
fn staffed(tables: &mut Tables) {
    rooms(tables);
    with(tables, 1, |account| {
        for right in [
            "acc_helper_use_guide_tool",
            "acc_helper_give_guide_tours",
            "acc_helper_judge_chat_reviews",
        ] {
            grant(account, right);
        }
    });
    with(tables, 2, |account| {
        grant(account, "acc_supporttool");
        grant(account, "acc_modtool_ticket_q");
    });
    tables.said = vec![Line {
        user: 3,
        text: "you are bad".to_owned(),
        ..Line::default()
    }];
}

#[tokio::test]
async fn a_guide_helps_a_newcomer_who_reports_them() {
    let world = World::with(staffed).await;
    let mut newcomer = world.log_in(3).await;
    let ask = |body: &mut polaris_protocol::PacketWriter| {
        body.write_i32(1);
        body.write_string("  where am I? ").unwrap();
    };
    newcomer.say(3338, ask).await;
    assert_eq!(number(&newcomer.until(REFUSED).await), 1, "nobody is there");

    let mut guide = world.log_in(1).await;
    guide
        .say(1922, |body| {
            for says_yes in [true, false, true, false] {
                body.write_bool(says_yes);
            }
        })
        .await;
    assert_eq!(
        guide.until(DUTY).await,
        [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]
    );
    tokio::time::sleep(std::time::Duration::from_millis(2100)).await;
    newcomer.say(3338, ask).await;
    newcomer.until(OFFERED).await;
    let offered = guide.until(OFFERED).await;
    let mut offered = PacketReader::new(&offered);
    assert!(offered.read_bool().unwrap());
    assert_eq!(offered.read_i32().unwrap(), 1);
    assert_eq!(offered.read_string().unwrap(), "where am I?");
    assert_eq!(offered.read_i32().unwrap(), 60);
    guide.say(1424, |body| body.write_bool(true)).await;
    guide.until(BEGUN).await;
    assert_eq!(number(&newcomer.until(BEGUN).await), 3);

    newcomer
        .say(3899, |body| body.write_string("hello").unwrap())
        .await;
    for one in [&mut guide, &mut newcomer] {
        let said = one.until(SAID).await;
        let mut said = PacketReader::new(&said);
        assert_eq!(said.read_string().unwrap(), "hello");
        assert_eq!(said.read_i32().unwrap(), 3);
    }
    guide.say(1052, |_| {}).await;
    assert_eq!(number(&guide.until(ROOM).await), 0, "they are nowhere");
    guide.go_to(1).await;
    guide.say(234, |_| {}).await;
    assert_eq!(number(&newcomer.until(INVITED).await), 1);

    let mut moderator = world.log_in(2).await;
    newcomer
        .say(3969, |body| body.write_string("rude").unwrap())
        .await;
    newcomer.until(CALL_TAKEN).await;
    for one in [&mut newcomer, &mut guide] {
        one.until(DETACHED).await;
        assert_eq!(number(&one.until(ENDED).await), 1);
    }
    moderator.until(TICKET).await;
    newcomer.say(477, |body| body.write_bool(true)).await;
    newcomer.until(DETACHED).await;
    world
        .wait_for(|tables| {
            tables.guided.last().is_some_and(|past| {
                (past.guide, past.newcomer, past.recommends, past.messages) == (1, 3, Some(true), 1)
            })
        })
        .await;
}

#[tokio::test]
async fn a_guide_who_leaves_leaves_the_newcomer_alone() {
    let world = World::with(staffed).await;
    let mut guide = world.log_in(1).await;
    guide
        .say(1922, |body| {
            for says_yes in [true, true, true, true] {
                body.write_bool(says_yes);
            }
        })
        .await;
    guide.until(DUTY).await;
    let mut newcomer = world.log_in(3).await;
    newcomer
        .say(3338, |body| {
            body.write_i32(0);
            body.write_string("").unwrap();
        })
        .await;
    guide.until(OFFERED).await;
    guide.say(1424, |body| body.write_bool(true)).await;
    newcomer.until(BEGUN).await;
    drop(guide);
    assert_eq!(number(&newcomer.until(ENDED).await), 0);
}

#[tokio::test]
async fn a_guardian_judges_what_a_bully_has_said() {
    let mut house = World::house();
    house.guides.votes = 1;
    let world = World::open(house, staffed).await;
    let mut guardian = world.log_in(1).await;
    guardian
        .say(1922, |body| {
            for says_yes in [true, false, false, true] {
                body.write_bool(says_yes);
            }
        })
        .await;
    guardian.until(DUTY).await;
    let mut bully = world.log_in(3).await;
    bully.go_to(1).await;
    let mut victim = world.log_in(2).await;
    victim.go_to(1).await;
    victim.say(3786, |_| {}).await;
    assert_eq!(number(&victim.until(MAY_REPORT).await), 0);
    victim
        .say(3060, |body| {
            body.write_i32(3);
            body.write_i32(1);
        })
        .await;
    assert_eq!(number(&victim.until(REPORTED).await), 0);
    assert_eq!(number(&guardian.until(CALLED).await), 90);
    victim.say(3786, |_| {}).await;
    assert_eq!(number(&victim.until(MAY_REPORT).await), 1);
    guardian.say(3365, |body| body.write_bool(true)).await;
    let case = guardian.until(CASE).await;
    let mut case = PacketReader::new(&case);
    assert!((119..=120).contains(&case.read_i32().unwrap()));
    assert!(
        case.read_string()
            .unwrap()
            .ends_with(";\runused;0;you are bad\r")
    );
    guardian.say(3961, |body| body.write_i32(2)).await;
    assert_eq!(number(&guardian.until(VERDICT).await), 2);
    assert_eq!(number(&victim.until(DECIDED).await), 0, "something is done");
    victim.say(3786, |_| {}).await;
    assert_eq!(number(&victim.until(MAY_REPORT).await), 3, "it is too soon");
}
