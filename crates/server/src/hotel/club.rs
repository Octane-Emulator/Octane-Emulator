//! The club: who is in it, and paying for it.

use std::time::{Duration, Instant};

use octane_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::account::packet as account_packet;
use crate::club::packet::{self, Occasion};
use crate::club::{Club, Joined, Joining, Limits, Plan, Sort, window};
use crate::furniture::packet::out_of_date;
use crate::lending::Allotment;
use crate::purse::Currency;
use crate::session::ClubRequest;
use crate::shop::notice::{self, Setback};
use crate::store::StoreError;

/// Something has become of somebody's membership of a club.
#[derive(Debug)]
pub struct News {
    pub(super) joining: Joining,
    pub(super) joined: Result<Joined, StoreError>,
}

impl Hotel {
    /// Somebody wants something of the club.
    pub(super) fn see_to_club(&mut self, id: ConnectionId, request: &ClubRequest, now: Moment) {
        match request {
            ClubRequest::Standing(club) => self.tell_standing(id, club, Occasion::Any, now),
            ClubRequest::Plans(window) => {
                let Some(guest) = self.guest(id) else { return };
                let (plans, care) = (&self.shop.plans, &self.house.club);
                let plans = packet::plans(plans, *window, &guest.account, care, now.seconds());
                self.tell(id, plans);
            }
            ClubRequest::Deal => {
                if self.has_deal(id, now) {
                    self.tell_extension(id, self.shop.plans.deal(), now);
                }
            }
            ClubRequest::Stay => {
                let mut care = self.house.club;
                if !self.has_deal(id, now) {
                    // They would be refused it.
                    care.deals_within = None;
                }
                let extension = self.shop.plans.extension(&care);
                self.tell_extension(id, extension, now);
            }
            ClubRequest::Gifts => self.tell_gifts(id, now),
            ClubRequest::Choose(name) => self.choose_gift(id, name, now),
            ClubRequest::Centre => self.look_at_centre(id, now),
            ClubRequest::TakeDeal(plan) => self.take_deal(id, *plan, now),
        }
    }

    /// Whether somebody's time in the club is nearly over and there is something cheaper for them.
    fn has_deal(&self, id: ConnectionId, now: Moment) -> bool {
        self.guest(id).is_some_and(|guest| {
            let care = &self.house.club;
            care.has_deal_for(&guest.account.club, now.seconds())
        })
    }

    fn tell_extension(
        &self,
        id: ConnectionId,
        extension: Option<crate::club::Extension<'_>>,
        now: Moment,
    ) {
        if let Some((extension, guest)) = extension.zip(self.guest(id)) {
            let packet = packet::extension(extension, &guest.account.club, now.seconds());
            self.tell(id, packet);
        }
    }

    /// Tells somebody how they stand with a club.
    pub(super) fn tell_standing(
        &mut self,
        id: ConnectionId,
        club: &str,
        occasion: Occasion,
        now: Moment,
    ) {
        let now = now.seconds();
        let care = self.house.club;
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let told = std::mem::replace(&mut guest.club_told_at, now);
        let packet = packet::standing(&guest.account, club, occasion, &care, (told, now));
        self.tell(id, packet);
    }

    /// The same for the club, with what they may do from now on.
    pub(super) fn tell_changed(&mut self, id: ConnectionId, now: Moment) {
        self.tell_standing(id, Club::Habbo.name(), Occasion::Any, now);
        if let Some(guest) = self.guest(id) {
            self.tell(
                id,
                account_packet::permissions(&guest.account, now.seconds()),
            );
        }
    }

    /// Somebody takes what they were offered to stay in the club.
    fn take_deal(&mut self, id: ConnectionId, plan: i32, now: Moment) {
        let plans = &self.shop.plans;
        let plan = plans.get(plan).filter(|plan| {
            if plan.is_a_deal {
                self.has_deal(id, now) && plans.as_long_as(plan).is_some()
            } else {
                matches!(plan.sort, Sort::Club | Sort::Vip)
            }
        });
        let Some(plan) = plan.cloned() else {
            return self.tell(id, notice::setback(Setback::Forbidden));
        };
        if plan.times(1).is_none() {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        // Whatever sort of offer it is, the club is what they get.
        self.join(id, &plan, Club::Habbo, 1, now);
    }

    /// Somebody buys what is offered on a page of the shop for a club.
    pub(super) fn buy_plan(
        &mut self,
        id: ConnectionId,
        (window, plan): (i32, i32),
        amount: i32,
        now: Moment,
    ) {
        if self.guest(id).is_none_or(|guest| guest.is_buying) {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        let plan = self.shop.plans.get(plan);
        let Some(plan) = plan.filter(|plan| plan.is_sold_in(window, &self.house.club)) else {
            return self.tell(id, notice::setback(Setback::Failure));
        };
        let is_for_builders = window == window::BUILDERS || window == window::MORE_FURNITURE;
        let club = if is_for_builders {
            Club::Builders
        } else {
            Club::Habbo
        };
        let plan = plan.clone();
        self.join(id, &plan, club, amount, now);
    }

    /// Has the database put somebody in a club for so many times an offer.
    fn join(&mut self, id: ConnectionId, plan: &Plan, club: Club, amount: i32, now: Moment) {
        let limits = self.limits_in_club(true);
        let counts_from = self.house.payday.counts_from(now.seconds());
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let is_buying = guest.is_buying;
        let bill = plan.times(amount).filter(|bill| bill.days > 0);
        let Some(bill) = bill else {
            return self.tell(id, notice::setback(Setback::Forbidden));
        };
        let account = &guest.account;
        let lacks = (
            bill.credits > account.purse.amount(Currency::CREDITS),
            bill.points > account.purse.amount(bill.currency),
        );
        if lacks.0 || lacks.1 {
            let packet = notice::too_poor(lacks.0, lacks.1, bill.currency.get());
            return self.tell(id, packet);
        }
        if is_buying {
            return self.tell(id, notice::setback(Setback::Failure));
        }
        let allotment = match (club, plan.sort) {
            (Club::Habbo, _) => Allotment::default(),
            (Club::Builders, Sort::MoreFurniture) => Allotment {
                longest: 0,
                bonus: bill.days,
            },
            (Club::Builders, _) => Allotment::for_days(plan.days),
        };
        let joining = Joining {
            user: account.id,
            payer: account.id,
            club,
            bill,
            is_spared: super::buying::is_spared(account),
            limits: Some(limits),
            allotment,
            counts_from,
            now: now.seconds(),
        };
        guest.is_buying = true;
        self.desk.ask(
            MOVABLES,
            move |store| store.join_club(&joining),
            move |joined| Message::Club(Box::new(News { joining, joined })),
        );
    }

    /// How many friends and rooms anybody has in the club, or out of it.
    pub(super) const fn limits_in_club(&self, is_in: bool) -> Limits {
        let (friends, rooms) = (&self.house.friends, &self.house.estate);
        if is_in {
            Limits {
                friends: friends.most_in_club,
                rooms: rooms.rooms_in_club,
            }
        } else {
            Limits {
                friends: friends.most,
                rooms: rooms.rooms,
            }
        }
    }

    /// The database is done with somebody who pays for the club.
    pub(super) fn club_moved(&mut self, news: News, now: Moment) {
        let News { joining, joined } = news;
        if let Some(guest) = self.guest_called(joining.payer) {
            guest.is_buying = false;
        }
        if joining.payer != joining.user {
            return self.plan_given(&joining, joined, now);
        }
        let Some(&id) = self.connections.get(&joining.user) else {
            return;
        };
        let (membership, is_new, paid) = match joined {
            Ok(Joined::Done {
                membership,
                is_new,
                paid,
            }) => (membership, is_new, paid),
            // They had enough when they asked for it.
            Ok(Joined::TooPoor) => return self.tell(id, notice::setback(Setback::Forbidden)),
            Err(error) => {
                tracing::error!(user = joining.user, %error, "somebody is not in the club");
                return self.tell(id, notice::setback(Setback::Failure));
            }
        };
        self.settle_price(id, paid);
        if joining.club == Club::Builders {
            if let Some(guest) = self.guest_mut(id) {
                let allotment = &mut guest.account.allotment;
                *allotment = allotment.and(joining.allotment);
            }
            return if joining.bill.seconds == 0 {
                self.widened(id, now);
            } else {
                self.let_in_builder(id, (membership, is_new), true, now);
            };
        }
        self.let_in(id, &joining, (membership, is_new), now);
        self.tell_standing(id, Club::Habbo.name(), Occasion::Purchase, now);
        self.tell(id, notice::done());
        self.tell(id, out_of_date());
    }

    /// Somebody has paid this much of each currency.
    pub(super) fn settle_price(
        &mut self,
        id: ConnectionId,
        paid: Vec<(Currency, i32, crate::purse::Booked)>,
    ) {
        if let Some(guest) = self.guest_mut(id) {
            for (currency, _, line) in &paid {
                guest.account.purse.settle(*currency, line);
            }
        }
        for (currency, amount, _) in paid {
            self.tell_price(id, currency, amount);
        }
    }

    /// Somebody is in the club from now on, or for longer, and may not have been before.
    pub(super) fn let_in(
        &mut self,
        id: ConnectionId,
        joining: &Joining,
        (membership, is_new): (crate::club::Membership, bool),
        now: Moment,
    ) {
        if joining.club == Club::Builders {
            return self.let_in_builder(id, (membership, is_new), false, now);
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.account.club = membership;
        if let Some(limits) = joining.limits.filter(|_| is_new) {
            guest.account.friends.most = limits.friends;
        }
        if is_new {
            self.tell_gifts_wait(id, now);
        }
        self.hand_keys(id, now);
        self.tell_changed(id, now);
        if is_new {
            self.count_months(id, now);
        }
    }

    /// When it is next looked who is out of the club.
    pub(super) fn looks_at_clubs(&self, now: Instant) -> Option<Instant> {
        let every = self.house.club.looks_every?;
        now.checked_add(Duration::from_secs(every.max(1)))
    }

    /// Sees to those whose time in the club is over, when it is time for that.
    pub(super) fn close_clubs(&mut self, now: Moment) {
        if self.clubs_at.is_none_or(|at| now.instant < at) {
            return;
        }
        self.clubs_at = self.looks_at_clubs(now.instant);
        let seconds = now.seconds();
        let out: Vec<ConnectionId> = self
            .connections
            .values()
            .copied()
            .filter(|&id| {
                self.guest(id).is_some_and(|guest| {
                    let club = &guest.account.club;
                    club.is_open && club.until < seconds
                })
            })
            .collect();
        let limits = self.limits_in_club(false);
        for id in out {
            let Some(guest) = self.guest_mut(id) else {
                continue;
            };
            guest.account.club.is_open = false;
            guest.account.friends.most = limits.friends;
            let user = guest.account.id;
            self.desk
                .note(MOVABLES, "who is out of the club", move |store| {
                    store.leave_club(user, limits, seconds)
                });
            self.undress_of_club(id, now);
            self.hand_keys(id, now);
            self.tell_changed(id, now);
        }
        self.close_builders_club(now);
        self.hold_payday(now);
    }
}
