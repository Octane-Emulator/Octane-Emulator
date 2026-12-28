//! What clients are told of reward tracks, held to what the emulator's own manager answered.

use std::collections::BTreeMap;

use polaris_game::Goal;
use polaris_protocol::{Packet, WriteError};
use polaris_server::track::edit::Outcome;
use polaris_server::track::{
    Claim, Journeys, Level, Premium, Prize, Task, Times, Track, Tracks, Upgrade, packet,
};

use super::hex;
use super::tasks::{catalogue, reward};

/// For how long prizes can be taken after the end.
const GRACE: i64 = 100;

fn level(number: i32, times: i32) -> Level {
    Level {
        needed: number * times,
        points: number * 5 + times,
        is_premium: number == 2,
    }
}

fn track(id: &str, theme: &str, order: i32, (starts_at, ends_at): (i64, i64)) -> Track {
    let task = |number: i32| {
        let goal = if number == 1 { Goal::Talk } else { Goal::Wave };
        Task {
            id: format!("task{number}"),
            action: (if number == 1 { "TALK_IN_ROOM" } else { "wave" }).to_owned(),
            goal: Some(goal),
            detail: format!("p{number}"),
            is_premium: number == 2,
            order: number,
            levels: [3, 2, 1].map(|of| level(of, number)).into(),
        }
    };
    let prize = |index: usize| {
        let number = i32::try_from(index).unwrap();
        Prize {
            id: format!("prize{index}"),
            needed: number * 10,
            picture: if index == 1 { 40_000 } else { number * 7 },
            reward: reward(index, number),
            is_premium: index % 3 == 1,
            order: 50 - number,
        }
    };
    Track {
        id: id.to_owned(),
        theme: theme.to_owned(),
        order,
        starts_at,
        ends_at,
        has_premium: true,
        premium: Premium {
            boost: 2.25,
            at_once: 11,
            diamonds: 12,
            credits: 13,
        },
        made_at: 0,
        is_on: true,
        tasks: vec![task(2), task(1)],
        prizes: (0..17).map(prize).collect(),
        texts: BTreeMap::new(),
    }
    .sorted()
}

/// The one that is always there, the one that ends, and the one that is still to come.
fn all() -> [Track; 3] {
    let text = |name: &str, text: &str| (name.to_owned(), text.to_owned());
    let mut plain = track("plain", "red", 2, (0, 0));
    plain.has_premium = false;
    plain.premium.boost = 1.5;
    let mut summer = track("summer", "blue", 1, (100, 200));
    summer.texts = [text("name", "Summer é"), text("about", "Hot")].into();
    let mut later = track("later", "x", 3, (500, 0));
    later.premium.boost = 0.0;
    later.texts = [text("name", "Later")].into();
    for prize in &mut later.prizes {
        let number = 50 - prize.order;
        *prize = Prize {
            needed: 10,
            picture: number,
            reward: reward(0, number),
            is_premium: false,
            ..prize.clone()
        };
    }
    [summer, plain, later.sorted()]
}

/// How far each of four people is.
fn journeys(person: i32) -> Journeys {
    let mut journeys = Journeys::default();
    for track in ["plain", "summer", "later"] {
        let journey = journeys.on_mut(track);
        journey.points = person * 55;
        journey.has_paid = person > 1;
        if person > 0 {
            let now = person + 1;
            journey
                .times
                .insert("task1".to_owned(), Times { now, most: now });
        }
        let taken = (0..17).filter(|index| match person {
            1 => [0, 2].contains(index),
            2 => index % 3 != 1,
            3 => true,
            _ => false,
        });
        journey.taken = taken.map(|index| format!("prize{index}")).collect();
    }
    journeys
}

fn answer(what: &str) -> Result<Packet, WriteError> {
    let all = all();
    let tracks: Tracks = all.iter().cloned().collect();
    let catalogue = catalogue();
    let words: Vec<&str> = what.split(' ').collect();
    let number = |word: &str| word.parse::<i32>().unwrap();
    match words[..] {
        ["nothing"] => {
            let none = (Tracks::default(), Journeys::default());
            packet::list(&none.0, &none.1, &catalogue, (0, GRACE), true)
        }
        ["list", person, now] => {
            let person = number(person);
            let when = (number(now).into(), GRACE);
            packet::list(&tracks, &journeys(person), &catalogue, when, person == 1)
        }
        ["texts", now] => packet::texts(&tracks, number(now).into(), GRACE),
        ["records"] => {
            let taken = [(("summer".to_owned(), "prize3".to_owned()), 4)].into();
            // Whoever changes tracks sees those that are off as well.
            let [summer, mut plain, later] = all;
            plain.is_on = false;
            packet::records(&[summer, plain, later], &taken)
        }
        ["moved"] => packet::moved("summer", "task1", 3, 44),
        ["claimed", code] => {
            let claims = [
                (0, Claim::Done),
                (2, Claim::NoTrack),
                (3, Claim::NoPrize),
                (5, Claim::TooFar),
                (6, Claim::Taken),
                (7, Claim::Failed),
                (8, Claim::NotPaid),
            ];
            let claim = BTreeMap::from(claims)[&number(code)];
            packet::claimed("summer", "prize1", claim)
        }
        ["upgraded", code] => {
            let upgrades = [
                (0, Upgrade::Done),
                (2, Upgrade::NoTrack),
                (4, Upgrade::NotForSale),
                (5, Upgrade::Had),
                (7, Upgrade::NoCredits),
                (8, Upgrade::NoDiamonds),
                (9, Upgrade::Failed),
            ];
            let upgrade = BTreeMap::from(upgrades)[&number(code)];
            packet::upgraded("summer", upgrade, 9)
        }
        ["edited"] => packet::edited(&Outcome {
            problem: None,
            what: "task".to_owned(),
            track: "summer".to_owned(),
            id: "task1".to_owned(),
        }),
        ["refused"] => packet::edited(&Outcome {
            problem: Some("No permission".to_owned()),
            ..Outcome::default()
        }),
        ["found"] => {
            let pieces = ["chair", "poster"].map(|name| catalogue.called(name).unwrap());
            packet::furniture("a", &pieces)
        }
        _ => panic!("nobody knows what {what} is"),
    }
}

#[test]
#[ignore = "tracks.txt is made, and is still to be put into tests/golden by hand"]
fn tracks_are_shown_as_the_emulator_shows_them() {
    let path = std::env::var("POLARIS_TRACKS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/tracks.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        assert_eq!(hex(&answer(what).unwrap()), right, "{what}");
        count += 1;
    }
    assert_eq!(count, 45);
}
