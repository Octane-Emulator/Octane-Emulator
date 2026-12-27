//! What two who trade are told, held to the emulator's own packets.

use std::sync::Arc;

use polaris_game::furniture::{Kind, Limited, Mount};
use polaris_game::{Definition, Item, ItemId, VisitId};
use polaris_protocol::{Packet, WriteError};
use polaris_server::furniture::{Article, Category};
use polaris_server::sample;
use polaris_server::trade::packet::{self, Why};
use polaris_server::trade::{Obstacle, Offer, Side, Trade};

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_TRADE_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/trade.txt").into());
    std::fs::read_to_string(path).unwrap()
}

/// Something that is offered: its number, behaviour, name and state, and whether it stacks.
fn offer(id: i32, behaviour: &str, name: &str, state: &str, stacks: bool) -> Offer {
    let on_wall = ["post.it", "poster"].contains(&name);
    let article = Article {
        category: Category::of(behaviour, name),
        is_stackable: stacks,
        definition: Arc::new(Definition {
            sprite: if id > 20 { id + 22 } else { id + 29 },
            mount: if on_wall { Mount::Wall } else { Mount::Floor },
            kind: Kind::of(behaviour, name, name),
            service: polaris_game::furniture::Service::default(),
            name: name.to_owned(),
            ..Definition::clone(&sample::article(1).definition)
        }),
        ..sample::article(1)
    };
    let credits = match name {
        "CF_50_bar" => 50,
        "CF_20_bag" => 20,
        _ => 0,
    };
    let item = Item {
        id: ItemId::new(id),
        definition: Arc::clone(&article.definition),
        state: state.to_owned(),
        limited: (name == "rare").then_some(Limited { number: 3, of: 10 }),
        ..sample::item(id, 7)
    };
    Offer {
        item,
        article,
        credits,
    }
}

fn trade() -> Trade {
    let side = |user| {
        let number = u64::try_from(user).unwrap();
        Side::new(user, VisitId::new(number), 0)
    };
    Trade {
        room: 1,
        sides: [side(7), side(9)],
        is_settled: false,
    }
}

fn answer(what: &str) -> Result<Packet, WriteError> {
    let mut trade = trade();
    let (about, number) = what.rsplit_once(' ').unwrap_or((what, ""));
    if let Ok(number) = number.parse::<i32>() {
        let obstacles = [
            Obstacle::HotelForbids,
            Obstacle::NotAllowed,
            Obstacle::OtherNotAllowed,
            Obstacle::RoomForbids,
            Obstacle::Busy,
            Obstacle::OtherBusy,
        ];
        return match about {
            "called off" => packet::stopped(number, Why::CalledOff),
            "not there" => packet::stopped(number, Why::NotThere),
            _ => {
                let why = obstacles.into_iter().find(|&why| why as i32 == number);
                let name = if [4, 8].contains(&number) { "Zoë" } else { "" };
                packet::cannot_begin(why.unwrap(), name)
            }
        };
    }
    match what {
        "begun" => packet::begun(&trade),
        "nothing" => packet::offers(&trade),
        "accepts not" => packet::accepted(&trade.sides[0]),
        "accepts" => {
            trade.sides[0].has_accepted = true;
            packet::accepted(&trade.sides[0])
        }
        "offers" => {
            trade.sides[0].offers = vec![
                offer(11, "default", "chair", "1", true),
                offer(12, "default", "CF_50_bar", "", true),
                offer(13, "default", "rare", "2", true),
            ];
            trade.sides[1].offers = vec![
                offer(21, "postit", "post.it", "7", true),
                offer(22, "default", "poster", "56", false),
                offer(23, "default", "song_disk", "Zoë\n1\n900", false),
                offer(24, "default", "CF_20_bag", "0", true),
            ];
            packet::offers(&trade)
        }
        "confirm" => packet::confirm(),
        "closed" => packet::window_closed(),
        "over" => packet::over(),
        other => panic!("nobody is told of {other}"),
    }
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn who_trades_is_told_the_same() {
    let golden = golden();
    let mut count = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, expected) = line.split_once('\t').unwrap();
        assert_eq!(hex(&answer(what).unwrap()), expected, "{what}");
        count += 1;
    }
    assert_eq!(count, 16);
}
