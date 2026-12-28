//! What people may do whatever their rank says, as long as that lasts.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::moderation::WATCH;
use super::{Hotel, Moment};
use crate::account::{Rank, packet};
use crate::permission::Own;
use crate::session::Guest;

/// How often is looked whether a website has changed any of it.
const BETWEEN_LOOKS: Duration = Duration::from_secs(5 * 60);

/// When something is to be done about it.
#[derive(Debug)]
pub(super) struct Owning {
    /// When the first of it is over.
    ends_at: Option<Instant>,
    /// When it is read again.
    looks_at: Instant,
}

impl Owning {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            ends_at: None,
            looks_at: now.checked_add(BETWEEN_LOOKS).unwrap_or(now),
        }
    }

    /// When the hotel is to look at it again.
    pub(super) fn wakes_at(&self) -> impl Iterator<Item = Instant> {
        [self.looks_at].into_iter().chain(self.ends_at)
    }
}

impl Guest {
    /// Has them hold what a rank does, and what they have of their own over that.
    pub(super) fn hold(&mut self, rank: &Rank) {
        self.closet.give_rank(rank.effect);
        self.account.rank = rank.with(&self.account.own);
    }
}

impl Hotel {
    /// Sees to it that what somebody has of their own ends when it is over.
    pub(super) fn await_ends(&mut self, own: &[Own], now: Moment) {
        let ends = own.iter().map(|own| own.until).filter(|&until| until > 0);
        let left = ends.map(|until| until.saturating_sub(now.seconds())).min();
        let left = left.and_then(|left| u64::try_from(left).ok());
        let at = left.and_then(|left| now.instant.checked_add(Duration::from_secs(left)));
        self.owning.ends_at = self.owning.ends_at.into_iter().chain(at).min();
    }

    /// Somebody has this of their own from now on. If they are in the hotel they are told.
    pub(super) fn come_to_own(&mut self, user: i32, own: Vec<Own>, now: Moment) {
        let Some(id) = self.here(user) else {
            return;
        };
        self.await_ends(&own, now);
        let rank = self.guest(id).map(|guest| guest.account.rank.id);
        let Some(rank) = rank.and_then(|rank| self.ranks.find(rank)).cloned() else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.account.own = own;
        guest.hold(&rank);
        if let Some(account) = self.guest(id).map(|guest| &guest.account) {
            self.tell(id, packet::permissions(account, now.seconds()));
            self.tell(id, packet::perks(account, &self.house));
        }
        self.refresh_rights(id, now);
    }

    /// Ends what is over, and looks whether anything was changed by others, when it is time for that.
    pub(super) fn tend_permissions(&mut self, now: Moment) {
        let seconds = now.seconds();
        if self.owning.ends_at.is_some_and(|at| at <= now.instant) {
            self.owning.ends_at = None;
            let people: Vec<(i32, Vec<Own>)> = self
                .connections
                .values()
                .filter_map(|&id| self.guest(id))
                .filter(|guest| !guest.account.own.is_empty())
                .map(|guest| (guest.account.id, guest.account.own.clone()))
                .collect();
            for (user, mut own) in people {
                let before = own.len();
                own.retain(|own| own.counts(seconds));
                if own.len() < before {
                    self.come_to_own(user, own, now);
                } else {
                    self.await_ends(&own, now);
                }
            }
        }
        if self.owning.looks_at > now.instant {
            return;
        }
        self.owning.looks_at = now
            .instant
            .checked_add(BETWEEN_LOOKS)
            .unwrap_or(now.instant);
        let users: Vec<i32> = self.connections.keys().copied().collect();
        let asked = users.clone();
        self.ask_then(
            WATCH,
            move |store| store.own_permissions(&asked, seconds),
            move |hotel, found, now| match found {
                Ok(found) => hotel.compare_own(&users, found, now),
                Err(error) => {
                    tracing::error!(%error, "what people may do of their own stays as it was");
                }
            },
        );
    }

    fn compare_own(&mut self, users: &[i32], found: Vec<(i32, Own)>, now: Moment) {
        let mut all: HashMap<i32, Vec<Own>> = HashMap::new();
        for (user, own) in found {
            all.entry(user).or_default().push(own);
        }
        for &user in users {
            let own = all.remove(&user).unwrap_or_default();
            let guest = self.here(user).and_then(|id| self.guest(id));
            if guest.is_some_and(|guest| guest.account.own != own) {
                self.come_to_own(user, own, now);
            }
        }
    }
}
