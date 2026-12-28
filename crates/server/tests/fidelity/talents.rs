//! What clients are told of talents, held to what the emulator's own classes answered.

use polaris_server::achievement::{Achievement, Achievements, Level, Progress};
use polaris_server::furniture::Catalogue;
use polaris_server::purse::Currency;
use polaris_server::sample;
use polaris_server::talent::{StoredLevel, Talents, Track, packet};

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_TALENTS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/talents.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

fn walk() -> Achievement {
    let level = |(level, needed)| Level {
        level,
        reward: 0,
        currency: Currency::CREDITS,
        points: 0,
        needed,
    };
    Achievement {
        id: 4,
        name: "Walk".to_owned(),
        category: "explore".to_owned(),
        subcategory: String::new(),
        state: 1,
        display: 0,
        levels: [(1, 2), (2, 5), (3, 9)]
            .map(level)
            .map(|level| (level.level, level))
            .into(),
    }
}

/// Citizens have four levels, one of which asks for a level that is not there. Helpers have none.
fn talents() -> Talents {
    let level = |level, tasks: (&str, &str), rewards: (&str, &str), club_days| StoredLevel {
        track: "citizenship".to_owned(),
        level,
        achievements: tasks.0.to_owned(),
        levels: tasks.1.to_owned(),
        furniture: rewards.0.to_owned(),
        perks: rewards.1.to_owned(),
        badges: String::new(),
        club_days,
    };
    let stored = [
        level(0, ("", ""), ("", ""), 0),
        level(1, ("4", "2"), ("6", "TRADE,CITIZEN"), 0),
        level(2, ("ACH_Walk", "3"), ("", "VOTE"), 14),
        level(3, ("Walk", "7"), ("6", ""), 3),
    ];
    let known: Achievements = [walk()].into_iter().collect();
    let mut chair = sample::article(6);
    let mut definition = (*chair.definition).clone();
    "chair*2".clone_into(&mut definition.name);
    chair.definition = definition.into();
    let catalogue: Catalogue = [chair].into_iter().collect();
    Talents::new(&stored, &known, &catalogue)
}

#[test]
#[ignore = "talents.txt is made, and is still to be put into tests/golden by hand"]
fn what_somebody_becomes_is_told_as_the_emulator_tells_it() {
    let golden = golden();
    let talents = talents();
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.rsplit_once('\t').unwrap();
        let words: Vec<_> = what.split(' ').collect();
        let number = |word: &str| word.parse::<i32>().unwrap();
        let track = |word: &str| Track::named(word).unwrap();
        let ours = match *words.as_slice() {
            ["track", name, at, far] => {
                let progress = Progress {
                    of: [("Walk".to_owned(), number(far))].into(),
                    ..Progress::default()
                };
                packet::track(&talents, track(name), number(at), &progress)
            }
            ["reached", level] => {
                let level =
                    &talents.of(Track::Citizenship)[usize::try_from(number(level)).unwrap()];
                packet::reached(Track::Citizenship, level)
            }
            ["standing", name, at] => {
                let track = track(name);
                packet::standing(track, number(at), talents.highest(track))
            }
            ["club"] => packet::free_club(),
            _ => panic!("{what}"),
        };
        assert_eq!(hex(&ours.unwrap()), right, "{what}");
        lines += 1;
    }
    assert_eq!(lines, 27);
}
