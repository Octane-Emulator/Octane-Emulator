//! Floor plans that people draw for their rooms.

use polaris_game::{Command, Hindrance, Layout, Redrawing, VisitId};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::command::packet::alert;
use crate::room::drawing::{self, Flaw};
use crate::room::packet;
use crate::session::DrawingRequest;
use crate::store::StoreError;

/// Whoever holds this draws floor plans.
const DRAWS: &str = "acc_floorplan_editor";
/// Whoever holds this does as they like in every room.
const OWNS_ALL: &str = "acc_anyroomowner";
/// For how many seconds somebody has to wait before they draw another.
const RESTS: i64 = 3;

impl Hotel {
    /// Somebody wants something with the floor plan of the room they are in.
    pub(super) fn draw(&mut self, id: ConnectionId, request: DrawingRequest, now: Moment) {
        match request {
            DrawingRequest::Save(drawn) => self.save_plan(id, *drawn, now),
            DrawingRequest::Squares => self.act(id, Command::ShowSquaresTaken),
            DrawingRequest::Door => self.show_door(id),
        }
    }

    fn show_door(&self, id: ConnectionId) {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        let Some(open) = stay.and_then(|stay| self.open.get(&stay.room)) else {
            return;
        };
        let room = &open.record;
        let model = &room.model;
        // Where it is after all when the plan has it outside.
        let door = Layout::parse(
            &model.squares,
            model.door_x,
            model.door_y,
            model.door_direction,
        )
        .map_or((model.door_x, model.door_y), |layout| {
            let door = layout.door();
            (door.x.into(), door.y.into())
        });
        self.tell(id, drawing::door(door, model.door_direction));
        self.tell(id, drawing::thickness(room));
        self.tell(id, packet::thickness(room));
    }

    /// Somebody has drawn a plan for the room they are in.
    fn save_plan(&mut self, id: ConnectionId, drawn: Redrawing, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let rank = &guest.account.rank;
        if !rank.holds(DRAWS) {
            return self.tell(id, alert(&self.texts.say("floorplan.permission", "")));
        }
        let open = guest.stay().and_then(|stay| self.open.get(&stay.room));
        let is_theirs = open.is_some_and(|open| open.record.owner_id == guest.account.id);
        if open.is_none() || !(is_theirs || rank.holds(OWNS_ALL)) {
            return;
        }
        if guest.drew_at.is_some_and(|at| now.seconds() - at < RESTS) {
            let wait = "Please wait a few seconds before saving again.";
            return self.tell(id, drawing::refused(wait));
        }
        match drawing::check(drawn, self.house.drawing) {
            Ok(drawn) => self.act(id, |visit| Command::Redraw(visit, Box::new(drawn))),
            Err(Flaw::Wrong(why)) => self.tell(id, drawing::refused(&why)),
            Err(Flaw::Unreadable) => {
                tracing::warn!(
                    user = guest.account.id,
                    "sends no floor plan that can be read"
                );
            }
        }
    }

    /// Something is in the way of a plan.
    pub(super) fn hindered(&self, visit: VisitId, why: Hindrance) {
        if let Some(visit) = self.visits.get(&visit) {
            self.tell(visit.id, drawing::refused(&drawing::hindrance(why)));
        }
    }

    /// A room is to have a new plan, and nothing is in its way any more. It is opened anew once that is written down.
    pub(super) fn redrawn(&mut self, room: i32, visit: VisitId, drawn: Box<Redrawing>) {
        let id = self.visits.get(&visit).map(|visit| visit.id);
        self.ask_then(
            key(room),
            move |store| store.redraw(room, &drawn),
            move |hotel, written, now| hotel.plan_written(room, id, written, now),
        );
    }

    fn plan_written(
        &mut self,
        room: i32,
        by: Option<ConnectionId>,
        written: Result<(), StoreError>,
        now: Moment,
    ) {
        if let Err(error) = written {
            tracing::error!(room, %error, "its floor plan could not be written down");
            if let Some(by) = by {
                self.tell(by, alert("Error"));
            }
            return;
        }
        if let Some(guest) = by.and_then(|by| self.guest_mut(by)) {
            guest.drew_at = Some(now.seconds());
        }
        self.close_room(room, true);
    }
}
