//! What clients are told of bots, held to the reference implementation byte for byte.
//!
//! `tests/golden/bots.txt` was written by the emulator's own composers. Its first lines say what each
//! field is.

use polaris_game::furniture::Owner;
use polaris_game::room::bot::{Patter, Trade};
use polaris_game::room::packet::{self, BotRefusal};
use polaris_game::room::profile::{Gender, NameStyle};
use polaris_game::{Bot, BotId, Direction, Emotion, Line, Position, Unit, Voice};
use polaris_protocol::Packet;

const GOLDEN: &str = include_str!("../../golden/bots.txt");

/// The fields of one line, taken in order.
struct Fields(std::str::Split<'static, char>);

impl Fields {
    fn text(&mut self) -> String {
        self.0.next().expect("another field").to_owned()
    }

    fn read<T: std::str::FromStr>(&mut self) -> T {
        let field = self.text();
        field
            .parse()
            .unwrap_or_else(|_| panic!("a field that cannot be read: {field:?}"))
    }

    fn bot(&mut self) -> Bot {
        Bot {
            id: BotId::new(self.read()),
            name: self.text(),
            motto: self.text(),
            figure: self.text(),
            gender: match self.text().as_str() {
                "M" => Gender::Male,
                "F" => Gender::Female,
                other => panic!("a gender that is neither: {other}"),
            },
            owner: Owner {
                id: self.read(),
                name: self.text().into(),
            },
            trade: Trade::None,
            dance: 0,
            effect: 0,
            bubble: 31,
            roams: false,
            patter: Patter::default(),
        }
    }
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

#[test]
fn bots_are_told_of_as_the_emulator_tells_of_them() {
    let mut bots: Vec<(Bot, Unit)> = Vec::new();
    let mut compared = 0;

    let lines = GOLDEN.lines().filter(|line| !line.starts_with('#'));
    for line in lines {
        let mut line = Fields(line.split('\t'));
        let kind = line.text();
        let ours = match kind.as_str() {
            "bot" => {
                // The bots line before was the last to speak for those before it.
                let bot = line.bot();
                let unit = Unit::new(
                    line.read(),
                    Position::new(line.read(), line.read()),
                    line.read(),
                    Direction::from_rotation(line.read()),
                );
                bots.push((bot, unit));
                continue;
            }
            "bots" => {
                let ours = packet::bots(bots.iter().map(|(bot, unit)| (bot, unit)));
                assert_eq!(hex(&ours.unwrap()), line.text(), "{bots:#?}");
                bots.clear();
                compared += 1;
                continue;
            }
            // What the emulator sends of a bot by itself is what it sends of a list of one.
            "again" => continue,
            "setting" => {
                let bot = line.bot();
                let (is_spoken, is_shuffled, every) = (line.read(), line.read(), line.read());
                let lines = line.text();
                let patter = Patter {
                    lines: lines.split_terminator('|').map(str::to_owned).collect(),
                    is_spoken,
                    is_shuffled,
                    every,
                };
                packet::bot_setting(&Bot { patter, ..bot }, line.read())
            }
            "skills" => packet::bot_skills(BotId::new(line.read())),
            "menu" => packet::bot_menu(BotId::new(line.read())),
            "refused" => packet::bot_refused(match line.read::<i32>() {
                2 => BotRefusal::TooMany,
                3 => BotRefusal::SquareTaken,
                4 => BotRefusal::BadName,
                other => panic!("no such refusal: {other}"),
            }),
            "says" => {
                let unit = line.read();
                let said = Line {
                    voice: Voice::Talk,
                    text: line.text(),
                    emotion: Emotion::None,
                    bubble: line.read(),
                    colour: String::new(),
                    stirs: None,
                };
                packet::line(&said, unit, &NameStyle::default())
            }
            other => panic!("no such line: {other}"),
        };
        assert_eq!(hex(&ours.unwrap()), line.text(), "{kind}");
        compared += 1;
    }
    assert_eq!(compared, 82);
}

/// A bot by itself is told of in the same words as in a list, so one recording holds for both.
#[test]
fn the_emulator_tells_of_one_bot_as_of_a_list_of_one() {
    let lines: Vec<&str> = GOLDEN.lines().collect();
    let pairs = lines
        .windows(2)
        .filter_map(|pair| <[&str; 2]>::try_from(pair).ok())
        .filter_map(|[list, again]| {
            list.strip_prefix("bots\t")
                .zip(again.strip_prefix("again\t"))
        });
    let mut compared = 0;
    for (list, again) in pairs {
        assert_eq!(list, again);
        compared += 1;
    }
    assert!(compared > 5, "{compared}");
}
