//! Moving furniture.
//!
//! An effect says where a piece is to go. How it gets there is up to the extras beside the effect: it slides
//! there in half a second unless one of them says how long it takes, or that it does not slide at all.
//!
//! What stands on a piece that is raised or lowered goes up and down with it.
//!
//! A piece may go along a curve, which only clients see, or be thrown. One that is thrown can come to face
//! the way it goes, take as long as it is far, and have whoever throws it turn to look after it.

use std::collections::BTreeSet;

use super::Wired;
use super::clock::pulses;
use super::event::Who;
use super::monitor::Unmet;
use super::news::{Bent, Ride};
use super::packet;
use super::riders::Rider;
use super::stack::{Scene, Stack};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::placing::{CEILING, Obstacle, Passage, Pieces, Refusal, Site};
use crate::furniture::wired::{
    Bend, Extra, FurniSource, Physics, Reach, Rule, Shape, Subject, Throw, UserSource,
};
use crate::furniture::{Facings, FloorItem, ItemId};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;
use crate::walking::Occupied;

/// How somebody hops who throws something.
const HOP: Bend = Bend {
    shape: Shape::Jump,
    amount: 30,
    beyond: 0,
};

/// How many thousandths of a second that takes.
const HOP_TAKES: u16 = 300;

/// How many go by until clients are told again where they are.
const HOP_IS_SEEN: u32 = 650;

/// How the furniture of an effect gets where it goes.
#[derive(Debug, Clone)]
pub(super) struct Manner {
    /// No extra says anything about it. The effect itself has pieces that turn put down where they go, and
    /// those that do not slide.
    is_usual: bool,
    /// No effect sees to it, so nothing is put where somebody is, not even back where it was.
    pub(super) is_by_itself: bool,
    /// Nothing slides.
    pub(super) is_still: bool,
    /// How many thousandths of a second sliding takes.
    pub(super) pace: u16,
    /// Who goes along with it, if anybody does that need not.
    pub(super) carries: Option<Carries>,
    /// What it goes through and what stops it, if an extra says so.
    pub(super) through: Option<Through>,
    /// The curve it goes along, unless it goes as usual.
    bend: Option<Bend>,
    /// How some of it is thrown.
    throws: Vec<Flight>,
    /// Which time it is that a stack goes off.
    firing: u64,
    /// What the curve was to go by that is not there, which is of no account before something goes along it.
    amiss: Unmet,
}

/// How furniture is thrown, and by whom.
#[derive(Debug, Clone)]
struct Flight {
    /// The extra that says so.
    by: ItemId,
    throw: Throw,
    /// Whoever turns to where it goes, if somebody is to.
    shooter: Option<Who>,
    /// What it was to go by that is not there, which is of no account before something is thrown.
    amiss: Unmet,
}

/// Who goes along with furniture that goes elsewhere.
#[derive(Debug, Clone)]
pub(super) struct Carries {
    /// Whether that is anybody on its squares, and not only who is right on top of it.
    pub(super) by_square: bool,
    pub(super) who: Everybody,
}

/// Everybody in the room, or some of them.
#[derive(Debug, Clone)]
pub(super) enum Everybody {
    All,
    These(Vec<Who>),
}

impl Everybody {
    pub(super) fn has(&self, who: Who) -> bool {
        match self {
            Self::All => true,
            Self::These(some) => some.contains(&who),
        }
    }
}

/// What furniture goes through.
#[derive(Debug, Clone)]
pub(super) struct Through {
    /// Whether it stays as high as it is, whatever is under it.
    keeps_height: bool,
    /// The people it goes through. Bots and pets always stop it.
    people: Everybody,
    pub(super) furniture: Passage,
}

impl Through {
    /// Whether it goes through somebody.
    pub(super) fn lets_pass(&self, who: Who) -> bool {
        matches!(who, Who::Visitor(_)) && self.people.has(who)
    }

    /// Whether it makes any difference to a piece.
    fn matters_to(&self, id: ItemId) -> bool {
        self.keeps_height
            || !matches!(&self.people, Everybody::These(none) if none.is_empty())
            || self.furniture.through.has_others(id)
            || self.furniture.stopped_by.has_others(id)
    }
}

impl Manner {
    /// Whether whatever goes this way stays as high as it is.
    pub(super) fn keeps_height(&self) -> bool {
        self.through
            .as_ref()
            .is_some_and(|through| through.keeps_height)
    }

    /// How it does without any extras.
    pub(super) const fn usual() -> Self {
        Self {
            is_usual: true,
            is_by_itself: false,
            is_still: false,
            pace: Extra::USUAL_PACE,
            carries: None,
            through: None,
            bend: None,
            throws: Vec::new(),
            firing: 0,
            amiss: Unmet::none(),
        }
    }

    /// How it does where no effect sees to it.
    pub(super) const fn by_itself() -> Self {
        let mut manner = Self::usual();
        manner.is_by_itself = true;
        manner
    }

    /// How it does by extras that only say how long it takes, or that nothing slides.
    pub(super) const fn plain(is_still: bool, pace: u16) -> Self {
        let mut manner = Self::usual();
        manner.is_still = is_still;
        manner.pace = pace;
        manner
    }

    /// How high people jump that are moved this way.
    pub(super) fn jump(&self) -> i16 {
        self.bend.map_or(0, Bend::jump)
    }

    /// What a piece goes through, if that makes any difference to it.
    fn through(&self, id: ItemId) -> Option<&Through> {
        self.through
            .as_ref()
            .filter(|through| through.matters_to(id))
    }

    /// How a piece is thrown, if it is.
    fn flight(&self, id: ItemId) -> Option<&Flight> {
        self.throws.iter().find(|flight| flight.throw.is_about(id))
    }

    /// Notes what it was to go by that is not there, now that a piece goes. Whoever throws it high enough needs no curve.
    fn miss(&self, flight: Option<&Flight>, wired: &Wired) {
        if let Some(flight) = flight {
            wired.miss(|unmet| unmet.join(&flight.amiss));
        }
        if flight.is_none_or(|flight| flight.throw.strength() == 0) {
            wired.miss(|unmet| unmet.join(&self.amiss));
        }
    }

    /// What clients see of the way of a piece that is seen to go so many squares further than it does.
    fn bend(&self, flight: Option<&Flight>, beyond: i8) -> Bend {
        let thrown = flight.map_or(0, |flight| flight.throw.strength());
        let bend = if thrown == 0 {
            self.bend
        } else {
            Some(Bend {
                shape: Shape::Jump,
                amount: thrown,
                beyond,
            })
        };
        Bend {
            beyond,
            ..bend.unwrap_or(Bend::STRAIGHT)
        }
    }
}

/// Where a piece is to go.
#[derive(Debug, Clone, Copy)]
pub(super) struct Move {
    pub(super) to: Position,
    pub(super) rotation: Direction,
    /// How high, if it is not to be on top of what is there.
    pub(super) z: Option<f64>,
    /// How far above the floor whoever moves it has picked to build.
    pub(super) picked: Option<f64>,
    /// Whether it slides, as far as the effect is concerned.
    pub(super) slides: bool,
    /// How it keeps up with somebody, if it goes there because they do. That matters only where an extra
    /// says how it moves.
    pub(super) escort: Option<Escort>,
}

/// How a piece keeps up with somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Escort {
    /// How many thousandths of a second it takes, unless that is up to the extras.
    pub(super) pace: Option<u16>,
    /// How many of them have gone by already.
    pub(super) elapsed: u16,
    /// Whom it keeps up with, by their number in the room.
    pub(super) with: Option<i32>,
}

impl Escort {
    /// The least time it can take to keep up with somebody.
    pub(super) const LEAST_PACE: u16 = 50;
}

impl Move {
    /// To a square, without turning.
    pub(super) const fn slide(piece: &FloorItem, to: Position) -> Self {
        Self {
            to,
            rotation: piece.rotation,
            z: None,
            picked: None,
            slides: true,
            escort: None,
        }
    }

    /// To a square, facing another way.
    pub(super) const fn turn(to: Position, rotation: Direction) -> Self {
        Self {
            to,
            rotation,
            z: None,
            picked: None,
            slides: false,
            escort: None,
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
    /// How many of them have gone by already.
    pub(super) elapsed: u16,
    /// Whom it keeps up with, by their number in the room.
    pub(super) with: Option<i32>,
}

impl Slide {
    /// Of a piece that has come to be another way.
    pub(super) fn of(piece: &FloorItem, moved: &FloorItem, pace: u16) -> Self {
        Self {
            id: piece.item.id,
            from: (piece.position, piece.z),
            to: (moved.position, moved.z),
            rotation: moved.rotation,
            pace,
            elapsed: 0,
            with: None,
        }
    }
}

/// Whether two heights are the same, to the last digit.
pub(super) fn is_as_high(one: f64, other: f64) -> bool {
    one.total_cmp(&other).is_eq()
}

impl<C: Client> Room<C> {
    /// How the furniture of an effect gets where it goes, by the extras beside it.
    pub(super) fn manner_of(&self, effect: ItemId, scene: &Scene) -> Manner {
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(effect);
        let stack = lies.map(|item| Stack::at(item.position, arrangement, &self.wired));
        let stack = stack.unwrap_or_default();
        let is_still = stack.is_still();
        let pace = stack.pace();
        let carries = stack.carries().map(|(by_square, users)| Carries {
            by_square,
            who: self.reached(users, scene),
        });
        let through = stack.physics();
        let through = through.map(|physics| self.through(physics, scene));
        let throws: Vec<Flight> = stack
            .throws()
            .map(|(by, throw)| {
                self.wired.begin_looking();
                let number = |what: Option<Subject>| self.number_by(&what?, scene);
                let [time, distance] = throw.numbers_by().map(number);
                let shooter = throw.shooter().and_then(|source| {
                    let shooters = self.people_for(source, scene);
                    shooters.first().copied()
                });
                Flight {
                    by,
                    throw: throw.clone().going_by(time, distance),
                    shooter,
                    amiss: self.wired.end_looking(),
                }
            })
            .collect();
        self.wired.begin_looking();
        let bend = stack.curve().map(|curve| {
            let height = curve.height_by();
            let height = height.and_then(|what| self.number_by(&what, scene));
            height.map_or(curve.bend(), |height| curve.as_high_as(height).bend())
        });
        Manner {
            amiss: self.wired.end_looking(),
            is_usual: !is_still
                && pace.is_none()
                && carries.is_none()
                && through.is_none()
                && !stack.is_curved()
                && throws.is_empty(),
            is_by_itself: false,
            is_still,
            pace: pace.unwrap_or(Extra::USUAL_PACE),
            carries,
            through,
            bend,
            throws,
            firing: scene.firing,
        }
    }

    /// The people an extra is about.
    fn reached(&self, users: Reach<UserSource>, scene: &Scene) -> Everybody {
        match users {
            Reach::Room => Everybody::All,
            Reach::From(source) => Everybody::These(self.people_at(source, scene)),
        }
    }

    fn through(&self, physics: Physics, scene: &Scene) -> Through {
        let pieces = |rule: Rule<FurniSource>| match rule.reach {
            _ if !rule.is_ticked => Pieces::default(),
            Reach::Room => Pieces::All,
            Reach::From(source) => {
                Pieces::These(self.furniture_at(source, std::iter::empty(), scene))
            }
        };
        let people = physics.through_people;
        Through {
            keeps_height: physics.keeps_height,
            people: if people.is_ticked {
                self.reached(people.reach, scene)
            } else {
                Everybody::These(Vec::new())
            },
            furniture: Passage {
                through: pieces(physics.through_furni),
                stopped_by: pieces(physics.stopped_by),
            },
        }
    }

    /// A piece on the floor.
    pub(super) fn piece(&self, id: ItemId) -> Option<FloorItem> {
        self.ground.arrangement.floor_item(id).cloned()
    }

    /// The room as a piece finds it that goes through nothing.
    const fn whole_site<'a>(&'a self, people: &'a Occupied) -> Site<'a> {
        self.site_through(people, None)
    }

    const fn site_through<'a>(
        &'a self,
        people: &'a Occupied,
        passage: Option<&'a Passage>,
    ) -> Site<'a> {
        Site {
            layout: &self.ground.layout,
            arrangement: &self.ground.arrangement,
            others: people,
            limits: self.settings.furniture,
            passage,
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
        manner: &Manner,
        piece: &FloorItem,
        to: Position,
        rotation: Direction,
    ) -> Option<Obstacle> {
        if manner.is_usual {
            let site = self.whole_site(&self.ground.occupied);
            return site.obstacle(piece, to, rotation);
        }
        let riders = self.passengers(manner, piece);
        self.obstacle_with(manner, piece, (to, rotation), &riders)
    }

    /// The same, for a piece that takes some people along. They are in nobody's way.
    fn obstacle_with(
        &self,
        manner: &Manner,
        piece: &FloorItem,
        (to, rotation): (Position, Direction),
        riders: &[Rider],
    ) -> Option<Obstacle> {
        let through = manner.through(piece.item.id);
        let passage = through.map(|through| &through.furniture);
        let nobody = self.nobody();
        let site = self.site_through(&nobody, passage);
        if site.obstacle(piece, to, rotation).is_some() {
            return Some(Obstacle::NoRoom);
        }

        let is_passed = |who: Who| through.is_some_and(|through| through.lets_pass(who));
        if riders.is_empty() {
            let mut people = self.ground.occupied.clone();
            for (_, unit) in self.everybody().filter(|&(who, _)| is_passed(who)) {
                people.remove(unit.position());
            }
            let site = self.site_through(&people, passage);
            return site.obstacle(piece, to, rotation);
        }
        // Whoever goes nowhere is in the way even of what may go under people.
        let is_rider = |who: Who| riders.iter().any(|rider| rider.who == who);
        let there = FloorItem {
            position: to,
            rotation,
            ..piece.clone()
        };
        let is_taken = |square: &Position| {
            let mut there = self.everybody_at(*square).into_iter();
            there.any(|who| !is_rider(who) && !is_passed(who))
        };
        there.footprint().find(is_taken).map(Obstacle::Somebody)
    }

    /// Whether nothing keeps a piece from going somewhere.
    pub(super) fn is_clear(
        &self,
        manner: &Manner,
        piece: &FloorItem,
        to: Position,
        rotation: Direction,
    ) -> bool {
        self.obstacle(manner, piece, to, rotation).is_none()
    }

    /// Everybody on a square: people, then bots, then pets.
    pub(super) fn everybody_at(&self, square: Position) -> Vec<Who> {
        let there = self.everybody();
        let there = there.filter(|(_, unit)| unit.position() == square);
        there.map(|(who, _)| who).collect()
    }

    /// Moves a piece with whoever goes along with it, and with what stands on it if it only goes up or down.
    /// Says whether it went.
    pub(super) fn go(&mut self, manner: &Manner, id: ItemId, step: Move) -> bool {
        let Some(piece) = self.piece(id) else {
            return false;
        };
        self.wired.news.touch(&piece);
        let flight = manner.flight(id);
        let facings = piece.item.definition.drawing.facings();
        let thrown = flight.and_then(|flight| {
            let throw = &flight.throw;
            throw.turns_to(piece.position, step.to, facings)
        });
        let step = Move {
            rotation: thrown.unwrap_or(step.rotation),
            ..step
        };
        let is_redrawn = if manner.is_usual {
            !step.slides
        } else {
            manner.is_still
        };
        let is_put_down = manner.is_usual && is_redrawn;
        let stays = step.to == piece.position;
        let is_raised = stays
            && !is_put_down
            && step.rotation == piece.rotation
            && step.z.is_some_and(|z| !is_as_high(z, piece.z));
        let pile = if is_raised {
            self.ground.arrangement.pile_on(&piece)
        } else {
            Vec::new()
        };
        let mut riders = self.passengers(manner, &piece);
        // Whoever is on a piece that is put at some height where it is goes along with it.
        let is_held = stays
            && !is_put_down
            && (!manner.is_usual || step.z.is_some() && is_as_wide(&piece, step.rotation));
        if riders.is_empty() && is_held {
            riders = self.holds_up(&piece, &pile);
        }
        let Ok(moved) = self.put_down(manner, &piece, step, &riders) else {
            return false;
        };
        manner.miss(flight, &self.wired);

        let has_gone = piece.position != moved.position || !is_as_high(piece.z, moved.z);
        let along: Vec<Who> = riders.iter().map(|rider| rider.who).collect();
        self.settle_piece(&piece, &moved, is_redrawn, &along);
        let mut pace = manner.pace;
        let mut jump = 0;
        let escort = step.escort.filter(|_| !manner.is_usual);
        if !is_redrawn && !manner.is_usual {
            let way = ((piece.position, piece.z), (moved.position, moved.z));
            let time = flight.and_then(|flight| flight.throw.time(way.0, way.1));
            pace = escort
                .and_then(|escort| escort.pace)
                .map_or_else(|| time.unwrap_or(pace), |pace| pace.max(Escort::LEAST_PACE));
            let beyond = flight.map_or(0, |flight| {
                flight.throw.beyond(piece.position, moved.position)
            });
            let bend = manner.bend(flight, beyond);
            jump = bend.jump();
            self.wired.news.bend(Bent::Piece(id), bend);
            if let Some(flight) = flight
                && !facings.is_some_and(Facings::is_single)
            {
                self.aim(flight, manner.firing, piece.position, moved.position);
            }
        }
        if !is_redrawn && (has_gone || !manner.is_usual) {
            self.is_on_its_way(id, pace);
            self.wired.news.slide(Slide {
                elapsed: escort.map_or(0, |escort| escort.elapsed),
                with: escort.and_then(|escort| escort.with),
                ..Slide::of(&piece, &moved, pace)
            });
        }
        let by = moved.z - piece.z;
        if by != 0.0 {
            // With an extra, whoever is on what stands on it is first put right where they are.
            let along = if manner.is_usual { &*along } else { &[] };
            self.lift(pile, by, manner.pace, is_redrawn, along);
        }
        if has_gone || !manner.is_usual {
            self.take_along(&riders, &moved, manner, pace, jump);
        }
        self.tell_at_once(manner.is_usual);
        true
    }

    /// Has whoever throws a piece turn to where it goes. They hop for it, if they are to and stand still.
    /// Clients see that at once, and not with what else comes of it.
    fn aim(&mut self, flight: &Flight, firing: u64, from: Position, to: Position) {
        let Some(way) = flight.throw.way(from, to) else {
            return;
        };
        let memory = self.wired.memory(flight.by);
        let may_aim =
            flight.throw.shooter().is_some() && memory.is_some_and(|memory| memory.may_aim(firing));
        let Some(who) = flight.shooter.filter(|_| may_aim) else {
            return;
        };
        let until = self.wired.seen() + pulses(HOP_IS_SEEN);
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        let turns = unit.body() != way;
        if !turns && unit.head() == way {
            return;
        }
        let hops = turns && flight.throw.hops() && !unit.is_walking();
        unit.aim(way);
        let id = unit.id();
        if !hops {
            self.tell(packet::turned(id, way));
            return;
        }
        unit.keep_still(until);
        let here = (unit.position(), unit.height());
        let ride = Ride {
            unit: id,
            from: here,
            to: here,
            body: way,
            head: way,
            walks: false,
            pace: HOP_TAKES,
        };
        self.tell_of_bends(&[(Bent::Somebody(id), HOP)]);
        self.tell(packet::movements(&[], &[ride], &[]));
    }

    /// A piece as it is once it has got where it goes.
    fn put_down(
        &self,
        manner: &Manner,
        piece: &FloorItem,
        step: Move,
        riders: &[Rider],
    ) -> Result<FloorItem, Refusal> {
        // On its own squares it cannot come upon anybody.
        let stays = step.to == piece.position && is_as_wide(piece, step.rotation);

        let nobody = self.nobody();
        if manner.is_usual {
            let people = if stays || step.z.is_some() {
                &nobody
            } else {
                &self.ground.occupied
            };
            let site = self.whole_site(people);
            return match step.z {
                Some(z) => site.raise(piece, step.to, step.rotation, (z, step.picked)),
                None => site.shift(piece, step.to, step.rotation),
            };
        }

        let through = manner.through(piece.item.id);
        let site = self.site_through(&nobody, through.map(|through| &through.furniture));
        let is_in_the_way = if stays {
            site.obstacle(piece, step.to, step.rotation)
        } else {
            self.obstacle_with(manner, piece, (step.to, step.rotation), riders)
        };
        if is_in_the_way.is_some() {
            return Err(Refusal::NoSpace);
        }
        let keeps_height = through.is_some_and(|through| through.keeps_height);
        match step.z.or(keeps_height.then_some(piece.z)) {
            Some(z) => site.raise(piece, step.to, step.rotation, (z, step.picked)),
            None => site.shift(piece, step.to, step.rotation),
        }
    }

    /// Puts a piece at another height where it is.
    pub(super) fn lower(&mut self, piece: &FloorItem, z: f64) -> Option<FloorItem> {
        let nobody = self.nobody();
        let site = self.whole_site(&nobody);
        let moved = site
            .raise(piece, piece.position, piece.rotation, (z, None))
            .ok()?;
        self.settle_piece(piece, &moved, false, &[]);
        Some(moved)
    }

    /// Whether a square is floor.
    pub(super) fn is_floor(&self, at: Position) -> bool {
        let tile = self.ground.layout.tile(at);
        tile.is_some_and(|tile| tile.state() != TileState::Invalid)
    }

    /// Raises or lowers what stood on a piece by as much as the piece, so that each lands on what is under
    /// it.
    fn lift(
        &mut self,
        mut pile: Vec<FloorItem>,
        by: f64,
        pace: u16,
        is_redrawn: bool,
        along: &[Who],
    ) {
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
            if let Ok(moved) = site.raise(&piece, piece.position, piece.rotation, (z, None)) {
                self.settle_piece(&piece, &moved, is_redrawn, along);
                if !is_redrawn {
                    self.is_on_its_way(piece.item.id, pace);
                    self.wired.news.slide(Slide::of(&piece, &moved, pace));
                }
            }
        }
    }

    /// Puts a piece where it has gone, with everything that comes of it, but for whoever goes along with it.
    fn settle_piece(
        &mut self,
        piece: &FloorItem,
        moved: &FloorItem,
        is_redrawn: bool,
        along: &[Who],
    ) {
        let mut squares: Vec<Position> = piece.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.ledger.enter(Entry::Changed(moved.into()));
        self.ground.arrangement.put(moved.clone());
        self.stir(&moved.item);
        self.stack_totem(moved, piece.position);
        self.notice_moved_away(piece, moved.position);
        if is_redrawn {
            self.wired.news.redraw(piece.item.id);
            self.tell_at_once(true);
        }
        self.tell_heights(&squares);
        self.settle_all_but(along, &squares);
    }
}

/// Whether a piece covers the same squares once it is turned.
fn is_as_wide(piece: &FloorItem, rotation: Direction) -> bool {
    let turned = FloorItem {
        rotation,
        ..piece.clone()
    };
    let squares = |piece: &FloorItem| piece.footprint().collect::<BTreeSet<_>>();
    squares(piece) == squares(&turned)
}
