//! Letting spaces in rooms to people who want to build in them.

use polaris_game::{Command, Lease, Space, VisitId};

use super::buying::is_spared;
use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::account::Account;
use crate::furniture::letting::{Hindrance, Let, NOBODY, Tenancy, is_let, not_let, space};
use crate::purse::{Booking, Currency, packet};
use crate::store::StoreError;

/// How many seconds a day has.
const A_DAY: i64 = 86_400;

/// What the database has to say of a space.
#[derive(Debug)]
pub enum News {
    /// What whoever rents it is called, for whoever asked.
    Named(VisitId, Space, Result<Option<String>, StoreError>),
    /// Whether somebody rents it who wanted to, in this room.
    Let {
        /// Who asked.
        visit: VisitId,
        /// The room it is in.
        room: i32,
        /// What they asked for.
        tenancy: Box<Tenancy>,
        /// What came of it.
        outcome: Result<Let, StoreError>,
    },
}

/// Why somebody may not rent a space, if so.
fn hindrance(account: &Account, space: &Space, now: i64) -> Option<Hindrance> {
    let (rented, until) = account.space;
    if space.lease.holds(now) {
        Some(Hindrance::Taken)
    } else if until >= now && rented != space.item.get() {
        Some(Hindrance::HasAnother)
    } else if !account.is_in_club(now) {
        Some(Hindrance::NoMember)
    } else if !is_spared(account).0 && space.price > account.purse.amount(Currency::CREDITS) {
        Some(Hindrance::TooDear)
    } else {
        None
    }
}

impl Hotel {
    /// Somebody wants to know who rents a space.
    pub(super) fn space_asked(&self, visit: VisitId, space: Space, now: Moment) {
        let tenant = space.lease.tenant;
        if !space.lease.holds(now.seconds()) {
            return self.show_space(visit, &space, NOBODY, now);
        }
        let known = self.connections.get(&tenant);
        if let Some(guest) = known.and_then(|&id| self.guest(id)) {
            return self.show_space(visit, &space, &guest.account.name, now);
        }
        self.desk.ask(
            MOVABLES,
            move |store| store.name_of(tenant),
            move |name| Message::Letting(News::Named(visit, space, name)),
        );
    }

    fn show_space(&self, visit: VisitId, about: &Space, tenant: &str, now: Moment) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        if let Some(guest) = self.guest(id) {
            let now = now.seconds();
            let why = hindrance(&guest.account, about, now);
            self.tell(id, space(about, tenant, why, now));
        }
    }

    /// Somebody wants to rent a space.
    pub(super) fn space_wanted(&self, visit: VisitId, room: i32, space: Space, now: Moment) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let now = now.seconds();
        if let Some(why) = hindrance(account, &space, now) {
            return self.tell(id, not_let(why));
        }
        let (user, item) = (account.id, space.item.get());
        let until = now.saturating_add(i64::from(self.house.rent_days).saturating_mul(A_DAY));
        let lease = Lease {
            tenant: user,
            until: i32::try_from(until).unwrap_or(i32::MAX),
        };
        let is_free = is_spared(account).0 || space.price <= 0;
        let tenancy = Tenancy {
            item,
            lease,
            booking: (!is_free).then(|| Booking::for_space(user, item, space.price)),
            now,
        };
        let asked = tenancy.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.let_space(&asked),
            move |outcome| {
                Message::Letting(News::Let {
                    visit,
                    room,
                    tenancy: Box::new(tenancy),
                    outcome,
                })
            },
        );
    }

    /// The database is done with a space.
    pub(super) fn letting_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Named(visit, space, name) => {
                let name = name.unwrap_or_else(|error| {
                    tracing::error!(%error, "it is not known who rents a space");
                    None
                });
                self.show_space(visit, &space, name.as_deref().unwrap_or(NOBODY), now);
            }
            News::Let {
                visit,
                room,
                tenancy,
                outcome,
            } => self.space_let(visit, room, &tenancy, outcome, now),
        }
    }

    fn space_let(
        &mut self,
        visit: VisitId,
        room: i32,
        tenancy: &Tenancy,
        outcome: Result<Let, StoreError>,
        now: Moment,
    ) {
        let lease = tenancy.lease;
        let paid = match outcome {
            Ok(paid) => paid,
            Err(error) => {
                tracing::error!(user = lease.tenant, item = tenancy.item, %error, "a space is not let");
                Err(Hindrance::TooDear)
            }
        };
        let id = self.visits.get(&visit).map(|visit| visit.id);
        let paid = match paid {
            Ok(paid) => paid,
            Err(why) => {
                if let Some(id) = id {
                    self.tell(id, not_let(why));
                }
                return;
            }
        };
        if let Some(guest) = self.guest_called(lease.tenant) {
            guest.account.space = (tenancy.item, i64::from(lease.until));
            if let Some(line) = &paid {
                guest.account.purse.settle(Currency::CREDITS, line);
            }
        }
        if let Some(&id) = self.connections.get(&lease.tenant)
            && let Some(guest) = self.guest(id).filter(|_| paid.is_some())
        {
            self.tell(id, packet::credits(&guest.account.purse));
        }
        let item = polaris_game::ItemId::new(tenancy.item);
        self.tell_room(room, Command::LetSpace(item, lease));
        if let Some(id) = id {
            let left = i64::from(lease.until).saturating_sub(now.seconds()).max(0);
            self.tell(id, is_let(i32::try_from(left).unwrap_or(i32::MAX)));
        }
    }

    /// Somebody does not rent a space any more.
    pub(super) fn vacated(&mut self, item: polaris_game::ItemId, tenant: i32) {
        if let Some(guest) = self.guest_called(tenant)
            && guest.account.space.0 == item.get()
        {
            guest.account.space = (0, 0);
        }
        self.desk.note(MOVABLES, "who rents a space", move |store| {
            store.vacate(item.get(), tenant)
        });
    }
}
