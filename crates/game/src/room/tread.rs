//! What comes of stepping onto furniture and off it: plates go down, pools have people swim.

use super::goal::Goal;
use super::ledger::{Entry, Outfit};
use super::visitor::Client;
use super::wired::{Cause, Event, Who};
use super::{Room, packet};
use crate::floor::Position;
use crate::furniture::{Arrangement, Conduct, FloorItem, Gate, Goods, ItemId, Nature, Tread};
use crate::room::profile::Gender;
use crate::walking::Status;

/// The effect that somebody has who swims.
const SWIMS: i32 = 29;

/// The effect somebody comes to have who steps off something, which is that of what lies under it. `None` when
/// nothing changes: it has no effect on them, or both have the same on men or on women.
pub(super) fn effect_after(
    arrangement: &Arrangement,
    id: ItemId,
    from: Position,
    gender: Gender,
) -> Option<i32> {
    let left = arrangement.item(id)?;
    let service = &left.definition.service;
    let is_machine = matches!(left.definition.kind.conduct, Conduct::Vend(..));
    if is_machine || service.effect_on(gender) <= 0 {
        return None;
    }
    let under = arrangement.top(from, Some(id));
    let under = under.map(|item| &item.item.definition.service);
    if under.is_some_and(|under| {
        under.effect_on_men == service.effect_on_men
            || under.effect_on_women == service.effect_on_women
    }) {
        return None;
    }
    Some(under.map_or(0, |under| under.effect_on(gender)))
}

impl<C: Client> Room<C> {
    /// Gives somebody something to hold, or an effect, which lasts for some cycles or until they get another.
    /// Pets get nothing.
    pub(super) fn give(&mut self, who: Who, goods: Goods, what: i32, lasts: Option<u32>) {
        if let (Who::Visitor(visit), Goods::Effect) = (who, goods)
            && self.saddle_effect(visit).is_some_and(|only| only != what)
        {
            return;
        }
        let (unit, bearing) = match who {
            Who::Visitor(visit) => {
                let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
                    return;
                };
                (visitor.unit.id(), &mut visitor.bearing)
            }
            Who::Bot(bot) => {
                let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == bot) else {
                    return;
                };
                (resident.unit.id(), &mut resident.bearing)
            }
            Who::Pet(_) => return,
        };
        let packet = match goods {
            Goods::Held => bearing.hold(unit, what),
            Goods::Effect => bearing.wear_for(unit, what, lasts),
        };
        self.tell(packet);
        if goods == Goods::Held && what > 0 {
            self.befall(Cause::TookItem, who);
        }
    }

    pub(super) fn gender_of(&self, who: Who) -> Option<Gender> {
        match who {
            Who::Visitor(visit) => self.visitor(visit).map(|visitor| visitor.profile.gender),
            Who::Bot(bot) => {
                let resident = self.residents.iter().find(|r| r.bot.id == bot);
                resident.map(|resident| resident.bot.gender)
            }
            Who::Pet(_) => None,
        }
    }

    /// Somebody has got from one square to another.
    pub(super) fn tread(&mut self, who: Who, from: Position, to: Position) {
        let arrangement = &self.ground.arrangement;
        let top = |at| arrangement.top(at, None).map(|item| item.item.id);
        let (left, entered) = (top(from), top(to));
        if from == to || left == entered {
            return;
        }
        self.change_footing(who, from, left, entered);
    }

    /// Somebody has stepped off something, or onto something else, or both.
    pub(super) fn change_footing(
        &mut self,
        who: Who,
        from: Position,
        left: Option<ItemId>,
        entered: Option<ItemId>,
    ) {
        if let Some(left) = left {
            self.step_off(who, left, from);
            self.play_off(who, left, from);
        }
        if let Some(entered) = entered {
            self.step_on(who, entered);
            self.put_clothes_on(who, entered);
            self.step_onto_teleporter(who, entered);
            self.leave_through(who, entered);
        }
    }

    /// Somebody has stepped onto something.
    pub(super) fn step_on(&mut self, who: Who, id: ItemId) {
        if self.is_harmless(who, id) {
            return;
        }
        let before = self.effect_of(who);
        let Some(definition) = self.ground.arrangement.item(id).map(|i| &i.definition) else {
            return;
        };
        let tread = definition.kind.tread;
        let is_machine = matches!(definition.kind.conduct, Conduct::Vend(..));
        let is_water = definition.kind.nature == Nature::Water && !definition.kind.has_heights;
        let gender = self.gender_of(who);
        let effect = gender.map_or(0, |gender| definition.service.effect_on(gender));
        if effect > 0 && !is_machine && self.effect_of(who) != effect {
            self.give(who, Goods::Effect, effect, None);
            if effect == SWIMS {
                self.strive_as(who, Goal::Swim);
            }
        }
        if is_water {
            self.swim(who, true);
        }
        match tread {
            Tread::Plain => {}
            Tread::Plate { .. } => self.press_down(id),
            Tread::Costume => self.dress_up(who, id, effect),
            Tread::Exercise => {
                self.dress_up(who, id, effect);
                self.work_out(who, id);
                self.begin_workout(who, id);
            }
            Tread::Trap => self.snare(who, id, before),
            Tread::Slope => self.slide(who),
            Tread::Provide => self.provide(who, id),
            Tread::Count => self.count(id, 1),
            Tread::Serve => self.offer_later(who, id),
            Tread::Gate(_) => self.open_gate(who, id),
        }
        self.play_on(who, id);
    }

    /// Whoever walks right up to some furniture has a part of their figure from it, and keeps that.
    fn put_clothes_on(&mut self, who: Who, id: ItemId) {
        let Who::Visitor(visit) = who else { return };
        if self.is_harmless(who, id) {
            return;
        }
        let Some((item, visitor)) = self
            .ground
            .arrangement
            .floor_item(id)
            .zip(self.visitor(visit))
        else {
            return;
        };
        let definition = &item.item.definition;
        let goal = visitor.unit.goal();
        let [before, _] = visitor.trail;
        if definition.service.clothes.is_empty()
            || !definition.kind.noticed.begins
            || goal != item.position
            || before == Some(goal)
        {
            return;
        }
        let outfit = Outfit {
            figure: dressed_in(&visitor.profile.figure, &definition.service.clothes),
            is_own: !self.games.kits.contains_key(&visit),
            is_worn: true,
        };
        self.try_on(visit, &outfit);
        self.ledger.enter(Entry::Kitted(visit, outfit));
    }

    /// Somebody wears the effect of something for as long as they are on it, and it is down.
    fn dress_up(&mut self, who: Who, id: ItemId, effect: i32) {
        if self.gender_of(who).is_some() {
            self.give(who, Goods::Effect, effect, None);
        }
        self.press_down(id);
    }

    /// Somebody has stepped off something, from this square.
    pub(super) fn step_off(&mut self, who: Who, id: ItemId, from: Position) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let tread = item.definition.kind.tread;
        if item.definition.kind.nature == Nature::Water && !item.definition.kind.has_heights {
            self.swim(who, false);
        }
        match tread {
            Tread::Costume | Tread::Trap => {}
            Tread::Exercise => self.stop_working_out(who, id),
            Tread::Slope => {
                self.lose_effect(who, id, from);
                self.stop_sliding(who);
            }
            _ => self.lose_effect(who, id, from),
        }
        self.lighten(id);
    }

    /// Something has somebody less on it, who may be gone.
    pub(super) fn lighten(&mut self, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        match item.map(|item| item.definition.kind.tread) {
            Some(Tread::Plate { .. } | Tread::Costume | Tread::Exercise) => self.press_down(id),
            Some(Tread::Count) => self.count(id, -1),
            Some(Tread::Gate(gate)) => self.shut_gate_later(id, gate),
            Some(Tread::Plain | Tread::Serve | Tread::Trap | Tread::Slope | Tread::Provide)
            | None => {}
        }
    }

    /// A pet that can swim does so while it is in the water.
    fn swim(&mut self, who: Who, is_in: bool) {
        let Who::Pet(id) = who else { return };
        let now = self.wired.now();
        let pet = self.companions.iter_mut().find(|c| c.pet.id == id);
        let Some(pet) = pet.filter(|companion| companion.pet.species.swims) else {
            return;
        };
        if is_in {
            pet.unit.set_status(Status::Swim, "");
        } else {
            pet.unit.clear_status(Status::Swim);
        }
        let news = (!pet.unit.is_walking()).then(|| pet.unit.report(now));
        if let Some(news) = news.flatten() {
            self.tell(packet::user_status(&[news]));
        }
    }

    /// Somebody loses the effect of what they have stepped off.
    fn lose_effect(&mut self, who: Who, id: ItemId, from: Position) {
        let next = self
            .gender_of(who)
            .and_then(|gender| effect_after(&self.ground.arrangement, id, from, gender));
        if let Some(next) = next {
            self.give(who, Goods::Effect, next, None);
        }
    }

    /// Everybody but pets who is on one of these squares, with where that is.
    pub(super) fn people_on(&self, squares: &[Position]) -> Vec<(Who, Position)> {
        let people = self.visitors.iter();
        let people = people.map(|v| (Who::Visitor(v.visit), v.unit.position()));
        let bots = self.residents.iter();
        let bots = bots.map(|r| (Who::Bot(r.bot.id), r.unit.position()));
        people
            .chain(bots)
            .filter(|(_, at)| squares.contains(at))
            .collect()
    }

    /// Something has been moved. Whoever was on it and is not any more has stepped off it, and a plate goes by
    /// where it is now.
    pub(super) fn moved_from_under(&mut self, was: &FloorItem, is: &FloorItem) {
        self.moved_from_under_all_but(&[], was, is);
    }

    /// Does the same, but for some who have gone along with it.
    pub(super) fn moved_from_under_all_but(
        &mut self,
        along: &[Who],
        was: &FloorItem,
        is: &FloorItem,
    ) {
        if is.item.definition.kind.tread == Tread::Gate(Gate::Guild) {
            // It shuts at once, whoever is on it.
            self.ground
                .arrangement
                .set_state(is.item.id, "0".to_owned());
            self.show_state(is.item.id);
            return;
        }
        if is.item.definition.kind.tread == Tread::Exercise {
            return self.shift_equipment(along, was, is);
        }
        let (before, now): (Vec<_>, Vec<_>) = (was.footprint().collect(), is.footprint().collect());
        for (who, at) in self.people_on(&before) {
            if !now.contains(&at) && !along.contains(&who) {
                self.step_off(who, is.item.id, at);
            }
        }
        if matches!(
            is.item.definition.kind.tread,
            Tread::Plate { .. } | Tread::Costume
        ) {
            let state = was.item.state.clone();
            self.ground.arrangement.set_state(is.item.id, state);
            self.press_down(is.item.id);
        }
    }

    /// Something is gone from under people, and with it the effect it had on them.
    pub(super) fn taken_from_under(&mut self, was: &FloorItem) {
        let squares: Vec<Position> = was.footprint().collect();
        for (who, _) in self.people_on(&squares) {
            match was.item.definition.kind.tread {
                Tread::Exercise => self.stop_working_out(who, was.item.id),
                Tread::Slope => self.stop_sliding(who),
                _ => {}
            }
        }
        let service = &was.item.definition.service;
        if !service.has_effect() {
            return;
        }
        let under = self.ground.arrangement.top(was.position, None);
        let under = under.map(|item| item.item.definition.service.clone());
        for (who, _) in self.people_on(&squares) {
            let Some(gender) = self.gender_of(who) else {
                continue;
            };
            let effect = service.effect_on(gender);
            if effect > 0 && self.effect_of(who) == effect {
                let next = under.as_ref().map_or(0, |under| under.effect_on(gender));
                self.give(who, Goods::Effect, next, None);
            }
        }
    }

    /// Has a plate go down or up, by who is on it. Everybody is told, whether that is news or not.
    pub(super) fn press_down(&mut self, id: ItemId) {
        let Some(plate) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let needs_all = plate.item.definition.kind.tread == Tread::Plate { needs_all: true };
        let squares: Vec<Position> = plate.footprint().collect();
        let on_it = self.people_on(&squares);
        let is_taken = |square: &Position| on_it.iter().any(|(_, at)| at == square);
        let is_down = if needs_all {
            squares.iter().all(is_taken)
        } else {
            squares.iter().any(is_taken)
        };
        let state = if is_down { "1" } else { "0" };
        let has_changed = plate.item.state != state;
        self.ground.arrangement.set_state(id, state.to_owned());
        self.show_state(id);
        if has_changed {
            self.happen(Event::new(Cause::Changed, None).with(id));
        }
    }

    /// Counts one more on something, or one less, as far as it has states for them.
    fn count(&mut self, id: ItemId, more: i32) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let count = item.state.parse::<i32>().unwrap_or(0).saturating_add(more);
        let count = count.min(item.definition.states).max(0);
        self.ground.arrangement.set_state(id, count.to_string());
        self.save(id);
        self.show_state(id);
    }
}

/// A figure with these parts instead of its own of the same kinds.
fn dressed_in(figure: &str, clothes: &str) -> String {
    let kind = |part: &str| part.split('-').next().unwrap_or_default().to_owned();
    let new: Vec<String> = clothes.split('.').map(kind).collect();
    let kept = figure.split('.').filter(|part| !new.contains(&kind(part)));
    let kept: Vec<&str> = kept.collect();
    format!("{}.{clothes}", kept.join("."))
}
