//! Boxes with a pet in them.

use std::hash::{BuildHasher, RandomState};

use polaris_game::furniture::{Item, ItemId};
use polaris_game::room::pet::Pet;
use polaris_game::room::pet::packet::{added, parcel_named};
use polaris_game::{Command, End, Naming, Unpacked, VisitId};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::pets::placing_licence;
use super::{Hotel, Message, Moment};
use crate::furniture::StoredItem;
use crate::pet::{Newborn, Unpacking};
use crate::shop::notice::{self, Setback};
use crate::store::StoreError;

/// A box has been opened, as far as the database is concerned.
#[derive(Debug)]
pub struct News {
    /// Whose it is.
    user: i32,
    /// The room it is in.
    room: i32,
    /// The box.
    item: ItemId,
    /// What was in it. `None` when it was not there any more.
    contents: Result<Option<(Pet, Option<StoredItem>)>, StoreError>,
}

impl Hotel {
    /// Somebody opens a box with a pet in it, and says what that is called.
    pub(super) fn name_parcel(&self, id: ConnectionId, item: ItemId, name: String) {
        let Some(guest) = self.guest(id).filter(|_| item.get() > 0) else {
            return;
        };
        let account = &guest.account;
        let censor = |name: &str| self.editor.censor_for(name, account);
        let verdict = self.house.pets.check_name(&name, censor);
        let fault = verdict.err();
        let fault = fault.map(|fault| (fault, self.name_remark(&name, verdict)));
        let naming = Box::new(Naming {
            name,
            fault,
            licence: placing_licence(&account.rank),
        });
        self.act(id, |visit| Command::UseUp(visit, item, End::Parcel(naming)));
    }

    /// Nothing is in the way of opening it.
    pub(super) fn open_parcel(&self, visit: VisitId, naming: Naming, held: &Item, now: Moment) {
        let Some(visit) = self.visits.get(&visit) else {
            return;
        };
        let (room, item, user) = (visit.room, held.id, held.owner.id);
        let luck = RandomState::new();
        let mut drawn = 0_i32;
        let mut below = |limit: i32| {
            drawn = drawn.saturating_add(1);
            let any = luck.hash_one(drawn);
            let any = any.checked_rem(u64::try_from(limit).unwrap_or(0));
            any.and_then(|any| i32::try_from(any).ok()).unwrap_or(0)
        };
        let parcel = held.definition.service.parcel.as_ref();
        let pet = parcel.and_then(|p| Newborn::of(p, &held.state, &self.fauna, &mut below));
        let Some((parcel, pet)) = parcel.zip(pet) else {
            self.stays_shut(user, room, item);
            return;
        };
        let nest = parcel.nest.as_deref();
        let nest = nest.and_then(|nest| self.catalogue.called(nest));
        let unpacking = Unpacking {
            item: item.get(),
            owner: user,
            name: naming.name,
            pet,
            nest: nest.map(|nest| nest.definition.id),
            now: now.seconds(),
        };
        let fauna = self.fauna.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.unpack(&unpacking, &fauna),
            move |contents| {
                Message::Unpacked(Box::new(News {
                    user,
                    room,
                    item,
                    contents,
                }))
            },
        );
    }

    /// It is not opened after all, and its owner is told so.
    fn stays_shut(&self, user: i32, room: i32, item: ItemId) {
        self.tell_room(room, Command::Spent(item, false));
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, notice::setback(Setback::Failure));
            self.tell(id, parcel_named(item, Ok(()), ""));
        }
    }

    /// It is written down.
    pub(super) fn parcel_opened(&mut self, news: News, now: Moment) {
        let News {
            user,
            room,
            item,
            contents,
        } = news;
        let (pet, nest) = match contents {
            Ok(Some(contents)) => contents,
            Ok(None) => return self.stays_shut(user, room, item),
            Err(error) => {
                tracing::error!(user, item = item.get(), %error, "a box stays shut");
                return self.stays_shut(user, room, item);
            }
        };
        let nest = self
            .catalogue
            .items(nest.into_iter().collect(), now.seconds());
        self.studio.show(nest.iter().map(|nest| &nest.definition));
        if self.open.contains_key(&room) {
            let nest = nest.into_iter().next();
            let unpacked = Box::new(Unpacked { pet, nest });
            self.tell_room(room, Command::Unpack(item, unpacked));
        } else {
            if let Some(session) = self.session_of(user) {
                session.send(added(&pet));
                if let Some(guest) = session.guest() {
                    guest.pets.add(pet);
                }
            }
            self.given_back(nest);
        }
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, parcel_named(item, Ok(()), ""));
        }
    }
}
