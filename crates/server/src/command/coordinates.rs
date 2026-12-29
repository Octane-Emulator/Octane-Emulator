use polaris_game::floor::{Direction, Position, Tile, TileState, height};
use polaris_game::room::{Answer, Survey};

use super::packet::Window;
use crate::knowledge::Texts;

/// The words somebody is told in where they stand.
#[derive(Debug, Clone)]
pub struct Words {
    title: String,
    head: String,
    body: String,
    sitting: String,
    yes: String,
    no: String,
    nowhere: String,
    window: Window,
}

impl Words {
    /// The words of a hotel.
    #[must_use]
    pub fn new(texts: &Texts, window: Window) -> Self {
        Self {
            title: texts.say(
                "commands.generic.cmd_coords.title",
                "<b>Your current coords</b>",
            ),
            head: texts.say("generic.rotation.head", "Head Rotation"),
            body: texts.say("generic.rotation.body", "Body Rotation"),
            sitting: texts.say("generic.sitting", "Sitting"),
            yes: texts.say("generic.yes", "Yes"),
            no: texts.say("generic.no", "No"),
            nowhere: texts.say("generic.tile.not.exists", "Tile does not exist!"),
            window,
        }
    }

    /// Where somebody stands, and what is there.
    #[must_use]
    pub fn here(self, survey: &Survey) -> Answer {
        let Some(tile) = survey.tile else {
            return Answer::Notice(self.nowhere);
        };
        let Position { x, y } = tile.position();
        let z = match &survey.sitting {
            Some(sitting) => sitting.clone(),
            None => height::text(survey.height),
        };
        let is_sitting = match survey.sitting {
            Some(_) => self.yes,
            None => self.no,
        };
        Answer::Packets(vec![self.window.show(&format!(
            "{}\r\nx: {x}\ry: {y}\rz: {z}\r{}: {}\r{}: {}\r{}: {is_sitting}\r\
             Tile State: {}\rTile Walkable: {}\rTile relative height: {}\rTile stack height: {}",
            self.title,
            self.head,
            direction(survey.head),
            self.body,
            direction(survey.body),
            self.sitting,
            state(tile.state()),
            tile.is_walkable(),
            tile.height_code(),
            stack_height(tile),
        ))])
    }

    /// What is on another square.
    #[must_use]
    pub fn there(self, survey: &Survey) -> Answer {
        let Some(tile) = survey.tile else {
            return Answer::Notice(self.nowhere);
        };
        let Position { x, y } = tile.position();
        Answer::Packets(vec![self.window.show(&format!(
            "{}\r\nx: {x}\ry: {y}\rz: {}\rTile State: {}\rTile Relative Height: {}\r\
             Tile Stack Height: {}\rTile Walkable: {}\r",
            self.title,
            tile.model_height(),
            state(tile.state()),
            tile.height_code(),
            stack_height(tile),
            if tile.is_walkable() { "Yes" } else { "No" },
        ))])
    }

    /// There is no such square, wherever that would be.
    #[must_use]
    pub fn nowhere(self) -> String {
        self.nowhere
    }
}

/// How high something would sit on a square, for somebody to read: out of reach where there is no
/// floor.
fn stack_height(tile: Tile) -> String {
    height::text(match tile.state() {
        TileState::Invalid => f64::from(i16::MAX),
        _ => tile.stack_height(),
    })
}

fn direction(direction: Direction) -> String {
    let name = match direction {
        Direction::North => "NORTH",
        Direction::NorthEast => "NORTH_EAST",
        Direction::East => "EAST",
        Direction::SouthEast => "SOUTH_EAST",
        Direction::South => "SOUTH",
        Direction::SouthWest => "SOUTH_WEST",
        Direction::West => "WEST",
        Direction::NorthWest => "NORTH_WEST",
    };
    format!("{name}-{}", direction.rotation())
}

const fn state(state: TileState) -> &'static str {
    match state {
        TileState::Open => "OPEN",
        TileState::Blocked => "BLOCKED",
        TileState::Invalid => "INVALID",
        TileState::Sit => "SIT",
        TileState::Lay => "LAY",
    }
}
