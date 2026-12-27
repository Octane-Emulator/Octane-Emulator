//! Moving furniture.
//!
//! An effect says where a piece is to go. How it gets there is up to the extras beside the effect: it slides
//! there in half a second unless one of them says how long it takes, or that it does not slide at all.
//!
//! What stands on a piece that is raised or lowered goes up and down with it.

use super::event::Who;
use super::stack::Stack;
use crate::floor::{Direction, Position};
use crate::furniture::placing::{CEILING, Obstacle, Refusal, Site};
use crate::furniture::wired::Extra;
use crate::furniture::{FloorItem, ItemId};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;
use crate::walking::Occupied;

/// How the furniture of an effect gets where it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Manner {
    /// No extra says anything about it. The effect itself has pieces that turn put down where they go, and
    /// those that do not slide.
    is_usual: bool,
    /// Nothing slides.
    is_still: bool,
    /// How many thousandths of a second sliding takes.
    pace: u16,
}

/// Where a piece is to go.
#[derive(Debug, Clone, Copy)]
pub(super) struct Move {
    pub(super) to: Position,
    pub(super) rotation: Direction,
    /// How high, if it is not to be on top of what is there.
    pub(super) z: Option<f64>,
    /// Whether it slides, as far as the effect is concerned.
    pub(super) slides: bool,
}

impl Move {
    /// To a square, without turning.
    pub(super) const fn slide(piece: &FloorItem, to: Position) -> Self {
        Self {
            to,
            rotation: piece.rotation,
            z: None,
            slides: true,
        }
    }

    /// To a square, facing another way.
    pub(super) const fn turn(to: Position, rotation: Direction) -> Self {
        Self {
            to,
            rotation,
            z: None,
            slides: false,
        }
    }
}

/// What clients are told of a piece that has slid somewhere.
#[derive(Debug, Clone, Copy)]
pub(super) struct Slide {
    pub(super) id: ItemId,
    pub(super) from: (Position, f64),
    pub(super) to: (Position, f64),
    pub(super) rotation: Direction,
    /// How many thousandths of a second it takes.
    pub(super) pace: u16,
}

/// Whether two heights are the same, to the last digit.
pub(super) fn is_as_high(one: f64, other: f64) -> bool {
    one.total_cmp(&other).is_eq()
}

impl<C: Client> Room<C> {
    /// How the furniture of an effect gets where it goes, by the extras beside it.
    pub(super) fn manner_of(&self, effect: ItemId) -> Manner {
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(effect);
        let stack = lies.map(|item| Stack::at(item.position, arrangement, &self.wired));
        let stack = stack.unwrap_or_default();
        let is_still = stack.is_still();
        let pace = stack.pace();
        Manner {
            is_usual: !is_still && pace.is_none(),
            is_still,
            pace: pace.unwrap_or(Extra::USUAL_PACE),
        }
    }

    /// A piece on the floor.
    pub(super) fn piece(&self, id: ItemId) -> Option<FloorItem> {
        self.ground.arrangement.floor_item(id).cloned()
    }

    /// The room as wired finds it.
    const fn whole_site<'a>(&'a self, people: &'a Occupied) -> Site<'a> {
        Site {
            layout: &self.ground.layout,
            arrangement: &self.ground.arrangement,
            others: people,
            limits: self.settings.furniture,
        }
    }

    fn nobody(&self) -> Occupied {
        Occupied::for_floor(self.ground.layout.width(), self.ground.layout.length())
    }

    /// Whether a piece fits somewhere, if everybody there made way for it.
    pub(super) fn fits(&self, piece: &FloorItem, to: Position, rotation: Direction) -> bool {
        let nobody = self.nobody();
        let site = self.whole_site(&nobody);
        site.obstacle(piece, to, rotation).is_none()
    }

    /// What keeps a piece from going somewhere. With an extra that says how it moves, what does not fit is
    /// noticed before anybody who is in the way.
    pub(super) fn obstacle(
        &self,
        manner: Manner,
        piece: &FloorItem,
        to: Position,
        rotation: Direction,
    ) -> Option<Obstacle> {
        if !manner.is_usual && !self.fits(piece, to, rotation) {
            return Some(Obstacle::NoRoom);
        }
        let site = self.whole_site(&self.ground.occupied);
        site.obstacle(piece, to, rotation)
    }

    /// Whether nothing keeps a piece from going somewhere.
    pub(super) fn is_clear(
        &self,
        manner: Manner,
        piece: &FloorItem,
        to: Position,
        rotation: Direction,
    ) -> bool {
        self.obstacle(manner, piece, to, rotation).is_none()
    }

    /// Everybody on a square: people, then bots, then pets.
    pub(super) fn everybody_at(&self, square: Position) -> Vec<Who> {
        let people = self.visitors.iter();
        let people = people.map(|v| (Who::Visitor(v.visit), v.unit.position()));
        let bots = self.residents.iter();
        let bots = bots.map(|r| (Who::Bot(r.bot.id), r.unit.position()));
        let pets = self.companions.iter();
        let pets = pets.map(|c| (Who::Pet(c.pet.id), c.unit.position()));
        let everybody = people.chain(bots).chain(pets);
        everybody
            .filter_map(|(who, at)| (at == square).then_some(who))
            .collect()
    }

    /// Moves a piece, with what stands on it if it only goes up or down. Says whether it went.
    pub(super) fn go(&mut self, manner: Manner, id: ItemId, step: Move) -> bool {
        let Some(piece) = self.piece(id) else {
            return false;
        };
        self.wired.news.touch(&piece);
        let Ok(moved) = self.arrive(manner, &piece, step) else {
            return false;
        };

        let is_redrawn = if manner.is_usual {
            !step.slides
        } else {
            manner.is_still
        };
        let stays = piece.position == moved.position && piece.rotation == moved.rotation;
        let raises = step.z.is_some() && stays && !(manner.is_usual && is_redrawn);
        let pile = if raises {
            self.ground.arrangement.pile_on(&piece)
        } else {
            Vec::new()
        };
        let by = moved.z - piece.z;
        let has_gone = piece.position != moved.position || !is_as_high(piece.z, moved.z);
        self.settle_piece(&piece, moved.clone(), is_redrawn);
        if !is_redrawn && (has_gone || !manner.is_usual) {
            self.wired.news.slide(&piece, &moved, manner.pace);
        }
        if by != 0.0 {
            self.lift(pile, by, manner, is_redrawn);
        }
        true
    }

    /// A piece as it is once it has got where it goes.
    fn arrive(&self, manner: Manner, piece: &FloorItem, step: Move) -> Result<FloorItem, Refusal> {
        let there = FloorItem {
            position: step.to,
            rotation: step.rotation,
            ..piece.clone()
        };
        // On its own squares it cannot come upon anybody.
        let (mut from, mut to): (Vec<_>, Vec<_>) =
            (piece.footprint().collect(), there.footprint().collect());
        from.sort_unstable();
        to.sort_unstable();
        let stays = step.to == piece.position && from == to;

        let nobody = self.nobody();
        if !manner.is_usual {
            let people = if stays {
                &nobody
            } else {
                &self.ground.occupied
            };
            let site = self.whole_site(people);
            if site.obstacle(piece, step.to, step.rotation).is_some() {
                return Err(Refusal::NoSpace);
            }
        }
        match step.z {
            Some(z) => {
                let site = self.whole_site(&nobody);
                site.raise(piece, step.to, step.rotation, z)
            }
            None if stays || !manner.is_usual => {
                let site = self.whole_site(&nobody);
                site.shift(piece, step.to, step.rotation)
            }
            None => {
                let site = self.whole_site(&self.ground.occupied);
                site.shift(piece, step.to, step.rotation)
            }
        }
    }

    /// Raises or lowers what stood on a piece by as much as the piece, so that each lands on what is under
    /// it.
    fn lift(&mut self, mut pile: Vec<FloorItem>, by: f64, manner: Manner, is_redrawn: bool) {
        if by > 0.0 {
            pile.reverse();
        }
        for piece in pile {
            let tile = self.ground.layout.tile(piece.position);
            let floor = tile.map_or(0.0, |tile| f64::from(tile.model_height()));
            let z = (piece.z + by).min(CEILING).max(floor);
            if is_as_high(z, piece.z) {
                continue;
            }
            let nobody = self.nobody();
            let site = self.whole_site(&nobody);
            if let Ok(moved) = site.raise(&piece, piece.position, piece.rotation, z) {
                self.settle_piece(&piece, moved.clone(), is_redrawn);
                if !is_redrawn {
                    self.wired.news.slide(&piece, &moved, manner.pace);
                }
            }
        }
    }

    /// Puts a piece where it has gone, with everything that comes of it.
    fn settle_piece(&mut self, piece: &FloorItem, moved: FloorItem, is_redrawn: bool) {
        let mut squares: Vec<Position> = piece.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.ledger.enter(Entry::Changed((&moved).into()));
        self.ground.arrangement.put(moved);
        if is_redrawn {
            self.wired.news.redraw(piece.item.id);
        }
        self.tell_heights(&squares);
        self.settle_people(&squares);
    }
}
