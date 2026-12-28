//! What comes of games once a round is over, and of effects while somebody plays.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_game::{Definition, Score};
use polaris_server::effect::Owned;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::{rooms, with};
use crate::world::{Client, World, number};

const PLAYS: u16 = 448;
const SEEN: u16 = 1167;
const STEPS: u16 = 1640;
const CLOCK: i32 = 6;

/// User 1 has a gate into the red team right in front of their door, and a clock set to a second.
fn arena(tables: &mut Tables) {
    rooms(tables);
    with(tables, 1, |account| {
        account.effects = vec![Owned {
            effect: 7,
            lasts: 0,
            since: -1,
            total: 1,
        }];
    });
    let kinds = [(1, "battlebanzai_gate_red"), (2, "game_timer")];
    tables.catalogue = kinds
        .map(|(id, kind)| {
            let mut article = sample::article(id);
            let definition: &mut Definition = Arc::make_mut(&mut article.definition);
            definition.kind = Kind::named(kind);
            article
        })
        .into();
    let things = [(5, 1, (2, 1), "0"), (CLOCK, 2, (3, 2), "1\t1")];
    for (id, article, (x, y), state) in things {
        let mut item = sample::stored(id, 1);
        item.article = article;
        (item.place.room, item.place.x, item.place.y) = (1, x, y);
        state.clone_into(&mut item.state);
        tables.furniture.insert(id, item);
    }
}

async fn choose(client: &mut Client, effect: i32) {
    client.say(1752, |body| body.write_i32(effect)).await;
}

#[tokio::test]
async fn whoever_plays_wears_the_effect_of_their_team_and_no_other() {
    let world = World::with(arena).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.walk(2, 1).await;
    assert_eq!(one.until(PLAYS).await, [1]);
    choose(&mut one, 7).await;
    choose(&mut one, -1).await;
    one.walk(3, 1).await;
    loop {
        let steps = one.until(STEPS).await;
        if String::from_utf8_lossy(&steps).contains("/mv 3,1,") {
            break;
        }
    }
    one.walk(2, 1).await;
    // The next they are seen to wear is what they wear when they play no more.
    let seen = one.until(SEEN).await;
    assert_eq!(number(&seen[4..]), 0);
    assert_eq!(one.until(PLAYS).await, [0]);
    choose(&mut one, 7).await;
    let seen = one.until(SEEN).await;
    assert_eq!(number(&seen[4..]), 7);
}

#[tokio::test]
async fn what_people_have_scored_is_written_down_once_the_round_is_over() {
    let world = World::with(arena).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.walk(2, 1).await;
    one.until(PLAYS).await;
    one.say(99, |body| {
        body.write_i32(CLOCK);
        body.write_i32(1);
    })
    .await;
    let right = Score {
        user: 1,
        team: 1,
        score: 0,
        team_score: 0,
    };
    world
        .keeps(
            |tables| {
                let rounds = tables.scores.iter();
                rounds
                    .map(|(room, round)| (*room, round.scores.clone()))
                    .collect::<Vec<_>>()
            },
            vec![(1, vec![right])],
        )
        .await;
}
