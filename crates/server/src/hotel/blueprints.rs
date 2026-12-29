//! Codes for all boxes of a room, with which others build them again in theirs.
//!
//! The hotel writes and reads the [codes](crate::wired::blueprint), away from its own thread, for there can be a lot in one.
//! What is on them the room says, and what becomes of them there. Of the boxes that are to be set the hotel words the forms as
//! for any that somebody sets, which is done elsewhere as well, hands over what is to come out of the inventory, and looks up
//! what the forms go by outside of the room.

use std::collections::HashSet;
use std::sync::Arc;

use polaris_game::furniture::Nature;
use polaris_game::furniture::wired::{Blueprint, OwnGuild};
use polaris_game::{
    Appraisal, Construction, ItemId, Material, Spare, Supplies, VisitId, WiredCommand,
};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::ledger::MOVABLES;
use super::renting::let_rents_run;
use super::{Hotel, Moment};
use crate::commons;
use crate::session::BuildOrder;
use crate::wired::blueprint::{self, Status};
use crate::wired::packet;

/// The way of writing codes that clients can read.
const READABLE: i32 = 1;

impl Hotel {
    /// Whether somebody may set the boxes of the room they are in. It is nothing if they are in none.
    fn may_copy_boxes(&self, id: ConnectionId) -> Option<bool> {
        self.wired_access(id).map(|(access, _)| access.modify)
    }

    /// Somebody wants a code for the boxes of the room they are in.
    pub(super) fn draw_up(&self, id: ConnectionId, version: i32) {
        let refused = match self.may_copy_boxes(id) {
            None => return,
            Some(false) => Status::NotAllowed,
            Some(true) if version != READABLE => Status::Unknown,
            Some(true) => return self.act(id, |visit| WiredCommand::DrawUp(visit).into()),
        };
        self.tell(id, packet::code(refused, 0, ""));
    }

    /// The boxes of a room are drawn up, unless there are too many.
    pub(super) fn drawn_up(&self, visit: VisitId, count: usize, blueprint: Option<Box<Blueprint>>) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(blueprint) = blueprint else {
            self.tell(id, packet::code(Status::TooMany, count, ""));
            return;
        };
        if count == 0 {
            self.tell(id, packet::code(Status::Nothing, 0, ""));
            return;
        }
        self.ask_then(
            asker(self, id),
            move |_| Ok(blueprint::write(&blueprint)),
            move |hotel, code, _| {
                let packet = match code {
                    Ok(Ok(code)) => packet::code(Status::Done, count, &code),
                    Ok(Err(why)) => packet::code(why, count, ""),
                    // Nobody has asked the database anything.
                    Err(_) => return,
                };
                hotel.tell(id, packet);
            },
        );
    }

    /// Somebody wants the boxes in a code built in the room they are in, or to know what would become of that.
    pub(super) fn build_boxes(&self, id: ConnectionId, order: BuildOrder) {
        let is_meant = order.is_meant;
        match (self.may_copy_boxes(id), self.whereabouts(id)) {
            (Some(true), Some((_, visit))) => self.ask_then(
                asker(self, id),
                move |_| Ok(blueprint::read(&order.code).map(|blueprint| (blueprint, order))),
                move |hotel, read, now| match read {
                    Ok(Ok((blueprint, order))) => {
                        hotel.plan_boxes((id, visit), blueprint, &order, now);
                    }
                    Ok(Err(why)) => hotel.refuse_to_build(id, why, is_meant),
                    Err(_) => {}
                },
            ),
            (Some(_), _) => self.refuse_to_build(id, Status::NotAllowed, is_meant),
            (None, _) => {}
        }
    }

    fn refuse_to_build(&self, id: ConnectionId, why: Status, is_meant: bool) {
        self.tell(id, packet::report(&blueprint::refusal(why, is_meant)));
    }

    /// The code is read. If they are still there the room says what becomes of it.
    fn plan_boxes(
        &mut self,
        (id, visit): (ConnectionId, VisitId),
        blueprint: Blueprint,
        order: &BuildOrder,
        now: Moment,
    ) {
        let whereabouts = self.whereabouts(id);
        let Some((room, _)) = whereabouts.filter(|(_, there)| *there == visit) else {
            return;
        };
        let mut spares = Vec::new();
        if let Some(guest) = self.guest_mut(id).filter(|_| order.takes_from_inventory) {
            let_rents_run(guest, now);
            let wanted: HashSet<&str> = blueprint.boxes.iter().map(|drawn| &*drawn.name).collect();
            let held = guest.furniture.look();
            let held = held.filter(|item| {
                let is_box = matches!(
                    item.definition.kind.nature,
                    Nature::Wired(Some(_)) | Nature::Chest(_)
                );
                is_box && wanted.contains(&*item.definition.name)
            });
            spares.extend(held.map(|item| (item.id, Arc::clone(&item.definition))));
            spares.sort_by_key(|(id, _): &Spare| *id);
        }
        let construction = Construction {
            blueprint,
            is_at_their_feet: order.is_at_their_feet,
            takes_from_inventory: order.takes_from_inventory,
            is_meant: order.is_meant,
            spares,
        };
        let command = WiredCommand::Plan(visit, Box::new(construction));
        self.tell_room(room, command.into());
    }

    /// A room has a blueprint built, and lacks this for it. The forms are worded first.
    pub(super) fn material_asked(
        &self,
        room: i32,
        visit: VisitId,
        construction: Box<Construction>,
        material: Material,
        now: Moment,
    ) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(word) = self.wordsmith(id, now).map(|wordsmith| wordsmith.hired()) else {
            return;
        };
        self.ask_then(
            asker(self, id),
            move |_| {
                let form = |&place: &usize| {
                    let mut form = construction.blueprint.boxes.get(place)?.form.clone()?;
                    word(&mut form);
                    Some((place, form))
                };
                let supplies = Supplies {
                    forms: material.forms.iter().filter_map(form).collect(),
                    ..Supplies::default()
                };
                Ok((construction, material, supplies))
            },
            move |hotel, worded, _| {
                // Nobody has asked the database anything.
                if let Ok((construction, material, supplies)) = worded {
                    hotel.look_around_for(room, visit, construction, (material, supplies));
                }
            },
        );
    }

    /// Looks up what the forms go by that the room does not know, if any of them does.
    fn look_around_for(
        &mut self,
        room: i32,
        visit: VisitId,
        construction: Box<Construction>,
        (material, mut supplies): (Material, Supplies),
    ) {
        let Some(open) = self.open.get(&room) else {
            return;
        };
        let owner = open.record.owner_id;
        let builder = self.visits.get(&visit).map(|visit| (visit.id, visit.user));
        let Some((id, user)) = builder else {
            return;
        };
        let Material {
            boxes,
            asks_around,
            asks_for_guilds,
            ..
        } = material;
        if !asks_around && !asks_for_guilds {
            self.hand_over_boxes(room, (id, visit), construction, &boxes, supplies);
            return;
        }
        let catalogue = Arc::clone(&self.catalogue);
        let now = Moment::now().seconds();
        self.ask_then(
            MOVABLES,
            move |store| {
                let mut found = (Vec::new(), Vec::new());
                if asks_around {
                    found.0 = commons::neighbours(store, &catalogue, (owner, room), now)?;
                }
                if asks_for_guilds {
                    let guilds = store.guilds_owned_by(user)?.into_iter();
                    let guilds = guilds.map(|guild| OwnGuild {
                        id: guild.id,
                        name: guild.name,
                    });
                    found.1 = guilds.collect();
                }
                Ok(found)
            },
            move |hotel, found, _| {
                // If nobody can say there are none, and what goes by them is refused.
                (supplies.neighbours, supplies.guilds) = found.unwrap_or_else(|error| {
                    tracing::error!(room, %error, "what boxes are to go by is not known");
                    Default::default()
                });
                hotel.hand_over_boxes(room, (id, visit), construction, &boxes, supplies);
            },
        );
    }

    /// Hands the room what is to come out of somebody's inventory, as far as it is still there, and whatever else it lacks.
    fn hand_over_boxes(
        &mut self,
        room: i32,
        (id, visit): (ConnectionId, VisitId),
        construction: Box<Construction>,
        boxes: &[ItemId],
        mut supplies: Supplies,
    ) {
        if self.whereabouts(id) != Some((room, visit)) {
            return;
        }
        if let Some(guest) = self.guest_mut(id) {
            let sent = boxes.iter().filter_map(|&item| {
                // It stays theirs until the room says that it has it.
                guest.furniture.send(item, visit)
            });
            supplies.boxes = sent.collect();
        }
        let command = WiredCommand::Build(visit, construction, Box::new(supplies));
        self.tell_room(room, command.into());
    }

    /// This has become of a blueprint, or would.
    pub(super) fn boxes_built(
        &self,
        visit: VisitId,
        construction: Box<Construction>,
        appraisal: Option<Box<Appraisal>>,
    ) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(appraisal) = appraisal else {
            self.refuse_to_build(id, Status::NotAllowed, construction.is_meant);
            return;
        };
        self.ask_then(
            asker(self, id),
            move |_| Ok(blueprint::report(&construction, &appraisal)),
            move |hotel, report, _| {
                if let Ok(report) = report {
                    hotel.tell(id, packet::report(&report));
                }
            },
        );
    }
}

/// The key by which somebody has their codes seen to, one after the other.
fn asker(hotel: &Hotel, id: ConnectionId) -> u64 {
    let user = hotel.guest(id).map(|guest| guest.account.id);
    key(user.unwrap_or_default())
}
