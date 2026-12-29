//! What clients are told of the tasks of the day, held to what the emulator's own manager answered.

use std::sync::Arc;

use polaris_game::Goal;
use polaris_game::furniture::{Definition, Mount};
use polaris_server::furniture::{Article, Catalogue, Sort};
use polaris_server::prize::Reward;
use polaris_server::sample;
use polaris_server::task::{Effort, Shown, Status, Task, packet};

use super::hex;

/// Everything that can be given, and what cannot.
pub(crate) const REWARDS: [(&str, &str); 17] = [
    ("duckets", ""),
    ("diamonds", ""),
    ("credits", "x"),
    ("badge", "ACH_1"),
    ("furni", "chair"),
    ("furni", "poster"),
    ("furni", "wide"),
    ("furni", "nothing"),
    ("habbicon", "12"),
    ("habbicon", "x"),
    ("bot", "generic;name:Al;figure:hd-1;gender:F"),
    ("bot", "name:Al"),
    ("pet", "15 2 ff00ff My Horse"),
    ("pet", "15"),
    ("pet", "dog"),
    ("gold", "bar"),
    ("Badge", "B"),
];

pub(crate) fn reward(index: usize, amount: i32) -> Reward {
    let (kind, extra) = REWARDS[index];
    Reward {
        kind: kind.to_owned(),
        extra: extra.to_owned(),
        amount,
    }
}

/// The furniture there is.
pub(crate) fn catalogue() -> Catalogue {
    let piece = |(id, name, sprite, sort): (i32, &str, i32, Sort)| Article {
        sort,
        definition: Arc::new(Definition {
            sprite,
            mount: if sort == Sort::Wall {
                Mount::Wall
            } else {
                Mount::Floor
            },
            name: name.to_owned(),
            ..Definition::clone(&sample::article(id).definition)
        }),
        ..sample::article(id)
    };
    let pieces = [
        (1, "chair", 31, Sort::Floor),
        (2, "poster", 42, Sort::Wall),
        (3, "wide", 40_000, Sort::Floor),
    ];
    pieces.map(piece).into_iter().collect()
}

fn status(number: i32) -> Status {
    match number {
        1 => Status::Completed,
        2 => Status::Claimed,
        _ => Status::Open,
    }
}

fn task(index: i32) -> Task {
    Task {
        id: index + 1,
        code: format!("task{index}"),
        goal: Goal::Talk,
        needed: index.max(1),
        is_bonus: index % 2 == 1,
        reward: reward(index.try_into().unwrap(), index * 3),
        page: format!("page{index}"),
        image: format!("v{index}"),
        order: index,
        open_to: polaris_game::OpenTo::None,
    }
}

fn shown(task: &Task) -> Shown<'_> {
    let index = task.order;
    let effort = Effort {
        repeats: 5,
        status: status(index % 3),
    };
    Shown {
        number: task.id.into(),
        task,
        effort: if index == 0 {
            Effort::default()
        } else {
            effort
        },
        left: if index % 4 == 3 {
            -1
        } else {
            (100 + index).into()
        },
    }
}

#[test]
#[ignore = "tasks.txt is made, and is still to be put into tests/golden by hand"]
fn tasks_are_shown_as_the_emulator_shows_them() {
    let path = std::env::var("POLARIS_TASKS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/tasks.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let catalogue = catalogue();
    let tasks: Vec<Task> = (0..17).map(task).collect();
    let mut count = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        let words: Vec<&str> = what.split(' ').collect();
        let effort = |number: &str| {
            let number = number.parse().unwrap();
            Effort {
                repeats: number + 1,
                status: status(number),
            }
        };
        let packet = match words[..] {
            ["bonus", index] => {
                let index: usize = index.parse().unwrap();
                packet::bonus(shown(&tasks[index]), &catalogue)
            }
            ["list"] => packet::list(&tasks.iter().map(shown).collect::<Vec<_>>(), &catalogue),
            ["none"] => packet::list(&[], &catalogue),
            ["moved", status] => packet::moved(7, effort(status), Some(500)),
            ["old", status] => packet::moved(100_000_007, effort(status), None),
            _ => panic!("nobody knows what {what} is"),
        };
        assert_eq!(hex(&packet.unwrap()), right, "{what}");
        count += 1;
    }
    assert_eq!(count, 17 + 2 + 6);
}
