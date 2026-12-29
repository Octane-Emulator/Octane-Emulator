//! People who are not what they are: out of sight, an animal to everybody, or led by somebody else.

use polaris_protocol::{Packet, WriteError};

use super::chat::Line;
use super::ledger::Entry;
use super::visitor::{Client, VisitId, Visitor};
use super::wired::{Cause, Event, Who};
use super::{Room, packet, pet};

use crate::furniture::{FloorItem, ItemId, Nature, packet as furniture_packet};

/// The animal somebody looks like, by the client's number for it, its breed, and the colour it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    /// What animal.
    pub species: i32,
    /// Which breed.
    pub breed: i32,
    /// Its colour, as six digits for the red, green and blue in it. What was typed is not looked at.
    pub colour: String,
}

/// Whether a piece of furniture is a box of wired.
pub(super) fn is_wired(item: &FloorItem) -> bool {
    matches!(
        item.item.definition.kind.nature,
        Nature::Wired(_) | Nature::Chest(_)
    )
}

/// How somebody is seen, and whom they lead.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Guise {
    /// Nobody sees them, and those who come in are not told of them.
    pub(super) is_unseen: bool,
    /// What they look like instead of a person.
    pub(super) shape: Option<Shape>,
    /// Who goes, dances and waves when they want to do so themselves.
    pub(super) leads: Option<VisitId>,
}

impl<C> Visitor<C> {
    /// Shows somebody as the animal they look like, in the place of the person. Nothing if they look like themselves.
    pub(super) fn show_shape(&self) -> impl Iterator<Item = Result<Packet, WriteError>> {
        let shape = self.guise.shape.as_ref();
        let shown = shape.map(|shape| {
            [
                packet::user_removed(self.unit.id()),
                pet::packet::person(&self.profile, &self.unit, shape),
            ]
        });
        shown.into_iter().flatten()
    }
}

impl<C: Client> Room<C> {
    /// Who does what somebody wants to do themselves: they, or whom they lead, as long as that one is here.
    pub(super) fn led_by(&mut self, visit: VisitId) -> VisitId {
        let leads = self.visitor(visit).and_then(|visitor| visitor.guise.leads);
        let Some(led) = leads else {
            return visit;
        };
        if self.visitor(led).is_some() {
            return led;
        }
        self.lead_on(visit, None);
        visit
    }

    /// Somebody leads this one from now on, or nobody.
    pub(super) fn lead_on(&mut self, visit: VisitId, whom: Option<VisitId>) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.guise.leads = whom;
        }
    }

    /// Shows somebody as a crocodile to whoever is here, and tells them this. The room itself does not remember it.
    pub(super) fn turn_crocodile(&self, visit: VisitId, line: &Line) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let unit = &visitor.unit;
        self.tell_one(
            visit,
            packet::line(line, unit.id(), &visitor.profile.name_style),
        );
        let crocodile = Shape {
            species: 2,
            breed: 1,
            colour: "FFFFFF".to_owned(),
        };
        self.tell(packet::user_removed(unit.id()));
        self.tell(pet::packet::person(&visitor.profile, unit, &crocodile));
    }

    /// Somebody looks like an animal from now on.
    pub(super) fn take_shape(&mut self, visit: VisitId, shape: Shape) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.guise.shape = Some(shape);
        let told: Vec<_> = visitor.show_shape().collect();
        for packet in told {
            self.tell(packet);
        }
    }

    /// Somebody's client is another one from now on.
    pub(super) fn reconnect(&mut self, visit: VisitId, client: C) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.client.give_way(client);
        }
    }

    /// Somebody goes out of sight, or comes in by the door as if they had been away.
    pub(super) fn vanish(&mut self, visit: VisitId, is_unseen: bool) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.guise.is_unseen = is_unseen;
        if is_unseen {
            let unit = visitor.unit.id();
            self.tell(packet::user_removed(unit));
            return;
        }
        let from = visitor.unit.position();
        let door = self.ground.layout.door();
        self.ground.leap(&mut visitor.unit, door);
        let user = visitor.profile.id;
        let told = [
            packet::users([(&visitor.profile, &visitor.unit, visitor.by)]),
            packet::user_status(&[visitor.unit.announce()]),
        ];
        self.tread(Who::Visitor(visit), from, door);
        for packet in told {
            self.tell(packet);
        }
        self.happen(Event::new(Cause::Entered, Some(Who::Visitor(visit))));
        self.greet(user);
        self.meet_owner(visit);
    }

    /// Takes the boxes of the wired of the room out of sight for everybody, or shows them again.
    pub(super) fn hide_wired(&mut self, are_hidden: bool) {
        self.settings.wired.hides_boxes = are_hidden;
        let boxes = self.ground.arrangement.floor_items();
        let boxes: Vec<&FloorItem> = boxes.filter(|item| is_wired(item)).collect();
        let told: Vec<_> = if are_hidden {
            let gone = boxes.into_iter().map(furniture_packet::floor_item_removed);
            gone.collect()
        } else {
            match furniture_packet::floor_items(boxes.into_iter()) {
                Ok(packets) => packets.into_iter().map(Ok).collect(),
                Err(error) => vec![Err(error)],
            }
        };
        for packet in told {
            self.tell(packet);
        }
    }

    /// Tells whether what somebody has clicked is there.
    pub(super) fn seek_treasure(&self, visit: VisitId, id: ItemId) {
        if self.ground.arrangement.floor_item(id).is_some() {
            self.ledger.enter(Entry::Sought(visit, id));
        }
    }

    /// Says how a piece of furniture is, for somebody who looks into it.
    pub(super) fn examine(&self, visit: VisitId, id: ItemId, clicked: i32) {
        let arrangement = &self.ground.arrangement;
        let on_floor = arrangement.floor_item(id).map(|item| {
            let at = item.position;
            let place = (i32::from(at.x), i32::from(at.y), item.z);
            (&item.item, place, i32::from(item.rotation.rotation()))
        });
        let found = on_floor.or_else(|| Some((arrangement.item(id)?, (0, 0, 0.0), 0)));
        if let Some((item, at, rotation)) = found {
            self.ledger.enter(Entry::LookedInto(Box::new(Findings {
                visit,
                item: item.clone(),
                at,
                rotation,
                clicked,
            })));
        }
    }
}

/// How a piece of furniture is that somebody has looked into.
#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    /// Who wants to know.
    pub visit: VisitId,
    /// The piece.
    pub item: crate::furniture::Item,
    /// Where it is, and how high, which on a wall is nowhere.
    pub at: (i32, i32, f64),
    /// Which way it is turned.
    pub rotation: i32,
    /// The state that the client has it be in next.
    pub clicked: i32,
}
