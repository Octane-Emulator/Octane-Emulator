//! What people get further with by what they do, and what comes of it.
//!
//! The database counts, and pays: how far somebody is is only known for certain there, as what they did a moment ago may
//! still be on its way. What it says has come of it is told. See [`achievement`](crate::achievement).

use std::sync::Arc;
use std::time::{Duration, Instant};

use octane_game::{Command, Feat, Step};
use octane_net::ConnectionId;
use octane_protocol::{Packet, WriteError};

use super::entrance::key;
use super::talents::Climbed;
use super::{Hotel, Message, Moment, promises, quests, tasks, tracks};
use crate::account::packet::achievement_score;
use crate::achievement::{Achievement, Advance, Badge, Due, packet};
use crate::badge;
use crate::earnings::Category;
use crate::friend::packet as friend_packet;
use crate::furniture::packet::{BADGE, things_are_new};
use crate::shop::NewBadge;
use crate::store::StoreError;

/// How often it is counted how long people have been here.
const BETWEEN_COUNTS: Duration = Duration::from_secs(5 * 60);

const A_MINUTE: i32 = 60;

/// How long somebody has been here in all, in minutes.
const TIME_HERE: &str = "AllTimeHotelPresence";

/// Something is known of what somebody achieves.
#[derive(Debug)]
pub enum News {
    /// Somebody was to get further.
    Achieved(Achieved),
    /// Somebody was to be rewarded for what they have become.
    Climbed(Climbed),
    /// Something is known of what somebody has promised.
    Promise(promises::News),
    /// Somebody was to be rewarded for a quest.
    Quest(quests::Completed),
    /// Somebody was to be rewarded for a task of the day.
    Task(tasks::Claimed),
    /// Something is known about a reward track.
    Track(tracks::News),
}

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

/// How many minutes are full with so many seconds more. What is left over is kept.
fn full_minutes(kept: &mut i32, seconds: i32) -> i32 {
    let all = kept.saturating_add(seconds);
    *kept = all.rem_euclid(A_MINUTE);
    all.div_euclid(A_MINUTE)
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

    /// Something was done in a room that counts for somebody.
    pub(super) fn did(&mut self, feat: &Feat) {
        if feat.waits || self.connections.contains_key(&feat.user) {
            self.achieve(feat.user, &feat.name, feat.step);
        }
    }

    /// Somebody has skated. Each minute counts, and what is left over is kept for the next time.
    pub(super) fn skated_for(&mut self, user: i32, name: &'static str, seconds: i32) {
        let kept = self.skated.entry((user, name)).or_default();
        let minutes = full_minutes(kept, seconds);
        self.achieve(user, name, Step::By(minutes));
    }

    /// Whoever is on this connection has done something once.
    pub(super) fn achieve_once(&mut self, id: ConnectionId, name: &str) {
        if let Some(user) = self.user_on(id) {
            self.achieve(user, name, Step::By(1));
        }
    }

    /// Somebody has done what only their client knows of. Each of these counts once, for the client may say it again and
    /// again.
    pub(super) fn has_seen(&mut self, id: ConnectionId, names: &[&str]) {
        if let Some(user) = self.user_on(id) {
            for name in names {
                self.achieve(user, name, Step::UpTo(1));
            }
        }
    }

    /// Counts how many friends somebody has. The first time it only counts that they have been looked at.
    pub(super) fn count_friends(&mut self, id: ConnectionId) {
        const FRIENDS: &str = "FriendListSize";
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        let friends = if account.progress.with(FRIENDS) > 0 {
            i32::try_from(account.friends.friends.len()).unwrap_or(i32::MAX)
        } else {
            1
        };
        self.achieve(account.id, FRIENDS, Step::UpTo(friends));
    }

    /// Counts for how many months somebody has been in the club.
    pub(super) fn count_months(&mut self, id: ConnectionId, now: Moment) {
        let name = self.house.club_achievement.clone();
        if let Some(guest) = self.guest(id) {
            let months = guest.account.club.gifts(now.seconds());
            let months = i32::try_from(months).unwrap_or(i32::MAX);
            self.achieve(guest.account.id, &name, Step::UpTo(months));
        }
    }

    /// Has the database count something for somebody who is here.
    pub(super) fn count(&self, user: i32, achievement: Arc<Achievement>, due: Due) {
        let counted = Arc::clone(&achievement);
        self.desk.ask(
            key(user),
            move |store| store.achieve(user, &counted, due),
            move |came_to| {
                Message::Achieved(Box::new(News::Achieved(Achieved {
                    user,
                    achievement,
                    came_to,
                })))
            },
        );
    }

    /// The database is done with something.
    pub(super) fn achievements_moved(&mut self, news: News, now: Moment) {
        match news {
            News::Achieved(achieved) => self.achieved(achieved, now),
            News::Climbed(climbed) => self.climbed(climbed, now),
            News::Promise(news) => self.promises_moved(news, now),
            News::Quest(completed) => self.quest_completed(completed, now),
            News::Task(claimed) => self.task_claimed(claimed, now),
            News::Track(news) => self.tracks_moved(news, now),
        }
    }

    /// Somebody has got further, or has not.
    fn achieved(&mut self, achieved: Achieved, now: Moment) {
        let Achieved {
            user,
            achievement,
            came_to,
        } = achieved;
        let reached = came_to.as_ref().ok().and_then(Option::as_ref);
        let reached = reached.map(|advance| advance.progress);
        self.gains.settle(user, &achievement.name, reached);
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
        if let Some(level) = advance.levels.last() {
            self.may_have_promised(user, (achievement.id, level.level), now);
        }
        self.look_at_talents(id, now);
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
        let before = std::mem::replace(&mut guest.account.achievement_score, score);
        let user = guest.account.id;
        let stay = guest.stay().map(|stay| (stay.room, stay.visit));
        let new = NewBadge {
            id: badge.id,
            code: badge.code.clone(),
            owners: badge.owners,
        };
        let points = achievement_score(&guest.account);
        // They wear it where they wore the one of the level before.
        let mut worn = badge.worn.iter();
        let slot = worn.find(|worn| worn.code == badge.code);
        let pinned = badge::Badge {
            slot: slot.map_or(0, |worn| worn.slot),
            ..(&new).into()
        };
        guest.replace_badges(pinned, |code| achievement.level_of(code).is_some());
        self.tell_of_step(user, Category::Achievements, (before, score));
        self.tell(id, badge::packet::new(&new));
        self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
        self.tell(id, points);
        for level in &advance.levels {
            self.tell(id, packet::reached(achievement, level, badge));
        }
        self.tell_friends_of(id, self.house.friends.tells_achievements, |user| {
            friend_packet::achieved(user, &badge.code)
        });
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

    /// Tells the friends of somebody who are here what they have done, if they hear of that in this hotel, unless they do
    /// not let it be known that they are here themselves.
    pub(super) fn tell_friends_of(
        &self,
        id: ConnectionId,
        is_told: bool,
        what: impl Fn(i32) -> Result<Packet, WriteError>,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let account = &guest.account;
        if !is_told || account.preferences.privacy.hides_online {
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
                self.tell(at, what(user));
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
        self.look_at_talents(id, now);
        self.count_months(id, now);
        self.count_friends(id);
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

#[cfg(test)]
mod tests {
    use super::full_minutes;

    #[test]
    fn what_is_left_of_a_minute_counts_the_next_time() {
        let mut kept = 0;
        let minutes = [50, 9, 1, 185, 55].map(|seconds| full_minutes(&mut kept, seconds));
        assert_eq!((minutes, kept), ([0, 0, 1, 3, 1], 0));
    }
}
