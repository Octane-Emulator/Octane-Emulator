//! What clients are told of what is achieved, held to what the emulator's own classes answered.

use polaris_server::achievement::{
    Achievement, Achievements, Badge, Level, Progress, Worn, packet,
};
use polaris_server::friend::packet::achieved;
use polaris_server::purse::Currency;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_ACHIEVEMENTS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/achievements.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

/// An achievement with these levels: which, how much of what one gets for it, how many points, and how far it is.
fn made(id: i32, name: &str, category: &str, levels: &[[i32; 5]]) -> Achievement {
    let levels = levels
        .iter()
        .map(|&[level, reward, currency, points, needed]| Level {
            level,
            reward,
            currency: Currency::new(currency),
            points,
            needed,
        });
    Achievement {
        id,
        name: name.to_owned(),
        category: category.to_owned(),
        subcategory: String::new(),
        state: 3,
        display: 0,
        levels: levels.map(|level| (level.level, level)).collect(),
    }
}

fn all() -> Achievements {
    let walk = [[1, 10, 0, 5, 2], [2, 20, -1, 7, 5], [3, 30, 5, 9, 9]];
    let walk = Achievement {
        subcategory: "lost".to_owned(),
        state: 1,
        display: 2,
        ..made(4, "Walk", "explore", &walk)
    };
    let odd = made(
        8,
        "ACH_Odd",
        "room_builder",
        &[[1, 0, 0, 0, 1], [3, 1, 5, 1, 4]],
    );
    [walk, odd].into_iter().collect()
}

#[test]
#[ignore = "achievements.txt is made, and is still to be put into tests/golden by hand"]
fn what_is_achieved_is_told_as_the_emulator_tells_it() {
    let golden = golden();
    let all = all();
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.rsplit_once('\t').unwrap();
        let words: Vec<_> = what.split(' ').collect();
        let far = |word: &str| word.parse::<i32>().unwrap();
        let badge = |code: &str, owners, worn| Badge {
            id: 77,
            code: code.to_owned(),
            owners,
            worn,
        };
        let ours = match *words.as_slice() {
            ["all", walk, odd] => {
                let of = [("Walk", walk), ("ACH_Odd", odd)];
                let of = of.map(|(name, to)| (name.to_owned(), far(to))).into();
                let progress = Progress {
                    of,
                    ..Progress::default()
                };
                packet::all(&all, &progress)
            }
            ["further", name, to] => packet::further(all.named(name).unwrap(), far(to).max(0)),
            ["reached", name, level] => {
                let achievement = all.named(name).unwrap();
                let level = &achievement.levels[&far(level)];
                packet::reached(achievement, level, &badge("", 1, vec![]))
            }
            ["levels"] => packet::levels(&all),
            ["friend"] => achieved(12, "ACH_Walk2"),
            ["worn", owners] => {
                let worn = Worn {
                    slot: 2,
                    code: "ACH_Walk2".to_owned(),
                    owners: far(owners),
                };
                packet::worn(12, &[worn])
            }
            _ => panic!("{what}"),
        };
        assert_eq!(hex(&ours.unwrap()), right, "{what}");
        lines += 1;
    }
    assert_eq!(lines, 35);
}
