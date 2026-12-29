//! What clients are told of quests, held to what the emulator's own manager answered.

use polaris_game::Goal;
use polaris_protocol::{Packet, WriteError};
use polaris_server::purse::Currency;
use polaris_server::quest::{Pursuit, Pursuits, Quest, Quests, packet};

use super::hex;

/// Any moment will do that is after those the answers were made with.
const NOW: i64 = 1_800_000_000;
const TODAY: i64 = i32::MAX as i64;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_QUESTS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/quests.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn quest(id: i32, campaign: &str, order: i32, goal: Goal) -> Quest {
    Quest {
        id,
        campaign: campaign.to_owned(),
        code: format!("{campaign}_{id}"),
        chain: format!("chain{id}"),
        order,
        goal,
        needed: id + 2,
        currency: Currency::new(id % 3),
        reward: id * 10,
        badge: String::new(),
        is_easy: ![2, 3, 8, 9].contains(&id),
        is_daily: campaign == "daily",
        lasts: match id {
            4 => 3600,
            5 => 7200,
            9 => 60,
            _ => 0,
        },
        page: format!("page{id}"),
        image: format!("v{id}"),
        starts_at: 0,
        ends_at: i64::from(id == 9),
        open_to: polaris_game::OpenTo::None,
    }
}

fn quests() -> Quests {
    let quests = [
        quest(1, "chat", 1, Goal::Talk),
        quest(2, "chat", 2, Goal::PlaceFurniture),
        quest(3, "walk", 1, Goal::UseTeleporter),
        quest(4, "advent", 5, Goal::Wave),
        quest(5, "advent", 9, Goal::Dance),
        quest(6, "daily", 1, Goal::Swim),
        quest(7, "daily", 2, Goal::FeedPet),
        quest(8, "daily", 3, Goal::MoveFurniture),
        quest(9, "over", 1, Goal::WearBadge),
    ];
    quests.into_iter().collect()
}

/// How far each of five people is.
fn people() -> [Pursuits; 5] {
    let of = |known: &[(i32, i32, bool, i64, i64)]| {
        let known = known.iter();
        let pursuits = known.map(|&(id, progress, is_accepted, accepted_at, completed_at)| {
            let pursuit = Pursuit {
                progress,
                is_accepted,
                accepted_at,
                completed_at,
            };
            (id, pursuit)
        });
        Pursuits(pursuits.collect())
    };
    [
        of(&[]),
        of(&[(1, 2, true, 5, 0), (3, 5, false, 0, 9), (4, 1, false, 9, 0)]),
        of(&[
            (1, 3, false, 5, 9),
            (2, 1, false, 0, 9),
            (4, 6, false, 1, 9),
            (5, 99, true, 1, 0),
            (6, 8, false, 1, TODAY),
        ]),
        of(&[
            (4, 6, false, 1, 9),
            (5, 7, false, 1, 9),
            (7, 1, true, 1, 0),
            (6, 8, false, 1, 9),
        ]),
        of(&[
            (6, 8, false, 1, TODAY),
            (7, 9, false, 1, TODAY),
            (8, 9, false, 1, TODAY),
        ]),
    ]
}

fn answer(what: &str) -> Result<Packet, WriteError> {
    let known = quests();
    let words: Vec<&str> = what.split(' ').collect();
    if let ["goal", goal] = words[..] {
        let goal = Goal::named(goal).unwrap();
        let one = quest(1, "chat", 1, goal);
        return packet::tracked(&known.show(&one, &Pursuits::default(), NOW));
    }
    let person: usize = words[0].parse().unwrap();
    let pursuits = &people()[person];
    let show = |id: i32| known.show(known.get(id).unwrap(), pursuits, NOW);
    match words[1..] {
        ["list"] => packet::list(&known.list(false, pursuits, NOW), true),
        ["seasonal"] => packet::seasonal(&known.list(true, pursuits, NOW)),
        ["today", is_easy, index] => {
            let which = (is_easy == "true", index.parse().unwrap());
            let (quest, left) = known.of_today(which, pursuits, NOW);
            let shown = quest.map(|quest| known.show(quest, pursuits, NOW));
            packet::of_today(shown.as_ref(), left)
        }
        ["tracked", id] => packet::tracked(&show(id.parse().unwrap())),
        ["stopped"] => packet::stopped(&show(2), false),
        ["over"] => packet::stopped(&show(9), true),
        ["completed"] => packet::completed(&show(1)),
        _ => panic!("nobody knows what {what} is"),
    }
}

#[test]
#[ignore = "quests.txt is made, and is still to be put into tests/golden by hand"]
fn quests_are_shown_as_the_emulator_shows_them() {
    let golden = golden();
    let lines = golden.lines().filter(|line| !line.starts_with('#'));
    let mut count = 0;
    for line in lines {
        let (what, right) = line.split_once('\t').unwrap();
        let packet = answer(what).unwrap();
        assert_eq!(hex(&packet), right, "{what}");
        count += 1;
    }
    assert_eq!(count, 5 * 22 + Goal::ALL.len());
}
