//! What somebody becomes in the hotel by what they achieve, and what they get for it. See [`talent`](crate::talent).
//!
//! At which level somebody is stands in the database. The hotel asks it to put them at another only from the one it knows
//! of, so nobody gets the same reward twice.

use polaris_game::ItemId;
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment, achievements};
use crate::account::packet as account_packet;
use crate::club::{Bill, Club, Joining};
use crate::earnings::Category;
use crate::furniture::packet::{items_are_new, out_of_date};
use crate::lending::Allotment;
use crate::purse::Currency;
use crate::session::TalentRequest;
use crate::shop::notice;
use crate::store::StoreError;
use crate::talent::{Climb, Level, Rewards, Track, packet};

const SECONDS_IN_A_DAY: i32 = 86_400;

/// Somebody was to be rewarded for what they have become.
#[derive(Debug)]
pub struct Climbed {
    climb: Climb,
    levels: Vec<Level>,
    /// Whether their client waits to show the track.
    is_awaited: bool,
    came_to: Result<Option<Rewards>, StoreError>,
}

impl Hotel {
    /// A client asks something about talents.
    pub(super) fn see_to_talents(&mut self, id: ConnectionId, asked: &TalentRequest, now: Moment) {
        match asked {
            TalentRequest::Track(name) => {
                let track = Track::named(name).filter(|_| self.house.has_talents);
                if let Some(track) = track
                    && !self.climb(id, track, true, now)
                {
                    self.tell_track(id, track);
                }
            }
            TalentRequest::Standing(name) => {
                if let Some(track) = Track::named(name) {
                    self.tell_talent(id, track);
                }
            }
        }
    }

    /// Tells somebody whether their account is locked for safety.
    pub(super) fn tell_safety(&self, id: ConnectionId) {
        if let Some(guest) = self.guest(id) {
            let is_locked = guest.account.is_safety_locked;
            self.tell(id, account_packet::safety(is_locked));
        }
    }

    /// Tells somebody at which level of both tracks they are, if the hotel has them.
    pub(super) fn tell_talents(&self, id: ConnectionId) {
        if self.house.has_talents {
            for track in Track::ALL {
                self.tell_talent(id, track);
            }
        }
    }

    fn tell_talent(&self, id: ConnectionId, track: Track) {
        if let Some(guest) = self.guest(id) {
            let at = guest.account.talents.on(track);
            let highest = self.talents.highest(track);
            self.tell(id, packet::standing(track, at, highest));
        }
    }

    fn tell_track(&self, id: ConnectionId, track: Track) {
        if let Some(guest) = self.guest(id) {
            let account = &guest.account;
            let at = account.talents.on(track);
            self.tell(
                id,
                packet::track(&self.talents, track, at, &account.progress),
            );
        }
    }

    /// Looks whether somebody has got to another level of a track, and rewards them if they have.
    pub(super) fn look_at_talents(&self, id: ConnectionId, now: Moment) {
        if self.house.has_talents {
            for track in Track::ALL {
                self.climb(id, track, false, now);
            }
        }
    }

    /// Has somebody rewarded who has got to another level. Says whether they have.
    fn climb(&self, id: ConnectionId, track: Track, is_awaited: bool, now: Moment) -> bool {
        let Some(guest) = self.guest(id) else {
            return false;
        };
        let account = &guest.account;
        let from = account.talents.on(track);
        let levels = self.talents.earned(track, from, &account.progress);
        let levels: Vec<Level> = levels.into_iter().cloned().collect();
        let Some(to) = levels.last().map(|level| level.level) else {
            return false;
        };
        let days = levels.iter().map(|level| level.club_days);
        let days = days.fold(0, i32::saturating_add);
        let user = account.id;
        let joining = (days > 0).then(|| Joining {
            user,
            payer: user,
            club: Club::Habbo,
            bill: Bill {
                days,
                seconds: days.saturating_mul(SECONDS_IN_A_DAY),
                credits: 0,
                points: 0,
                currency: Currency::CREDITS,
            },
            is_spared: (true, true),
            limits: Some(self.limits_in_club(true)),
            allotment: Allotment::default(),
            counts_from: self.house.payday.counts_from(now.seconds()),
            now: now.seconds(),
        });
        let furniture = levels.iter().flat_map(|level| &level.furniture);
        let badges = levels.iter().flat_map(|level| &level.badges);
        let climb = Climb {
            user,
            track,
            from,
            to,
            lets_trade: levels.iter().any(Level::lets_trade),
            furniture: furniture.map(|(article, _)| *article).collect(),
            badges: badges.cloned().collect(),
            joining,
        };
        let asked = climb.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.climb(&asked),
            move |came_to| {
                Message::Achieved(Box::new(achievements::News::Climbed(Climbed {
                    climb,
                    levels,
                    is_awaited,
                    came_to,
                })))
            },
        );
        true
    }

    /// The database is done with it.
    pub(super) fn climbed(&mut self, climbed: Climbed, now: Moment) {
        let Climbed {
            climb,
            levels,
            is_awaited,
            came_to,
        } = climbed;
        let (user, track) = (climb.user, climb.track);
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        match came_to {
            Ok(Some(rewards)) => {
                self.reward(id, &climb, &levels, rewards, now);
                // They may have got further while the database was at it.
                self.climb(id, track, false, now);
            }
            Ok(None) => {}
            Err(error) => tracing::error!(user, ?track, %error, "somebody is not rewarded"),
        }
        if is_awaited {
            self.tell_track(id, track);
        }
    }

    fn reward(
        &mut self,
        id: ConnectionId,
        climb: &Climb,
        levels: &[Level],
        rewards: Rewards,
        now: Moment,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let before = guest.account.talents.highest();
        guest.account.talents.put(climb.track, climb.to);
        let step = (before, guest.account.talents.highest());
        let user = guest.account.id;
        guest.account.has_earned_trading |= climb.lets_trade;
        self.tell_of_step(user, Category::Levels, step);
        if let (Some(joining), Some(membership)) = (&climb.joining, rewards.club) {
            self.let_in(id, joining, membership, now);
        }
        let items = self.catalogue.items(rewards.furniture, now.seconds());
        self.studio.show(items.iter().map(|item| &item.definition));
        let new: Vec<ItemId> = items.iter().map(|item| item.id).collect();
        if let Some(guest) = self.guest_mut(id) {
            for item in items {
                guest.furniture.add(item);
            }
        }
        for item in &new {
            self.tell(id, items_are_new([*item].into_iter()));
        }
        if !new.is_empty() {
            self.tell(id, out_of_date());
        }
        for badge in &rewards.badges {
            self.tell(id, notice::badge(badge));
        }
        for level in levels {
            self.tell(id, packet::reached(climb.track, level));
        }
        self.tell_talent(id, climb.track);
        if climb.track == Track::Citizenship && climb.joining.is_some() {
            self.tell(id, packet::free_club());
        }
    }
}
