//! Chat, held to the reference implementation.
//!
//! `tests/golden/chat.txt` was written by the emulator's own chat classes. Its first lines say what
//! each field is.

use polaris_game::room::packet::{self, Ignoring};
use polaris_game::room::profile::NameStyle;
use polaris_game::{Command, Direction, Ears, Emotion, Line, Position, Unit, Voice};
use polaris_protocol::Packet;
use polaris_runtime::Room as _;

use super::stage::{enter, line, room};

const GOLDEN: &str = include_str!("../../golden/chat.txt");

/// The fields of every line of this kind.
fn lines<const N: usize>(kind: &str) -> Vec<[String; N]> {
    let lines: Vec<_> = GOLDEN
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(word, _)| *word == kind)
        .map(|(_, rest)| {
            let fields: Vec<String> = rest.split('\t').map(str::to_owned).collect();
            <[String; N]>::try_from(fields).expect("as many fields as the file says")
        })
        .collect();
    assert!(!lines.is_empty(), "no {kind} to compare with");
    lines
}

fn number(field: &str) -> i32 {
    field.parse().unwrap()
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

#[test]
fn a_line_is_written_as_the_emulator_writes_it() {
    for fields in lines::<14>("line") {
        let [
            voice,
            unit,
            text,
            emotion,
            bubble,
            colour,
            style @ ..,
            theirs,
        ] = fields;
        let face = Emotion::of(&text);
        assert_eq!(face.number(), number(&emotion), "{text}");

        let line = Line {
            voice: match voice.as_str() {
                "0" => Voice::Talk,
                "1" => Voice::Shout,
                _ => Voice::Whisper(1),
            },
            text,
            emotion: face,
            bubble: number(&bubble),
            colour,
            stirs: None,
        };
        let [
            icon,
            prefix,
            prefix_colour,
            prefix_icon,
            prefix_effect,
            prefix_font,
            order,
        ] = style;
        let style = NameStyle {
            icon,
            prefix,
            prefix_colour,
            prefix_icon,
            prefix_effect,
            prefix_font,
            order,
        };
        let ours = packet::line(&line, number(&unit), &style).unwrap();
        assert_eq!(hex(&ours), theirs, "{line:?}");
    }
}

#[test]
fn what_goes_around_the_lines_is_written_as_the_emulator_writes_it() {
    for [unit, is_typing, theirs] in lines("typing") {
        let ours = packet::typing(number(&unit), is_typing == "1").unwrap();
        assert_eq!(hex(&ours), theirs);
    }
    for [user, unit, name, theirs] in lines("named") {
        let ours = packet::named(number(&user), number(&unit), &name).unwrap();
        assert_eq!(hex(&ours), theirs);
    }
    for [state, user, theirs] in lines("ignoring") {
        let state = match state.as_str() {
            "1" => Ignoring::Begun,
            "2" => Ignoring::BegunInPlaceOfAnother,
            _ => Ignoring::Ended,
        };
        let ours = packet::ignoring(number(&user), state).unwrap();
        assert_eq!(hex(&ours), theirs);
    }
}

#[test]
fn heads_turn_as_far_as_the_emulator_turns_them() {
    for [body, x, y, head] in lines("head") {
        let facing = Direction::from_rotation(number(&body));
        let mut unit = Unit::new(0, Position::new(2, 2), 0.0, facing);
        let speaker = Position::new(x.parse().unwrap(), y.parse().unwrap());

        let turned = unit.glance_at(speaker).then(|| unit.head());
        let theirs = (head != "-").then(|| Direction::from_rotation(number(&head)));
        assert_eq!(turned, theirs, "facing {facing:?}, looking at {speaker:?}");
        assert_eq!(unit.body(), facing);
    }
}

/// Said in a room, to somebody who does not want to read these words.
#[test]
fn somebodys_own_words_are_masked_as_the_emulator_masks_them() {
    let mut room = room();
    let (speaker, _) = enter(&mut room, 1);
    let (listener, heard) = enter(&mut room, 2);

    for [words, text, theirs] in lines("mask") {
        let ears = Ears {
            masked: words.split('|').map(str::to_owned).collect(),
            ..Ears::default()
        };
        room.apply(Command::Hear(listener, Box::new(ears)));
        room.apply(Command::Say(speaker, Box::new(line(Voice::Talk, &text))));

        let theirs = format!("0 says {}", theirs.trim_end());
        assert_eq!(heard.take(), ["0 stops typing", &theirs], "{words}: {text}");
    }
}
