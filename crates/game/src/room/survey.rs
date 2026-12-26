//! Looking up what a square is like, for whoever builds a room.

use std::fmt;

use polaris_protocol::{Packet, WriteError};

use super::Room;
use super::visitor::{Client, VisitId};
use crate::floor::{Direction, Position, Tile};
use crate::walking::Status;

/// What there is to know about a square, and about whoever asks.
#[derive(Debug, Clone, PartialEq)]
pub struct Survey {
    /// The square, if the floor has it.
    pub tile: Option<Tile>,
    /// How high whoever asks stands, or sits.
    pub height: f64,
    /// What the clients are told of how they sit, if they do.
    pub sitting: Option<String>,
    /// Which way their head faces.
    pub head: Direction,
    /// Which way their body faces.
    pub body: Direction,
}

/// What somebody is told who has asked.
#[derive(Debug)]
pub enum Answer {
    /// A packet of their own.
    Packet(Result<Packet, WriteError>),
    /// A text, in a bubble only they see.
    Notice(String),
}

/// What becomes of a survey: the room does not know in what words somebody wants it.
type Report = Box<dyn FnOnce(&Survey) -> Answer + Send>;

/// A question about a square.
pub struct Question {
    square: Option<Position>,
    report: Report,
}

impl Question {
    /// A question about a square, or about the one whoever asks stands on. `report` makes of it what
    /// they are told. It must not wait: the whole room does, for as long as it takes.
    pub fn new(
        square: Option<Position>,
        report: impl FnOnce(&Survey) -> Answer + Send + 'static,
    ) -> Self {
        Self {
            square,
            report: Box::new(report),
        }
    }
}

impl fmt::Debug for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Question")
            .field("square", &self.square)
            .finish_non_exhaustive()
    }
}

impl<C: Client> Room<C> {
    /// Answers somebody's question about a square.
    pub(super) fn survey(&self, visit: VisitId, question: Question) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let unit = &visitor.unit;
        let square = question.square.unwrap_or(unit.position());
        let survey = Survey {
            tile: self.ground.layout.tile(square).copied(),
            height: unit.height(),
            sitting: unit.status(Status::Sit).map(str::to_owned),
            head: unit.head(),
            body: unit.body(),
        };
        match (question.report)(&survey) {
            Answer::Packet(packet) => self.tell_one(visit, packet),
            Answer::Notice(text) => self.notify(visit, text),
        }
    }
}
