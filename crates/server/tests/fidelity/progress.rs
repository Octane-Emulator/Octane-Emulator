//! How far wired may get people further with what the whole hotel counts.
//!
//! `tests/golden/wired_allowance.txt` has settings and takings at random. A `policy` is whether wired may do anything, how
//! much of each somebody gets, in how many seconds, and the list of what it may do something with; `<` is what comes of
//! that: how much, in how many seconds, and all there is on the list, or `-` for nothing. A `limiter` has room for so many
//! people and things. What follows is taken from that: at which millisecond, by whom, of what, how much, how much of it there is
//! in so many seconds, and how much of it they get.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use polaris_server::wired::progress::{Policy, Ration, Rations};

const GOLDEN: &str = include_str!("../golden/wired_allowance.txt");

fn ration(name: &str) -> Ration {
    let (kind, name) = name.split_once(':').unwrap();
    match kind {
        "achievement" => Ration::Achievement(name.to_owned()),
        "reward_track" => Ration::Track(name.to_owned()),
        _ => panic!("what is this: {kind}"),
    }
}

#[test]
fn wired_may_do_as_much_as_the_emulator_lets_it() {
    let start = Instant::now();
    let mut policy = Policy::default();
    let mut rations = Rations::default();
    let mut taken = 0;
    for line in GOLDEN.split('\n').filter(|line| !line.is_empty()) {
        let (word, rest) = line.split_once(' ').unwrap();
        match word {
            "policy" => {
                let words: Vec<&str> = rest.splitn(4, ' ').collect();
                let allowed = crate::Fields(words[3].split('\t')).unescaped();
                let [is_on, most, seconds] = [0, 1, 2].map(|at| words[at].parse::<i32>().unwrap());
                policy = Policy::new(is_on == 1, &allowed, most, seconds);
            }
            "<" if rest == "-" => assert!(policy.allowed.is_empty(), "{policy:?}"),
            "<" => {
                let words: Vec<&str> = rest.splitn(3, ' ').collect();
                let allowed: BTreeSet<String> = words[2].split('|').map(str::to_owned).collect();
                assert_eq!(*policy.allowed, allowed);
                assert_eq!(policy.most.to_string(), words[0]);
                assert_eq!(policy.window.as_secs().to_string(), words[1]);
            }
            "limiter" => rations = Rations::of(rest.parse().unwrap()),
            "take" => {
                let words: Vec<&str> = rest.split(' ').collect();
                let number = |at: usize| words[at].parse::<i32>().unwrap();
                let now = start + Duration::from_millis(words[0].parse().unwrap());
                let policy = Policy::new(true, "Tag", number(4), number(5));
                let given = rations.take(number(1), &ration(words[2]), number(3), &policy, now);
                assert_eq!(given, number(6), "{line}");
                taken += 1;
            }
            _ => assert_eq!(word, "#"),
        }
    }
    assert_eq!(taken, 1000);
}
