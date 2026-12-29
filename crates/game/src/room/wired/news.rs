//! What the clients are told once everything that comes of one thing has been done.
//!
//! A stack may light up a dozen boxes and turn as many lamps on. They are told of all of it in one packet,
//! and read the messages after they have seen it.

use std::collections::BTreeMap;

use polaris_protocol::Packet;

use super::moves::{Manner, Move, Slide};
use super::{Wired, packet as wired_packet, selection};
use crate::floor::{Direction, Position, Tile};
use crate::furniture::placing::Refusal;
use crate::furniture::wired::{Bend, Extra};
use crate::furniture::{FloorItem, ItemId, Nature, packet};
use crate::room::Room;
use crate::room::bot::BotId;
use crate::room::building::Tools;
use crate::room::visitor::{Client, VisitId};

/// How much is told in one go when a pulse is told of together. What is new is looked for in what there is already, so more
/// would take longer rather than shorter.
const TOLD_AT: usize = 500;

/// What there is to tell, and when.
#[derive(Debug, Default)]
pub(super) struct News {
    batch: Batch,
    /// How many things are being seen to, each because of the one before. Nobody is told of anything before the
    /// first is done.
    open: u32,
    /// Whether an effect goes off by itself later than the others of its stack. What it does is told piece by piece,
    /// as it does it.
    is_loose: bool,
    /// The boxes that have lit up or gone out, in the order they did.
    flashes: Vec<ItemId>,
    /// Whether any of them has as part of something that is being seen to. Then they are told of with it, and
    /// otherwise with the next that is or when the room goes on.
    is_lit: bool,
    /// The stacks that are going off, the innermost last, as far as clients need not see what they move
    /// and put back again.
    stacks: Vec<Option<u32>>,
    last_stack: u32,
    /// Whether everything that is done in a pulse is told of together, and so are the heights that come of it.
    gathers: bool,
    /// How high squares have become meanwhile.
    heights: BTreeMap<Position, Tile>,
}

/// What is told together.
#[derive(Debug, Default)]
struct Batch {
    /// What has another state, in the order it came by it.
    states: Vec<ItemId>,
    /// What is drawn anew where it is, in the order it was first moved.
    redrawn: Vec<ItemId>,
    /// What does not go the usual way, and how, in the order it was first said.
    bends: Vec<(Bent, Bend)>,
    /// What slides somewhere, in the order it was first moved, and the stack that moved it. There is none if
    /// several did,
    /// or if clients are to see it slide even where it comes back to.
    slides: Vec<(Slide, Option<u32>)>,
    /// Whoever goes along with it, in the same order, and whether any of it was in the middle of a step.
    rides: Vec<(Ride, bool)>,
    /// Whoever is turned where they are, and which way, in the order they first were.
    turns: Vec<(i32, Direction)>,
    /// The way everything faced that was touched, before it was.
    faced: Vec<(ItemId, Direction)>,
    /// What is read, in the order it was written.
    lines: Vec<Words>,
}

/// Something that moves otherwise than usual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bent {
    /// Furniture.
    Piece(ItemId),
    /// Somebody, by their number in the room.
    Somebody(i32),
}

/// What clients are told of somebody whom a piece takes along.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ride {
    /// Their number in the room.
    pub(super) unit: i32,
    pub(super) from: (Position, f64),
    pub(super) to: (Position, f64),
    pub(super) body: Direction,
    pub(super) head: Direction,
    /// Whether they are in the middle of a step, and go on walking.
    pub(super) walks: bool,
    /// How many thousandths of a second it takes.
    pub(super) pace: u16,
}

/// Something that is read.
#[derive(Debug)]
pub(super) enum Words {
    /// A message for one person.
    Message(VisitId, Packet),
    /// Something a bot says aloud.
    Speech(BotId, String),
}

impl Batch {
    /// What slides somewhere, but for what is back where it was, and whoever goes along with it. If anything
    /// is left out, whoever is back where they were is too.
    fn movements(&self) -> (Vec<Slide>, Vec<Ride>) {
        let is_back = |slide: &Slide| {
            let was = self.faced.iter().find(|&&(id, _)| id == slide.id);
            slide.from == slide.to && was.is_some_and(|&(_, faced)| faced == slide.rotation)
        };
        let slides = self.slides.iter();
        let slides = slides.filter(|(slide, by)| by.is_none() || !is_back(slide));
        let slides: Vec<Slide> = slides.map(|&(slide, _)| slide).collect();
        let is_all = slides.len() == self.slides.len();
        let rides = self.rides.iter();
        let rides =
            rides.filter(|(ride, has_walked)| is_all || *has_walked || ride.from != ride.to);
        (slides, rides.map(|&(ride, _)| ride).collect())
    }
}

impl News {
    /// Has what follows be told piece by piece, or not any more.
    pub(super) const fn is_told_at_once(&mut self, is_loose: bool) {
        self.is_loose = is_loose;
    }

    /// A box has lit up, or gone out again.
    fn flash(&mut self, id: ItemId) {
        self.is_lit |= self.open > 0;
        if !self.flashes.contains(&id) {
            self.flashes.push(id);
        }
    }

    /// Something on the floor has another state.
    pub(super) fn state(&mut self, id: ItemId) {
        if !self.batch.states.contains(&id) {
            self.batch.states.push(id);
        }
    }

    /// Keeps everything that happens from now on, to be told of together.
    pub(super) const fn gather(&mut self) {
        self.open();
        self.gathers = true;
    }

    /// Does not keep how high squares become any more.
    pub(super) const fn tells_again(&mut self) {
        self.gathers = false;
    }

    /// Whether everything is kept for now.
    pub(super) const fn gathers(&self) -> bool {
        self.gathers
    }

    /// Something is about to be seen to.
    pub(super) const fn open(&mut self) {
        self.open += 1;
    }

    /// It has been. Says whether it was not part of something else.
    pub(super) const fn close(&mut self) -> bool {
        self.open = self.open.saturating_sub(1);
        self.open == 0
    }

    /// A stack goes off. If its effects go off at once, clients are not told of furniture that it moves and
    /// puts back.
    pub(super) fn begin(&mut self, is_at_once: bool) {
        self.last_stack = self.last_stack.wrapping_add(1);
        self.stacks.push(is_at_once.then_some(self.last_stack));
    }

    /// It is done.
    pub(super) fn end(&mut self) {
        self.stacks.pop();
    }

    /// Something is about to be moved.
    pub(super) fn touch(&mut self, piece: &FloorItem) {
        let id = piece.item.id;
        if self.batch.faced.iter().all(|&(other, _)| other != id) {
            self.batch.faced.push((id, piece.rotation));
        }
    }

    /// Something has been put down somewhere.
    pub(super) fn redraw(&mut self, id: ItemId) {
        if !self.batch.redrawn.contains(&id) {
            self.batch.redrawn.push(id);
        }
    }

    /// Something is about to move, and how.
    pub(super) fn bend(&mut self, what: Bent, bend: Bend) {
        if !bend.is_plain() && !self.batch.bends.contains(&(what, bend)) {
            self.batch.bends.push((what, bend));
        }
    }

    /// Whether there is so much to tell that it is better told now, although there is more to come.
    pub(super) fn is_much(&self) -> bool {
        let batch = &self.batch;
        let furniture = self.flashes.len() + batch.states.len() + batch.redrawn.len();
        let moving = batch.slides.len() + batch.rides.len() + batch.turns.len();
        furniture + moving + self.heights.len() + batch.bends.len() + batch.lines.len() >= TOLD_AT
    }

    /// How many pieces slide somewhere so far.
    pub(super) const fn sliding(&self) -> usize {
        self.batch.slides.len()
    }

    /// Has clients be told of the pieces that slide in the order these are in, but for the first so many.
    /// They are told of any other piece where they would have been.
    pub(super) fn put_in_order(&mut self, first: usize, order: &[ItemId]) {
        let Some(slides) = self.batch.slides.get_mut(first..) else {
            return;
        };
        let place = |id: ItemId| order.iter().position(|&other| other == id);
        let is_listed = |(slide, _): &&mut (Slide, Option<u32>)| place(slide.id).is_some();
        let mut sorted: Vec<_> = slides.to_vec();
        sorted.retain(|(slide, _)| place(slide.id).is_some());
        sorted.sort_by_key(|(slide, _)| place(slide.id));
        for (slot, slide) in slides.iter_mut().filter(is_listed).zip(sorted) {
            *slot = slide;
        }
    }

    /// Something slides somewhere. If it has slid already it goes on from there.
    pub(super) fn slide(&mut self, slide: Slide) {
        let stack = self.stacks.last().copied().flatten();
        let known = self
            .batch
            .slides
            .iter_mut()
            .find(|(other, _)| other.id == slide.id);
        if let Some((known, by)) = known {
            *known = Slide {
                from: known.from,
                ..slide
            };
            if *by != stack {
                *by = None;
            }
        } else {
            self.batch.slides.push((slide, stack));
        }
    }

    /// Somebody goes along with something. If they have already they go on from there.
    pub(super) fn ride(&mut self, ride: Ride) {
        let known = self
            .batch
            .rides
            .iter_mut()
            .find(|(other, _)| other.unit == ride.unit);
        if let Some((known, has_walked)) = known {
            *known = Ride {
                from: known.from,
                ..ride
            };
            *has_walked |= ride.walks;
        } else {
            self.batch.rides.push((ride, ride.walks));
        }
    }

    /// Somebody turns where they are.
    pub(super) fn turn(&mut self, unit: i32, way: Direction) {
        match self
            .batch
            .turns
            .iter_mut()
            .find(|(other, _)| *other == unit)
        {
            Some((_, known)) => *known = way,
            None => self.batch.turns.push((unit, way)),
        }
    }

    /// Something to read.
    pub(super) fn words(&mut self, words: Words) {
        self.batch.lines.push(words);
    }
}

/// One state unless it is that already, and then the other.
fn turning(lit: &'static str, out: &'static str) -> impl FnOnce(&str) -> &'static str {
    move |state| if state == lit { out } else { lit }
}

impl<C: Client> Room<C> {
    /// Has a box light up, or go out again.
    pub(super) fn flash(&mut self, id: ItemId) {
        self.light(id, turning("1", "0"));
    }

    /// Has a selector light up that has looked, or go out again. One that leaves some of what the others have
    /// found has colours of its own for that.
    pub(super) fn flash_selector(&mut self, id: ItemId) {
        let setup = self.wired.setup(id);
        let selector = setup.and_then(|setup| selection::selector(setup));
        if selector.is_some_and(|selector| selector.narrows) {
            self.light(id, turning("4", "5"));
        } else {
            self.light(id, turning("1", "2"));
        }
    }

    /// Has a box show what `next` makes of the state it is in, unless it has just shown something else.
    pub(super) fn light(&mut self, id: ItemId, next: impl FnOnce(&str) -> &'static str) {
        if self.settings.wired.hides_boxes {
            return;
        }
        let clock = self.wired.clock.clone();
        let Some(memory) = self.wired.memory(id) else {
            return;
        };
        if memory.may_flash(&clock) {
            let item = self.ground.arrangement.item(id);
            let state = next(item.map_or("", |item| item.state.as_str()));
            self.ground.arrangement.set_state(id, state.to_owned());
            self.wired.news.flash(id);
        }
    }

    /// Tells those whose clients understand it what is about to move otherwise than usual. What goes the same
    /// way is told of together.
    pub(super) fn tell_of_bends(&self, bends: &[(Bent, Bend)]) {
        let mut groups: Vec<(bool, Bend, Vec<i32>)> = Vec::new();
        for &(what, bend) in bends {
            let (is_furniture, id) = match what {
                Bent::Piece(id) => (true, self.ground.arrangement.known(id).shown()),
                Bent::Somebody(unit) => (false, unit),
            };
            let group = groups
                .iter_mut()
                .find(|(kind, other, _)| (*kind, *other) == (is_furniture, bend));
            if let Some((_, _, ids)) = group {
                ids.push(id);
            } else {
                groups.push((is_furniture, bend, vec![id]));
            }
        }
        for (is_furniture, bend, ids) in groups {
            for ids in ids.chunks(wired_packet::MOST_BENT) {
                let packet = wired_packet::bent(ids, bend, is_furniture);
                let Some(packet) = self.sound(packet) else {
                    continue;
                };
                for visitor in &self.visitors {
                    let understands = visitor.understands;
                    if (is_furniture && understands.bends) || (!is_furniture && understands.jumps) {
                        visitor.client.send(&packet);
                    }
                }
            }
        }
    }

    /// Tells everybody how something is about to move, if it is told piece by piece. Whoever throws it turns after that.
    pub(super) fn tell_bends_at_once(&mut self) {
        let news = &mut self.wired.news;
        if news.is_loose && news.open == 0 {
            let bends = std::mem::take(&mut news.batch.bends);
            self.tell_of_bends(&bends);
        }
    }

    /// Has everybody see the state something is in by now, along with all else that is being done.
    pub(in crate::room) fn show_by_wired(&mut self, id: ItemId) {
        self.wired.news.state(id);
        self.tell_at_once(true);
    }

    /// Tells everybody what there is to tell.
    pub(super) fn tell_news(&mut self) {
        let mut batch = std::mem::take(&mut self.wired.news.batch);
        if std::mem::take(&mut self.wired.news.is_lit) {
            let lit = std::mem::take(&mut self.wired.news.flashes);
            batch.states.extend(lit);
        }
        self.tell_states(&batch.states);
        self.tell_moves(&batch);
        let heights = std::mem::take(&mut self.wired.news.heights);
        if !heights.is_empty() {
            self.tell_tiles(&heights.into_values().collect::<Vec<_>>());
        }
        self.tell_words(batch.lines);
    }

    /// Tells everybody what has just been done, if it is told piece by piece. A piece that has only moved as
    /// furniture usually does goes the way things on a roller do.
    pub(super) fn tell_at_once(&mut self, is_usual: bool) {
        let news = &mut self.wired.news;
        if !news.is_loose || news.open > 0 {
            return;
        }
        let mut batch = std::mem::take(&mut news.batch);
        for id in std::mem::take(&mut batch.states) {
            if let Some(piece) = self.ground.arrangement.floor_item(id) {
                // There is more to a chest than its state.
                self.tell(if piece.item.chest.is_some() {
                    packet::floor_item_changed(piece)
                } else if matches!(piece.item.definition.kind.nature, Nature::Clock(_)) {
                    // What a clock shows is only part of its state.
                    packet::item_data(&piece.item)
                } else {
                    packet::item_state(id, &piece.item.state)
                });
                self.chest_shown(id);
            }
        }
        match batch.slides.as_slice() {
            [(slide, _)] if is_usual && batch.rides.is_empty() => {
                self.tell(wired_packet::slid(slide));
            }
            _ => self.tell_moves(&batch),
        }
        self.tell_words(batch.lines);
    }

    /// Tells everybody of the boxes that have lit up or gone out by themselves.
    pub(in crate::room) fn tell_flashes(&mut self) {
        self.wired.news.is_lit = false;
        let lit = std::mem::take(&mut self.wired.news.flashes);
        self.tell_states(&lit);
    }

    fn tell_states(&mut self, of: &[ItemId]) {
        let arrangement = &self.ground.arrangement;
        let changed = of.iter().filter_map(|&id| arrangement.floor_item(id));
        let changed: Vec<_> = changed.collect();
        if !changed.is_empty() {
            self.tell(packet::item_states(&changed));
        }
        for &id in of {
            self.chest_shown(id);
        }
    }

    fn tell_moves(&self, batch: &Batch) {
        for &id in &batch.redrawn {
            if let Some(item) = self.ground.arrangement.floor_item(id) {
                self.tell(packet::floor_item_changed(item));
            }
        }
        self.tell_of_bends(&batch.bends);
        let (slides, rides) = batch.movements();
        if !(slides.is_empty() && rides.is_empty() && batch.turns.is_empty()) {
            self.tell(wired_packet::movements(&slides, &rides, &batch.turns));
        }
    }

    /// Has somebody who builds raise something where it is, or lower it, with whatever is on it. It goes the way
    /// wired has things go.
    pub(in crate::room) fn raise_in_place(
        &mut self,
        piece: &FloorItem,
        z: f64,
        tools: Tools,
    ) -> Result<(), Refusal> {
        let mut marked = piece.clone();
        marked.item.allows_underpass |= tools.allows_underpass;
        self.ground.arrangement.put(marked);
        // What wired has to tell comes at its own time.
        let others = std::mem::take(&mut self.wired.news);
        let step = Move {
            z: Some(z),
            picked: tools.height,
            ..Move::slide(piece, piece.position)
        };
        let has_gone = self.go(&Manner::usual(), piece.item.id, step);
        if has_gone {
            let (slides, rides) = self.wired.news.batch.movements();
            if let ([alone], []) = (&*slides, &*rides) {
                self.tell(wired_packet::rolled(alone));
            } else if !slides.is_empty() {
                self.tell(wired_packet::movements(&slides, &rides, &[]));
            }
        } else {
            self.ground.arrangement.put(piece.clone());
        }
        self.wired.news = others;
        has_gone.then_some(()).ok_or(Refusal::NoSpace)
    }

    /// Has everybody see something slide where somebody has put it.
    pub(in crate::room) fn show_slide(&mut self, was: &FloorItem, is: &FloorItem) {
        let slide = Slide::of(was, is, Extra::USUAL_PACE);
        self.tell(wired_packet::movements(&[slide], &[], &[]));
    }

    pub(super) fn tell_words(&mut self, lines: Vec<Words>) {
        for words in lines {
            match words {
                Words::Message(visit, packet) => {
                    if let Some(visitor) = self.visitor(visit) {
                        visitor.client.send(&packet);
                    }
                }
                Words::Speech(bot, text) => self.speak(bot, text),
            }
        }
    }
}

impl Wired {
    /// Keeps how high some squares have become for when everything is told of, if it is to be.
    pub(in crate::room) fn keeps_heights(&mut self, tiles: &[Tile]) -> bool {
        if self.news.gathers {
            let by_place = tiles.iter().map(|tile| (tile.position(), *tile));
            self.news.heights.extend(by_place);
        }
        self.news.gathers
    }

    /// Whether there is anything to tell.
    pub(super) fn has_news(&self) -> bool {
        let batch = &self.news.batch;
        self.news.is_lit
            || !self.news.heights.is_empty()
            || !(batch.states.is_empty()
                && batch.redrawn.is_empty()
                && batch.bends.is_empty()
                && batch.slides.is_empty()
                && batch.rides.is_empty()
                && batch.turns.is_empty()
                && batch.faced.is_empty()
                && batch.lines.is_empty())
    }
}
