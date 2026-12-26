//! What a client is told of the bots somebody has, and what it may have one say.

use polaris_game::furniture::Owner;
use polaris_game::room::bot::Patter;
use polaris_game::room::profile::Gender;
use polaris_game::{Bot, BotId};
use polaris_server::bot::{PatterLimits, packet, read_patter};
use polaris_server::chat::without_markup;
use polaris_server::sample;

use crate::{Fields, lines_of};

const GOLDEN: &str = include_str!("../golden/bots.txt");

fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

fn bot(line: &mut Fields) -> Bot {
    Bot {
        id: BotId::new(line.read()),
        name: line.unescaped(),
        motto: line.unescaped(),
        figure: line.unescaped(),
        gender: if line.text() == "F" {
            Gender::Female
        } else {
            Gender::Male
        },
        owner: Owner {
            id: line.read(),
            name: line.unescaped().into(),
        },
        ..sample::bot(1, 1)
    }
}

#[test]
fn the_bots_somebody_has_are_told_the_same() {
    let mut bots = lines("bot").map(|mut line| bot(&mut line));
    for mut line in lines("bots") {
        // As many as there are in theirs, which says so after its length and its header.
        let theirs = line.text();
        let count = usize::from_str_radix(&theirs[12..20], 16).unwrap();
        let ours: Vec<Bot> = bots.by_ref().take(count).collect();
        let ours: Vec<&Bot> = ours.iter().collect();
        assert_eq!(crate::hex(&packet::inventory(&ours).unwrap()), theirs);
    }
    assert_eq!(bots.count(), 0, "every one has been told of");
}

#[test]
fn a_bot_comes_and_goes_the_same() {
    for mut line in lines("moves") {
        let bot = bot(&mut line);
        line.compare("added", &packet::added(&bot).unwrap());
        line.compare("removed", &packet::removed(bot.id).unwrap());
    }
}

#[test]
fn the_same_is_left_of_a_text_without_its_markup() {
    for mut line in lines("plain") {
        let text = line.unescaped();
        assert_eq!(without_markup(&text), line.unescaped(), "{text:?}");
    }
}

#[test]
fn a_bot_is_taught_to_say_the_same() {
    let limits = PatterLimits {
        length: 120,
        least_wait: 5,
        longest_wait: 32_767,
    };
    for mut line in lines("patter") {
        let sent = line.unescaped();
        let ours = read_patter(&sent, &limits, str::to_owned).unwrap_or_else(|| Patter {
            lines: vec!["before".to_owned()],
            is_spoken: true,
            is_shuffled: true,
            every: 12_345,
        });
        let theirs: [bool; 2] = [line.read(), line.read()];
        assert_eq!([ours.is_spoken, ours.is_shuffled], theirs, "{sent:?}");
        let every: u32 = line.read();
        assert_eq!(ours.every, every, "{sent:?}");
        let said: String = ours.lines.iter().flat_map(|l| [l, "|"]).collect();
        assert_eq!(said, line.unescaped(), "{sent:?}");
    }
}
