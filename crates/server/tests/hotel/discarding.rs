//! Furniture that somebody does away with, over a connection.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::Kind;
use octane_protocol::PacketReader;
use octane_server::chest::StoredChest;
use octane_server::furniture::{Article, Category};
use octane_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const REMOVED: u16 = 2813;
const OUT_OF_DATE: u16 = 3151;

/// Five pieces of which one is a poster of its own and one a chest with 50 coins, and one that somebody else has.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    let mut chest = Article {
        category: Category::MoneyChest,
        ..sample::article(2)
    };
    Arc::make_mut(&mut chest.definition).kind = Kind::named("wf_storage_coins1");
    tables.catalogue = vec![
        Article {
            category: Category::Poster,
            ..sample::article(1)
        },
        chest,
    ];
    let mut things: Vec<_> = (5..=9).map(|id| sample::stored(id, 1)).collect();
    "7".clone_into(&mut things[2].state);
    things[4].article = 2;
    things[4].chest = Some(StoredChest {
        coins: 50,
        ..StoredChest::default()
    });
    tables.money.insert((1, -1), 100);
    things.push(sample::stored(10, 2));
    tables.furniture = things.into_iter().map(|item| (item.id, item)).collect();
    with(tables, 1, |account| grant(account, "cmd_empty"));
}

async fn throw_away(client: &mut Client, item: i32, count: i32) {
    client
        .say(10_018, |body| {
            body.write_i32(item);
            body.write_i32(count);
        })
        .await;
    tokio::time::sleep(Duration::from_millis(520)).await;
}

fn left(tables: &Tables) -> Vec<i32> {
    let mut left: Vec<i32> = tables.furniture.keys().copied().collect();
    left.sort_unstable();
    left
}

#[tokio::test]
async fn pieces_go_by_as_many_as_are_alike() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.say(3150, |_| ()).await;
    // There are three of the first, and nobody has as many as four; and theirs is another matter.
    for (item, count) in [(5, 4), (5, 0), (9, 2), (10, 1)] {
        throw_away(&mut one, item, count).await;
    }
    assert!(!one.so_far().await.contains(&REMOVED));
    throw_away(&mut one, 5, 2).await;
    let told = one.until(REMOVED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!([(); 2].map(|()| body.read_i32().unwrap()), [2, 5]);
    one.until(OUT_OF_DATE).await;
    world.wait_for(|tables| tables.furniture.len() == 4).await;
    throw_away(&mut one, 7, 1).await;
    world.wait_for(|tables| tables.furniture.len() == 3).await;
    assert!(world.change(|tables| left(tables)).ends_with(&[9, 10]));
    // Whoever throws a chest away has what was in it.
    throw_away(&mut one, 9, 1).await;
    world.wait_for(|tables| tables.money[&(1, -1)] == 150).await;
    world.wait_for(|tables| tables.furniture.len() == 2).await;
}

#[tokio::test]
async fn everything_goes_once_somebody_means_it() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    one.say(3150, |_| ()).await;
    talk(&mut one, ":empty").await;
    told(
        &mut one,
        "This will remove all items from your inventory. Type :empty Yes to continue!",
    )
    .await;
    // With more behind it, any other word does nothing at all.
    talk(&mut one, ":empty no really").await;
    world.keeps(|tables| tables.furniture.len(), 6).await;
    // A "yes" is one in any case, once there is something behind it.
    talk(&mut one, ":empty YES at last").await;
    told(&mut one, "Inventory cleared!").await;
    world.keeps(left, vec![10]).await;
    world.keeps(|tables| tables.money[&(1, -1)], 150).await;
}
