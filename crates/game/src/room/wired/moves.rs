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

use super::clock::pulses;
use super::event::Who;
use super::memory::Numbers;
use super::news::{Bent, Ride};
use super::packet;
use super::riders::Rider;
use super::stack::{Scene, Stack};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::placing::{CEILING, Obstacle, Passage, Pieces, Refusal, Site};
use crate::furniture::wired::{
    Bend, Curve, Extra, FurniSource, Physics, Reach, Rule, Shape, Subject, Throw, UserSource,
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
    /// The curve it goes along, unless it goes as usual, and the extra that says so.
    curve: Option<(ItemId, Curve)>,
    /// How some of it is thrown, each with the extra that says so.
    throws: Vec<(ItemId, Throw)>,
    /// How high people jump that are moved this way.
    pub(super) jump: i16,
    /// What goes on, if there is anything to look up once a piece is where it goes.
    scene: Option<Box<Scene>>,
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
            curve: None,
            throws: Vec::new(),
            jump: 0,
            scene: None,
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

    /// What a piece goes through, if that makes any difference to it.
    fn through(&self, id: ItemId) -> Option<&Through> {
        self.through
            .as_ref()
            .filter(|through| through.matters_to(id))
    }

    /// How a piece is thrown, if it is, and by which extra.
    fn throw(&self, id: ItemId) -> Option<(ItemId, &Throw)> {
        let mut throws = self.throws.iter().map(|(by, throw)| (*by, throw));
        throws.find(|(_, throw)| throw.is_about(id))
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
    /// The stack an effect lies in, or none if it lies nowhere.
    fn stack_of(&self, effect: ItemId) -> Stack {
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(effect);
        let stack = lies.map(|item| Stack::at(item.position, arrangement, &self.wired));
        stack.unwrap_or_default()
    }

    /// How the furniture of an effect gets where it goes, by the extras beside it.
    pub(super) fn manner_of(&self, effect: ItemId, scene: &Scene) -> Manner {
        let stack = self.stack_of(effect);
        let is_still = stack.is_still();
        let pace = stack.pace();
        let carries = stack.carries().map(|(by_square, users)| Carries {
            by_square,
            who: self.reached(users, scene),
        });
        let through = stack.physics();
        let through = through.map(|physics| self.through(physics, scene));
        let throws: Vec<_> = stack
            .throws()
            .map(|(by, throw)| (by, throw.clone()))
            .collect();
        let curve = stack.curve();
        let hangs_on = |throw: &Throw| throw.needs_numbers(true) || throw.shooter().is_some();
        let looks_up = curve
            .as_ref()
            .is_some_and(|(_, curve)| curve.height_by().is_some())
            || throws.iter().any(|(_, throw)| hangs_on(throw));
        Manner {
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
            curve,
            throws,
            jump: 0,
            scene: looks_up.then(|| Box::new(scene.clone())),
        }
    }

    /// How an effect moves people. How high they jump is known before any of them does. Of several curves only the first
    /// says anything of that, and they do not jump if it is none.
    pub(super) fn manner_for_people(&mut self, effect: ItemId, scene: &Scene) -> Manner {
        let mut manner = self.manner_of(effect, scene);
        if self.stack_of(effect).begins_curved() {
            manner.jump = self.curve_of(&manner).map_or(0, Bend::jump);
        }
        manner
    }

    /// The curve things go along now, if they do not go as usual. What a variable says of it goes for all that moves until
    /// the stack goes off again, even if it says something else by then.
    fn curve_of(&mut self, manner: &Manner) -> Option<Bend> {
        let (by, curve) = manner.curve.as_ref()?;
        let Some((what, scene)) = curve.height_by().zip(manner.scene.as_deref()) else {
            return Some(curve.bend());
        };
        let height = if let Some([height, _]) = self.wired.numbers_kept(*by, scene.firing) {
            height
        } else {
            let height = self.number_by(&what, scene);
            self.keep_numbers(*by, scene.firing, [height, None]);
            height
        };
        Some(height.map_or_else(|| curve.bend(), |height| curve.as_high_as(height).bend()))
    }

    /// A throw by what its variables say now that the piece is where it goes, if it hangs on any. That goes for all it is
    /// about until the stack goes off again.
    fn throw_of(&mut self, manner: &Manner, by: ItemId, throw: &Throw, is_timed: bool) -> Throw {
        let scene = manner.scene.as_deref();
        let Some(scene) = scene.filter(|_| throw.needs_numbers(is_timed)) else {
            return throw.clone();
        };
        let numbers = self.wired.numbers_kept(by, scene.firing);
        let numbers = numbers.unwrap_or_else(|| {
            let number = |what: Option<Subject>| self.number_by(&what?, scene);
            let numbers = throw.numbers_by().map(number);
            self.keep_numbers(by, scene.firing, numbers);
            numbers
        });
        let [time, distance] = numbers;
        throw.clone().going_by(time, distance)
    }

    fn keep_numbers(&mut self, by: ItemId, firing: u64, numbers: Numbers) {
        if let Some(memory) = self.wired.memory(by) {
            memory.keep_numbers(firing, numbers);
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
        let throw = manner.throw(id);
        let facings = piece.item.definition.drawing.facings();
        let thrown = throw.and_then(|(_, throw)| throw.turns_to(piece.position, step.to, facings));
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
        let has_gone = piece.position != moved.position || !is_as_high(piece.z, moved.z);
        let along: Vec<Who> = riders.iter().map(|rider| rider.who).collect();
        self.settle_piece(&piece, &moved, is_redrawn, &along);
        let by = moved.z - piece.z;
        let lifted = if by == 0.0 {
            Vec::new()
        } else {
            // With an extra, whoever is on what stands on it is first put right where they are.
            let along = if manner.is_usual { &*along } else { &[] };
            self.lift(pile, by, manner.pace, is_redrawn, along)
        };
        let (mut pace, mut jump) = (manner.pace, 0);
        let escort = step.escort.filter(|_| !manner.is_usual);
        if !is_redrawn && !manner.is_usual {
            (pace, jump) = self.send_along(manner, &piece, &moved, escort);
        }
        if !is_redrawn && (has_gone || !manner.is_usual) {
            self.see_slide(Slide {
                elapsed: escort.map_or(0, |escort| escort.elapsed),
                with: escort.and_then(|escort| escort.with),
                ..Slide::of(&piece, &moved, pace)
            });
        }
        for slide in lifted {
            self.see_slide(slide);
        }
        if has_gone || !manner.is_usual {
            self.take_along(&riders, &moved, manner, pace, jump);
        }
        self.gone_from_there(&piece, &moved, &along);
        self.tell_at_once(manner.is_usual);
        true
    }

    /// Sees to what a piece leaves behind that is somewhere else now, or faces another way. Whoever has gone along with it
    /// is still on it.
    fn gone_from_there(&mut self, piece: &FloorItem, moved: &FloorItem, along: &[Who]) {
        let id = piece.item.id;
        if piece.position == moved.position && piece.rotation == moved.rotation {
            return;
        }
        self.free_fixture(id);
        self.close_passage(id);
        let Some(there) = self.piece(id) else {
            return;
        };
        self.moved_from_under_all_but(along, piece, &there);
        self.close_area(piece);
    }

    fn see_slide(&mut self, slide: Slide) {
        self.is_on_its_way(slide.id, slide.pace);
        self.wired.news.slide(slide);
    }

    /// Has clients see how a piece goes that is where it goes already, thrown or along a curve. Variables that say how are
    /// looked up only now, so that one that says where it is speaks of its new place. Says how long it takes, and how high
    /// whoever is on it jumps.
    fn send_along(
        &mut self,
        manner: &Manner,
        piece: &FloorItem,
        moved: &FloorItem,
        escort: Option<Escort>,
    ) -> (u16, i16) {
        let id = piece.item.id;
        let (from, to) = ((piece.position, piece.z), (moved.position, moved.z));
        let is_kept_up = escort.and_then(|escort| escort.pace);
        let throw = manner
            .throw(id)
            .map(|(by, throw)| (by, self.throw_of(manner, by, throw, is_kept_up.is_none())));
        let thrown = throw.as_ref().map(|(_, throw)| throw);
        let time = || thrown.and_then(|throw| throw.time(from, to));
        let pace = is_kept_up.map_or_else(
            || time().unwrap_or(manner.pace),
            |pace| pace.max(Escort::LEAST_PACE),
        );
        let beyond = thrown.map_or(0, |throw| throw.beyond(from.0, to.0));
        // One that is thrown high enough needs no curve.
        let bend = match thrown.map_or(0, Throw::strength) {
            0 => self.curve_of(manner).unwrap_or(Bend::STRAIGHT),
            amount => Bend {
                shape: Shape::Jump,
                amount,
                beyond,
            },
        };
        let bend = Bend { beyond, ..bend };
        self.wired.news.bend(Bent::Piece(id), bend);
        if let Some((by, throw)) = &throw {
            self.tell_bends_at_once();
            self.note_shot(id, from, to, pace, throw.reports());
            let facings = piece.item.definition.drawing.facings();
            if !facings.is_some_and(Facings::is_single) {
                self.aim(manner, *by, throw, (from.0, to.0));
            }
        }
        (pace, bend.jump())
    }

    /// Has whoever throws a piece turn to where it goes. They hop for it, if they are to and stand still.
    /// Clients see that at once, and not with what else comes of it.
    fn aim(
        &mut self,
        manner: &Manner,
        by: ItemId,
        throw: &Throw,
        (from, to): (Position, Position),
    ) {
        let shooter = throw.shooter().zip(manner.scene.as_deref());
        let Some(((source, scene), way)) = shooter.zip(throw.way(from, to)) else {
            return;
        };
        let memory = self.wired.memory(by);
        if !memory.is_some_and(|memory| memory.may_aim(scene.firing)) {
            return;
        }
        let Some(&who) = self.people_for(source, scene).first() else {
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
        let hops = turns && throw.hops() && !unit.is_walking();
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
    /// it. Says what slides, for clients to see once they know of the piece.
    fn lift(
        &mut self,
        mut pile: Vec<FloorItem>,
        by: f64,
        pace: u16,
        is_redrawn: bool,
        along: &[Who],
    ) -> Vec<Slide> {
        if by > 0.0 {
            pile.reverse();
        }
        let mut slides = Vec::new();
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
                    slides.push(Slide::of(&piece, &moved, pace));
                }
            }
        }
        slides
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
