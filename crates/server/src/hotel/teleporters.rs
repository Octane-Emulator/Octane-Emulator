//! Teleporters, as far as they lead from one room to another.
//!
//! A room knows of a teleporter which other it leads to, and not where that is. It asks when somebody is in one, and
//! says so when they set off. Of a hopper it asks each time, for that leads to any other of its kind.

use std::sync::Arc;

use polaris_game::{Command, Gear, ItemId, Lead, VisitId};

use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::rooms::{INVITED_FOR, Lookup};
use super::{Hotel, Message, Moment};
use crate::effect::packet;
use crate::room::{Access, RoomRecord, Standing, door};
use crate::session::{Bound, Invitation, Place};
use crate::store::{Store, StoreError};

/// The teleporter another leads to, and its room, with what somebody is to that.
#[derive(Debug)]
pub struct Way {
    /// The teleporter.
    pub to: ItemId,
    /// The room it is in.
    pub room: Box<RoomRecord>,
    /// What they are to it.
    pub standing: Standing,
    /// Whether it is by a hopper, which takes nobody into a room that is locked to them.
    pub is_by_hopper: bool,
}

impl Hotel {
    /// Somebody is in a teleporter, and it is not known where it leads.
    pub(super) fn boarded(&self, visit: VisitId, item: ItemId, now: Moment) {
        let Some(user) = self.visits.get(&visit).map(|visit| visit.user) else {
            return;
        };
        self.find_way(visit, user, false, now, move |store| store.leads_to(item));
    }

    /// Somebody is in a hopper, and it is to be picked where it leads.
    pub(super) fn hopped(&self, visit: VisitId, item: ItemId, kind: i32, now: Moment) {
        let Some(user) = self.visits.get(&visit).map(|visit| visit.user) else {
            return;
        };
        self.find_way(visit, user, true, now, move |store| {
            store.another_hopper(item, kind)
        });
    }

    fn find_way(
        &self,
        visit: VisitId,
        user: i32,
        is_by_hopper: bool,
        now: Moment,
        leads_to: impl Fn(&dyn Store) -> Result<Option<(i32, ItemId)>, StoreError> + Send + 'static,
    ) {
        self.desk.ask(
            MOVABLES,
            move |store| {
                let Some((room, to)) = leads_to(store)? else {
                    return Ok(None);
                };
                let found = store.room(room, user, now.seconds())?;
                Ok(found.map(|(room, standing)| Way {
                    to,
                    room: Box::new(room),
                    standing,
                    is_by_hopper,
                }))
            },
            move |to| Message::TeleporterLeads { visit, to },
        );
    }

    /// It is known where a teleporter leads that somebody is in.
    pub(super) fn teleporter_leads(
        &mut self,
        visit: VisitId,
        to: Result<Option<Way>, StoreError>,
        now: Moment,
    ) {
        let to = to.unwrap_or_else(|error| {
            tracing::error!(%error, "it is not known where a teleporter leads");
            None
        });
        let Some((id, from)) = self.visits.get(&visit).map(|visit| (visit.id, visit.room)) else {
            return;
        };
        let teleporters_pass_locks = self.house.teleporters_pass_locks;
        let lead = match to {
            Some(way) if way.room.id == from => Lead::Here(way.to),
            Some(way) if self.lets_in(id, (&way.room, way.standing), way.is_by_hopper, now) => {
                let bound = Bound {
                    visit,
                    room: way.room.id,
                    to: way.to,
                    passes_locks: way.is_by_hopper || teleporters_pass_locks,
                };
                if let Some(guest) = self.guest_mut(id) {
                    guest.bound_for = Some(bound);
                }
                Lead::Away
            }
            Some(_) => Lead::Barred,
            None => Lead::Nowhere,
        };
        self.tell_room(from, Command::Lead(visit, lead));
    }

    /// Whether somebody may go to a room by a teleporter. Whether it is locked is seen at its door, unless they
    /// come by a hopper.
    fn lets_in(
        &self,
        id: ConnectionId,
        (to, mut standing): (&RoomRecord, Standing),
        is_by_hopper: bool,
        now: Moment,
    ) -> bool {
        let Some(guest) = self.guest(id) else {
            return false;
        };
        let room = to.id;
        let (mut max_users, mut access) = (to.max_users, to.access);
        if let Some(open) = self.open.get(&room) {
            open.amend(guest.account.id, &mut standing, now.seconds());
            (max_users, access) = (open.record.max_users, open.record.access);
        }
        let rank = &guest.account.rank;
        let has_place = self.crowd(room) < max_users || door::squeezes_in(rank, standing);
        let is_open = !is_by_hopper || access == Access::Open || door::has_key(rank, standing);
        !self.deleted.contains(&room) && !door::is_barred(rank, standing) && has_place && is_open
    }

    /// Somebody has come to a way out that leads to a room.
    pub(super) fn way_out(&self, visit: VisitId, room: i32, now: Moment) {
        let Some(user) = self.visits.get(&visit).map(|visit| visit.user) else {
            return;
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.room(room, user, now.seconds()),
            move |to| Message::LeadsOut {
                visit,
                to: to.map(|to| to.map(Box::new)),
            },
        );
    }

    /// It is known where a way out leads. Their client asks for the room by itself.
    pub(super) fn leads_out(
        &self,
        visit: VisitId,
        to: Result<Option<Box<(RoomRecord, Standing)>>, StoreError>,
        now: Moment,
    ) {
        let to = to.unwrap_or_else(|error| {
            tracing::error!(%error, "it is not known where a way out leads");
            None
        });
        let id = self.visits.get(&visit).map(|visit| visit.id);
        let Some((id, to)) = id.zip(to) else {
            return;
        };
        let (room, standing) = *to;
        if self.lets_in(id, (&room, standing), false, now) {
            self.tell(id, packet::follow(&format!("navigator/goto/{}", room.id)));
        }
    }

    /// What is settled about single sorts of furniture.
    pub(super) fn gear(&self) -> Arc<Gear> {
        Arc::new(Gear {
            traps: self.house.traps.clone(),
            turns_freely: self.house.turns_freely.clone(),
            reserved: self.ranks.reserved_effects(),
            echoes: self.echoes(),
            feats: self.house.feats.clone(),
            stage: self.house.respect.stage.clone(),
        })
    }

    /// Somebody sets off for another room by a teleporter.
    pub(super) fn departed(&mut self, visit: VisitId, now: Moment) {
        let Some((id, from)) = self.visits.get(&visit).map(|visit| (visit.id, visit.room)) else {
            return;
        };
        let bound = self.guest_mut(id).and_then(|guest| guest.bound_for.take());
        let Some(bound) = bound.filter(|bound| bound.visit == visit) else {
            self.tell_room(from, Command::Lead(visit, Lead::Nowhere));
            return;
        };
        self.step_out(id);
        self.next_lookup = self.next_lookup.wrapping_add(1);
        let number = self.next_lookup;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.place = Place::OnTheWay { lookup: number };
        guest.comes_by = Some((bound.room, bound.to));
        guest.invitation = bound
            .passes_locks
            .then(|| now.instant.checked_add(INVITED_FOR))
            .flatten()
            .map(|until| Invitation {
                room: bound.room,
                until,
                is_by_bell: false,
            });
        let lookup = Lookup::Visit {
            number,
            password: String::new(),
        };
        self.look_up(id, bound.room, lookup, now);
    }

    /// Somebody has two teleporters of theirs lead to each other.
    pub(super) fn relink(&self, visit: VisitId, one: ItemId, other: ItemId) {
        self.desk.ask(
            MOVABLES,
            move |store| store.relink(one, other),
            move |left| Message::TeleportersLinked {
                visit,
                pair: (one, other),
                left,
            },
        );
    }

    /// Two teleporters lead to each other from now on, and those that led to them nowhere.
    pub(super) fn teleporters_linked(
        &mut self,
        visit: VisitId,
        (one, other): (ItemId, ItemId),
        left: Result<Vec<ItemId>, StoreError>,
    ) {
        let asker = self.visits.get(&visit).map(|visit| (visit.id, visit.room));
        let left = match left {
            Ok(left) => left,
            Err(error) => {
                tracing::error!(%error, "two teleporters could not be linked");
                if let Some((id, _)) = asker {
                    self.tell(id, polaris_game::furniture::packet::relinked(false));
                }
                return;
            }
        };
        if !left.is_empty() {
            let rooms: Vec<i32> = self.open.keys().copied().collect();
            for room in rooms {
                self.tell_room(room, Command::Unlink(left.clone()));
            }
        }
        for (item, to) in left
            .iter()
            .map(|&item| (item, None))
            .chain([(one, Some(other)), (other, Some(one))])
        {
            for session in self.sessions.values_mut() {
                if let Some(guest) = session.guest()
                    && let Some(item) = guest.furniture.find(item)
                {
                    item.leads_to = to;
                }
            }
        }
        if let Some((_, room)) = asker {
            self.tell_room(room, Command::Link(visit, one, other));
        }
    }
}
