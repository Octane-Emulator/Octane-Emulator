//! What effects have bots and pets do.
//!
//! What a bot is made to say it says at once, and wired hears it before anybody else does. A bot that
//! [brings](Delivery) somebody something, or [goes after](Tail) them, looks again and again where they are.

use super::clock::PULSES;
use super::event::{Cause, Event, Who};
use super::monitor::About;
use super::stack::Scene;
use super::{Job, Wired};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::FloorItem;
use crate::furniture::wired::{Act, Cast, CastSource, Cue, Picks, Speech, UserSource, is_same};
use crate::room::Room;
use crate::room::bot::{BotId, Phrases, Utterance};
use crate::room::chat::Voice;
use crate::room::packet::Balloon;
use crate::room::pet::PetId;
use crate::room::visitor::{Client, VisitId};
use crate::walking::Unit;

/// How many pulses go by until a bot that brings something looks again.
const DELIVERY_EVERY: u64 = 2;

/// How many it stands next to somebody before it hands it to them.
const HANDS_OVER_AFTER: u64 = 6;

/// After how many it has nothing to do with that any more: a minute.
const DELIVERY_ENDS_AFTER: u64 = 120 * PULSES;

/// How many things a bot may be bringing people at once.
const MOST_DELIVERIES: usize = 5;

/// So many squares can be looked at for a way for as much as the least costs that wired does.
const SQUARES_OF_WORK: usize = 10;

/// How many go by until a bot that goes after somebody looks again.
const TAIL_EVERY: u64 = PULSES;

/// A bot that brings somebody something.
#[derive(Debug, Clone, Copy)]
pub(super) struct Delivery {
    bot: BotId,
    /// Its number among those in the room. It has another once it has been taken out and put down again.
    unit: i32,
    guest: VisitId,
    item: i32,
    /// The pulse it has set off in.
    begun: u64,
    /// Where they were last.
    seen_at: Position,
    /// The pulse from which on it has been next to them.
    beside_since: Option<u64>,
}

/// A bot that goes after somebody.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tail {
    bot: BotId,
    /// Whom, by their number in the hotel. It waits for them if they leave.
    user: i32,
    /// Which time it is that it was told to go after somebody. It goes by the last.
    round: u64,
    /// Whether it has got to them already since they were anywhere else.
    has_met: bool,
    /// Where it was going.
    goal: Option<Position>,
}

fn are_beside(one: Position, other: Position) -> bool {
    one.x.abs_diff(other.x) <= 1 && one.y.abs_diff(other.y) <= 1
}

impl Wired {
    /// Has a bot look after somebody it is bringing something. It forgets what it has had to bring the longest if that is
    /// more than it may.
    fn begin_delivery(&mut self, delivery: Delivery) {
        let begun = self.planned.iter().filter_map(|(&due, job)| match job {
            Job::Deliver(other) if other.unit == delivery.unit => Some((other.begun, due)),
            _ => None,
        });
        let begun: Vec<_> = begun.collect();
        if begun.len() >= MOST_DELIVERIES
            && let Some((_, due)) = begun.into_iter().min()
        {
            self.planned.remove(&due);
        }
        self.plan(delivery.begun + DELIVERY_EVERY, Job::Deliver(delivery));
    }
}

impl<C: Client> Room<C> {
    /// Has bots do something, or pets.
    pub(super) fn act_out(&mut self, scene: &Scene, cue: &Cue) {
        let Cue { cast, act } = cue;
        if let Act::Roam(picks) = act {
            self.send_pets(scene, cast, picks);
            return;
        }
        let bots = self.bots_of(cast, scene);
        match act {
            Act::Teleport(picks) => {
                let furniture = self.pieces_for(picks, scene);
                for bot in bots {
                    if let Some(to) = self.chance.pick(&furniture).map(|item| item.position) {
                        self.send_off(Who::Bot(bot), to, false);
                    }
                }
            }
            Act::Walk(picks) => {
                let furniture = self.pieces_for(picks, scene);
                for bot in bots {
                    self.have_walk_to_any(bot, &furniture);
                }
            }
            Act::Speak(speech) => {
                let about = match scene.event.who {
                    Some(Who::Visitor(visit)) => Some(visit),
                    _ => None,
                };
                let text = self.told(speech, about, scene);
                for bot in bots {
                    self.have_say(bot, &text, speech, None);
                }
            }
            Act::Address(speech, users) => {
                for visit in self.visitors_for(*users, scene) {
                    let text = self.told(speech, Some(visit), scene);
                    for &bot in &bots {
                        self.have_say(bot, &text, speech, Some(visit));
                    }
                }
            }
            Act::Bring { item, users } => {
                let guests = self.visitors_for(*users, scene);
                self.have_bring(&bots, &guests, *item);
            }
            Act::Follow { is_on: false, .. } => {
                for bot in bots {
                    self.set_tail(bot, None);
                }
            }
            Act::Follow { users, is_on: true } => {
                let people = self.visitors_for(*users, scene);
                for (bot, &visit) in bots.into_iter().zip(people.iter().cycle()) {
                    self.go_after(bot, visit);
                }
            }
            Act::Dress(figure) if Act::is_figure(figure) => {
                for bot in bots {
                    self.dress_bot(bot, figure);
                }
            }
            Act::Dance(dance) => {
                for bot in bots {
                    self.have_dance(bot, *dance);
                }
            }
            Act::Dress(_) | Act::Roam(_) => {}
        }
    }

    /// The bots a box is about, each once.
    pub(super) fn bots_of(&self, cast: &Cast, scene: &Scene) -> Vec<BotId> {
        match cast.source {
            CastSource::Named => {
                let mut bots = self.bots_called(&cast.name);
                bots.sort_unstable();
                bots
            }
            CastSource::Among(users) => {
                let mut bots = Vec::new();
                for who in self.people_for(users, scene) {
                    if let Who::Bot(bot) = who
                        && !bots.contains(&bot)
                    {
                        bots.push(bot);
                    }
                }
                bots
            }
        }
    }

    /// The bots by some name, whether in capitals or not.
    pub(super) fn bots_called(&self, name: &str) -> Vec<BotId> {
        let bots = self.residents.iter().map(|resident| &resident.bot);
        let bots = bots.filter(|bot| !name.is_empty() && is_same(&bot.name, name));
        bots.map(|bot| bot.id).collect()
    }

    /// The people a box is about, without bots and pets.
    pub(super) fn visitors_for(&self, users: UserSource, scene: &Scene) -> Vec<VisitId> {
        let people = self.people_for(users, scene).into_iter();
        let people = people.filter_map(|who| match who {
            Who::Visitor(visit) => Some(visit),
            Who::Bot(_) | Who::Pet(_) => None,
        });
        people.collect()
    }

    /// What there is on the floor of the furniture a box is about.
    fn pieces_for(&self, picks: &Picks, scene: &Scene) -> Vec<FloorItem> {
        let furniture = self.furniture_for(picks, scene).into_iter();
        let pieces = furniture.filter_map(|id| self.ground.arrangement.floor_item(id).cloned());
        pieces.collect()
    }

    /// Has a bot walk to any of some furniture, but not to what it is on.
    ///
    /// The emulator goes by the squares from a piece's own on, as many as it is long one way and wide the other, however
    /// it is turned.
    fn have_walk_to_any(&mut self, bot: BotId, furniture: &[FloorItem]) {
        let Some(at) = self.unit_of(Who::Bot(bot)).map(Unit::position) else {
            return;
        };
        let is_within = |at: u16, start: u16, size: u16| {
            at.checked_sub(start).is_some_and(|steps| steps < size)
        };
        let is_on = |piece: &FloorItem| {
            let (definition, corner) = (&piece.item.definition, piece.position);
            is_within(at.x, corner.x, definition.length)
                && is_within(at.y, corner.y, definition.width)
        };
        let others = furniture.iter().filter(|piece| !is_on(piece));
        let others: Vec<Position> = others.map(|piece| piece.position).collect();
        if let Some(&to) = self.chance.pick(&others) {
            self.have_walk(Who::Bot(bot), to);
        }
    }

    /// The words of a bot with everything written into them but its own name. What is said of somebody is only
    /// if it is about anybody.
    fn told(&mut self, speech: &Speech, about: Option<VisitId>, scene: &Scene) -> String {
        let text = match about {
            Some(visit) => self.fill_in_about(&speech.text, visit),
            None => speech.text.clone(),
        };
        self.worded(text, scene)
    }

    /// Has a bot say something, to one person or to everybody.
    ///
    /// Whoever has been shown as much as anybody may read in so short a time misses it.
    fn have_say(&mut self, bot: BotId, text: &str, speech: &Speech, to: Option<VisitId>) {
        let Some(name) = self.resident(bot).map(|resident| resident.bot.name.clone()) else {
            return;
        };
        let text = Phrases::write(text, &self.settings.bots.phrases.name, &name);
        if self.is_kept_from_saying(bot, &text) {
            return;
        }
        let addressed = to.and_then(|visit| self.visitor(visit));
        let addressed = addressed.map(|visitor| (visitor.profile.id, visitor.profile.name.clone()));
        let (voice, text) = match (addressed, speech.is_other_way) {
            (Some((id, _)), true) => (Voice::Whisper(id), text),
            (Some((_, name)), false) => (Voice::Talk, format!("{name}: {text}")),
            (None, true) => (Voice::Shout, text),
            (None, false) => (Voice::Talk, text),
        };
        self.utter_as_bot(
            bot,
            Utterance {
                text,
                voice,
                balloon: Balloon {
                    width: speech.width,
                    is_anonymous: speech.is_anonymous,
                },
                is_by_wired: true,
            },
        );
    }

    /// Has wired hear what a bot is about to say. Says whether nobody else is to.
    pub(in crate::room) fn is_kept_from_saying(&mut self, bot: BotId, text: &str) -> bool {
        if !self.wired.waits_for(Cause::Said) {
            return false;
        }
        self.answer_bot(&Event::uttered(Who::Bot(bot), text))
    }

    /// Has each of some bots bring something to one of some people. Without any bots, people just get it.
    fn have_bring(&mut self, bots: &[BotId], guests: &[VisitId], item: i32) {
        if bots.is_empty() {
            for &guest in guests {
                self.have_hold(Who::Visitor(guest), item);
            }
        }
        for (&bot, &guest) in bots.iter().zip(guests.iter().cycle()) {
            let Some(at) = self.unit_of(Who::Visitor(guest)).map(Unit::position) else {
                continue;
            };
            let Some((unit, from)) = self
                .unit_of(Who::Bot(bot))
                .map(|unit| (unit.id(), unit.position()))
            else {
                continue;
            };
            self.have_hold(Who::Bot(bot), item);
            if are_beside(from, at) {
                self.have_hold(Who::Visitor(guest), item);
                self.have_hold(Who::Bot(bot), 0);
            } else if self.have_walk_beside(bot, at) {
                let now = self.wired.clock.now();
                let delivery = Delivery {
                    bot,
                    unit,
                    guest,
                    item,
                    begun: now,
                    seen_at: at,
                    beside_since: None,
                };
                self.wired.begin_delivery(delivery);
            }
        }
    }

    /// Puts something in the hand of a person or a bot, or takes it from them.
    pub(super) fn have_hold(&mut self, who: Who, item: i32) {
        let bearing = match who {
            Who::Visitor(visit) => {
                let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
                visitor.map(|visitor| (&mut visitor.bearing, visitor.unit.id()))
            }
            Who::Bot(bot) => {
                let resident = self.residents.iter_mut().find(|r| r.bot.id == bot);
                resident.map(|resident| (&mut resident.bearing, resident.unit.id()))
            }
            Who::Pet(_) => None,
        };
        let packet = bearing.map(|(bearing, unit)| bearing.hold(unit, item));
        if let Some(packet) = packet {
            self.tell(packet);
        }
    }

    /// Goes on with a bot that brings something.
    pub(super) fn go_on_delivering(&mut self, mut delivery: Delivery) {
        let Delivery { bot, guest, .. } = delivery;
        let now = self.wired.clock.now();
        let unit = self.unit_of(Who::Bot(bot));
        let unit = unit.filter(|unit| unit.id() == delivery.unit);
        let Some(at) = unit.map(Unit::position) else {
            return;
        };
        if now - delivery.begun > DELIVERY_ENDS_AFTER {
            return;
        }
        let guest_at = self.unit_of(Who::Visitor(guest)).map(Unit::position);
        if are_beside(at, guest_at.unwrap_or(delivery.seen_at)) {
            let since = *delivery.beside_since.get_or_insert(now);
            if now - since >= HANDS_OVER_AFTER {
                self.have_hold(Who::Visitor(guest), delivery.item);
                self.have_hold(Who::Bot(bot), 0);
                return;
            }
        } else {
            delivery.beside_since = None;
            if let Some(guest_at) = guest_at.filter(|&at| at != delivery.seen_at) {
                delivery.seen_at = guest_at;
                if !self.have_walk_beside(bot, guest_at) {
                    return;
                }
            }
        }
        self.wired
            .plan(now + DELIVERY_EVERY, Job::Deliver(delivery));
    }

    /// The squares around somebody that a bot could go to, from west to east.
    fn free_beside(&self, bot: BotId, around: Position) -> Vec<Position> {
        let is_taken = |square: Position| {
            let mut others = self.everybody().filter(|(who, _)| *who != Who::Bot(bot));
            others.any(|(_, unit)| unit.position() == square)
        };
        let sides = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y)));
        let squares = sides.filter(|&side| side != (0, 0)).filter_map(|(x, y)| {
            let square = Position::new(
                around.x.checked_add_signed(x)?,
                around.y.checked_add_signed(y)?,
            );
            let tile = self.ground.layout.tile(square)?;
            let is_open = !matches!(tile.state(), TileState::Invalid | TileState::Blocked);
            (is_open && !is_taken(square)).then_some(square)
        });
        squares.collect()
    }

    /// Has a bot set off for the square next to somebody that is the fewest steps away. Says whether there is a way.
    fn have_walk_beside(&mut self, bot: BotId, around: Position) -> bool {
        let who = Who::Bot(bot);
        let Some(from) = self.unit_of(who).map(Unit::position) else {
            return false;
        };
        let far = |to: &Position| {
            let (x, y) = (from.x.abs_diff(to.x), from.y.abs_diff(to.y));
            let (long, short) = (u32::from(x.max(y)), u32::from(x.min(y)));
            // With as many steps, the more of them are across, the farther it is.
            (long, short)
        };
        let mut squares = self.free_beside(bot, around);
        let nearest = squares.iter().map(far).min();
        squares.retain(|square| Some(far(square)) == nearest);
        let Some(&to) = self.chance.pick(&squares) else {
            return false;
        };
        self.have_walk(who, to);
        self.let_walk(who);
        self.forget_errand(bot);
        let unit = self.unit_of(who);
        unit.is_some_and(|unit| unit.position() == to || unit.path().next().is_some())
    }

    fn set_tail(&mut self, bot: BotId, round: Option<u64>) {
        if let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == bot) {
            resident.follows = round;
        }
    }

    /// Has a bot go after somebody from now on, and after nobody else.
    fn go_after(&mut self, bot: BotId, visit: VisitId) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let (user, there) = (visitor.profile.id, visitor.unit.position());
        let Some(at) = self.unit_of(Who::Bot(bot)).map(Unit::position) else {
            return;
        };
        let round = self.wired.next_firing();
        self.set_tail(bot, Some(round));
        let tail = Tail {
            bot,
            user,
            round,
            // It has not got to somebody it was next to all along.
            has_met: are_beside(at, there),
            goal: None,
        };
        self.wired.plan(self.wired.clock.now(), Job::Tail(tail));
    }

    /// Goes on with a bot that goes after somebody.
    pub(super) fn go_on_tailing(&mut self, mut tail: Tail) {
        let is_its_last = |resident: &&crate::room::Resident| resident.follows == Some(tail.round);
        let Some(resident) = self.resident(tail.bot).filter(is_its_last) else {
            return;
        };
        let at = resident.unit.position();
        let is_standing = !resident.unit.is_walking();
        let visitor = self.visitors.iter().find(|v| v.profile.id == tail.user);
        let there = visitor.map(|visitor| (visitor.visit, visitor.unit.position()));
        if let Some((visit, there)) = there.filter(|_| is_standing) {
            let has_arrived = tail.goal.take() == Some(at);
            if are_beside(at, there) {
                if !tail.has_met && has_arrived {
                    self.notice_meeting(tail.bot, visit);
                }
                tail.has_met = true;
            } else {
                tail.has_met = false;
                let squares = self.free_beside(tail.bot, there);
                if let Some(&to) = self.chance.pick(&squares) {
                    tail.goal = Some(to);
                    self.have_walk(Who::Bot(tail.bot), to);
                    self.let_walk(Who::Bot(tail.bot));
                }
            }
        }
        let due = self.wired.clock.now() + TAIL_EVERY;
        self.wired.plan(due, Job::Tail(tail));
    }

    /// Has the triggers go off that wait for a bot to get to somebody.
    pub(in crate::room) fn notice_meeting(&mut self, bot: BotId, guest: VisitId) {
        self.happen(Event {
            target: Some(Who::Visitor(guest)),
            ..Event::new(Cause::Met, Some(Who::Bot(bot)))
        });
    }

    /// Sends pets to furniture, each to any piece it can get to.
    fn send_pets(&mut self, scene: &Scene, cast: &Cast, picks: &Picks) {
        let furniture = self.pieces_for(picks, scene);
        if furniture.is_empty() {
            return;
        }
        let name = cast.name.trim();
        for pet in self.pets_of(cast.source, name, scene) {
            let mut furniture = furniture.clone();
            self.chance.shuffle(&mut furniture);
            let to = furniture
                .iter()
                .find_map(|item| self.way_to(Who::Pet(pet), item));
            let from = self.unit_of(Who::Pet(pet)).map(Unit::position);
            let Some(to) = to.filter(|_| to != from) else {
                continue;
            };
            if let Some(companion) = self.companions.iter_mut().find(|c| c.pet.id == pet) {
                companion.is_sent();
            }
            self.let_walk(Who::Pet(pet));
            self.have_walk(Who::Pet(pet), to);
        }
    }

    /// The pets a box is about, each once. One that carries somebody goes where they want.
    fn pets_of(&self, source: CastSource, name: &str, scene: &Scene) -> Vec<PetId> {
        let mut pets = match source {
            CastSource::Named if name.is_empty() => Vec::new(),
            CastSource::Named => {
                let mut pets: Vec<PetId> = self.companions.iter().map(|c| c.pet.id).collect();
                pets.sort_unstable();
                pets
            }
            CastSource::Among(users) => {
                let mut pets = Vec::new();
                for who in self.people_for(users, scene) {
                    if let Who::Pet(pet) = who
                        && !pets.contains(&pet)
                    {
                        pets.push(pet);
                    }
                }
                pets
            }
        };
        pets.retain(|&pet| {
            self.companion(pet).is_some_and(|companion| {
                let is_called = name.is_empty() || is_same(&companion.pet.name, name);
                is_called && companion.rider.is_none()
            })
        });
        pets
    }

    /// The square of a piece, or around it if there is no being on it, that is nearest to somebody of those they can
    /// get to.
    pub(super) fn way_to(&mut self, who: Who, piece: &FloorItem) -> Option<Position> {
        let from = self.unit_of(who)?.position();
        let covered: Vec<Position> = piece.footprint().collect();
        let mut squares = covered.clone();
        squares.retain(|&square| self.is_place_to_be(square));
        if squares.is_empty() {
            let layout = &self.ground.layout;
            let around = covered.iter().flat_map(|&square| {
                let ways = (0..8).map(Direction::from_rotation);
                ways.filter_map(move |way| layout.step(square, way, 0))
            });
            for square in around {
                if !covered.contains(&square) && !squares.contains(&square) {
                    squares.push(square);
                }
            }
        }
        squares.retain(|&square| {
            let tile = self.ground.layout.tile(square);
            let is_floor = tile.is_some_and(|tile| {
                !matches!(tile.state(), TileState::Invalid | TileState::Blocked)
            });
            let is_taken = self
                .everybody()
                .any(|(other, unit)| other != who && unit.position() == square);
            is_floor && !is_taken && self.is_place_to_be(square)
        });
        squares.sort_by(|&one, &other| from.distance(one).total_cmp(&from.distance(other)));
        squares
            .into_iter()
            .find(|&to| to == from || self.is_way(who, to))
    }

    /// Whether anybody could stand on a square, or sit or lie down there.
    fn is_place_to_be(&self, square: Position) -> bool {
        let Some(tile) = self.ground.layout.tile(square) else {
            return false;
        };
        let arrangement = &self.ground.arrangement;
        let has_visitor = self.visitors.iter().any(|v| v.unit.position() == square);
        let is_rest = arrangement.seat_on_top(square).is_some() || arrangement.is_bed(square);
        (is_rest && !has_visitor) || self.ground.is_free_to_stand(tile)
    }

    /// Whether there is a way for somebody to a square. None is looked for once wired has done as much as it may, for
    /// to find that there is none takes going everywhere.
    fn is_way(&mut self, who: Who, to: Position) -> bool {
        let Some(mut unit) = self.unit_of(who).cloned() else {
            return false;
        };
        let now = self.wired.time();
        if !self.wired.monitor.has_time_for(1, now) {
            // This notes it.
            return self.admits_work(1, "looking for a way", About::named("pet_move"));
        }
        unit.stop();
        self.ground.drive(&mut unit, to);
        let work = self.ground.searched().div_ceil(SQUARES_OF_WORK);
        let work = u32::try_from(work).unwrap_or(u32::MAX);
        self.wired.monitor.has_done(work, now);
        unit.path().next().is_some()
    }
}
