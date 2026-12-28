//! What people get further with by what they do, and what comes of it.
//!
//! The database counts, and pays: how far somebody is is only known for certain there, as what they did a moment ago may
//! still be on its way. What it says has come of it is told. See [`achievement`](crate::achievement).

use std::sync::Arc;
use std::time::{Duration, Instant};

use polaris_game::{Command, Step};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::account::packet::achievement_score;
use crate::achievement::{Achievement, Advance, Badge, Due, packet};
use crate::friend::packet as friend_packet;
use crate::furniture::packet::{BADGE, things_are_new};
use crate::shop::{NewBadge, notice};
use crate::store::StoreError;

/// How often it is counted how long people have been here.
const BETWEEN_COUNTS: Duration = Duration::from_secs(5 * 60);

/// How long somebody has been here in all, in minutes.
const TIME_HERE: &str = "AllTimeHotelPresence";

/// Somebody was to get further.
#[derive(Debug)]
pub struct Achieved {
    user: i32,
    achievement: Arc<Achievement>,
    came_to: Result<Option<Advance>, StoreError>,
}

/// When it is counted again how long people have been here.
pub(super) fn next_count(now: Instant) -> Instant {
    now.checked_add(BETWEEN_COUNTS).unwrap_or(now)
}

impl Hotel {
    /// Somebody has done something that counts. If they are not in the hotel it waits for them, and if the hotel does
    /// not count it nothing happens.
    pub(super) fn achieve(&mut self, user: i32, name: &str, step: Step) {
        let Some(achievement) = self.achievements.named(name).cloned() else {
            return;
        };
        let guest = self.guest_called(user);
        let Some(guest) = guest else {
            if user > 0 {
                self.desk
                    .note(key(user), "what somebody achieves later", move |store| {
                        store.put_by(user, &achievement, step)
                    });
            }
            return;
        };
        let known = guest.account.progress.with(name);
        let comes_to_nothing = match step {
            Step::By(by) => by <= 0,
            Step::UpTo(to) => to <= known,
        };
        if achievement.is_open() && !comes_to_nothing && !achievement.is_done(known) {
            self.count(user, achievement, Due::Now(step));
        }
    }

    /// Has the database count something for somebody who is here.
    fn count(&self, user: i32, achievement: Arc<Achievement>, due: Due) {
        let counted = Arc::clone(&achievement);
        self.desk.ask(
            key(user),
            move |store| store.achieve(user, &counted, due),
            move |came_to| {
                Message::Achieved(Box::new(Achieved {
                    user,
                    achievement,
                    came_to,
                }))
            },
        );
    }

    /// It has.
    pub(super) fn achieved(&mut self, achieved: Achieved) {
        let Achieved {
            user,
            achievement,
            came_to,
        } = achieved;
        let advance = match came_to {
            Ok(Some(advance)) => advance,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(user, name = achievement.name, %error, "not counted");
                return;
            }
        };
        // Whoever has gone meanwhile finds it when they come again.
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let progress = guest.account.progress.of.entry(achievement.name.clone());
        let progress = progress.or_insert(0);
        *progress = advance.progress.max(*progress);
        let progress = *progress;
        for (currency, _, line) in &advance.paid {
            guest.account.purse.settle(*currency, line);
        }
        for &(currency, amount, _) in &advance.paid {
            self.tell_balance(user, currency, amount);
        }
        if let Some((score, badge)) = &advance.honours {
            self.honour(id, &achievement, &advance, (*score, badge));
        }
        self.tell(id, packet::further(&achievement, progress));
    }

    /// Somebody has got to a level, and everybody sees it.
    fn honour(
        &mut self,
        id: ConnectionId,
        achievement: &Achievement,
        advance: &Advance,
        (score, badge): (i32, &Badge),
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.account.achievement_score = score;
        let user = guest.account.id;
        let stay = guest.stay().map(|stay| (stay.room, stay.visit));
        let new = NewBadge {
            id: badge.id,
            code: badge.code.clone(),
            owners: badge.owners,
        };
        let points = achievement_score(&guest.account);
        self.tell(id, notice::badge(&new));
        self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
        self.tell(id, points);
        for level in &advance.levels {
            self.tell(id, packet::reached(achievement, level, badge));
        }
        self.tell_friends_of_badge(id, &badge.code);
        if let Some((room, visit)) = stay {
            let wears = (!badge.worn.is_empty()).then(|| packet::worn(user, &badge.worn));
            let wears = wears.and_then(|packet| match packet {
                Ok(packet) => Some(packet),
                Err(error) => {
                    tracing::error!(%error, "a packet could not be written");
                    None
                }
            });
            self.tell_room(room, Command::Honour(visit, score, wears));
        }
    }

    /// Tells the friends of somebody who are here what they have achieved, unless they do not let it be known that they
    /// are here themselves.
    fn tell_friends_of_badge(&self, id: ConnectionId, badge: &str) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        if !self.house.friends.tells_achievements || account.preferences.privacy.hides_online {
            return;
        }
        let user = account.id;
        for friend in account.friends.friends.keys() {
            let Some(&at) = self.connections.get(friend) else {
                continue;
            };
            let hears = self.guest(at).is_some_and(|them| {
                let chat = &them.account.chat;
                them.account.friends.has(user)
                    && !chat.ignored.contains(&user)
                    && !chat.blocked.contains(&user)
            });
            if hears {
                self.tell(at, friend_packet::achieved(user, badge));
            }
        }
    }

    /// Tells somebody what there is to achieve, and how far they are.
    pub(super) fn list_achievements(&self, id: ConnectionId) {
        if let Some(guest) = self.guest(id) {
            self.tell(id, packet::all(&self.achievements, &guest.account.progress));
        }
    }

    /// Somebody has come in, which counts as well. What was done for them while they were away does so now.
    pub(super) fn count_arrival(&mut self, id: ConnectionId, now: Moment) {
        const MAY_TRADE: &str = "TraderPass";
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let account = &mut guest.account;
        let user = account.id;
        let days_in_a_row = account
            .progress
            .come_again(account.last_here, now.seconds());
        account.progress.days_in_a_row = days_in_a_row;
        let waiting = std::mem::take(&mut account.progress.waiting);
        let days_known = account.days(now.seconds());
        let is_new_to_trading = !account.progress.of.contains_key(MAY_TRADE);

        self.desk
            .note(key(user), "how often somebody comes", move |store| {
                store.keep_days(user, days_in_a_row)
            });
        self.achieve(user, "Login", Step::UpTo(days_in_a_row));
        self.achieve(user, "RegistrationDuration", Step::UpTo(days_known));
        if is_new_to_trading {
            self.achieve(user, MAY_TRADE, Step::By(1));
        }
        for number in waiting {
            let achievement = self.achievements.numbered(number);
            if let Some(achievement) = achievement.filter(|known| known.is_open()) {
                self.count(user, Arc::clone(achievement), Due::Waiting);
            }
        }
        self.count_time_of(id, now);
    }

    /// Counts how long everybody has been here, if that has not been done for a while.
    pub(super) fn count_time(&mut self, now: Moment) {
        if now.instant < self.counts_time_at {
            return;
        }
        self.counts_time_at = next_count(now.instant);
        for id in self.everybody() {
            self.count_time_of(id, now);
        }
    }

    fn count_time_of(&mut self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let here = now.seconds().saturating_sub(guest.came_at).max(0);
        let seconds = guest.account.progress.seconds_here.saturating_add(here);
        let minutes = i32::try_from(seconds.div_euclid(60)).unwrap_or(i32::MAX);
        self.achieve(guest.account.id, TIME_HERE, Step::UpTo(minutes));
    }
}
