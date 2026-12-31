//! What people do for quests, and what they get for it. See [`quest`](crate::quest).
//!
//! The hotel knows how far everybody is who is here, and writes it down as it goes. The reward for a quest is given together
//! with that: somebody has both or neither.

use std::sync::Arc;

use octane_game::Goal;
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment, achievements};
use crate::friend::packet as friend_packet;
use crate::purse::{Booking, Currency, Name};
use crate::quest::{Completion, Pursuit, Quest, Rewards, name_of_pay, packet};
use crate::session::QuestRequest;
use crate::store::StoreError;

/// Somebody has completed a quest, and was to be rewarded for it.
#[derive(Debug)]
pub struct Completed {
    quest: Arc<Quest>,
    completion: Completion,
    /// How far they were before.
    before: Pursuit,
    came_to: Result<Option<Rewards>, StoreError>,
}

impl Hotel {
    /// A client asks something about quests.
    pub(super) fn see_to_quests(&mut self, id: ConnectionId, asked: &QuestRequest, now: Moment) {
        match asked {
            QuestRequest::List => self.list_quests(id, false, now),
            QuestRequest::Seasonal => self.list_quests(id, true, now),
            &QuestRequest::OfToday(is_easy, index) => self.show_daily(id, (is_easy, index), now),
            &QuestRequest::Accept(quest) => {
                self.take_quest(id, quest, now);
            }
            QuestRequest::Start(campaign) => {
                let next = self.guest(id).and_then(|guest| {
                    let pursuits = &guest.account.quests;
                    self.quests.current(campaign, pursuits, now.seconds())
                });
                if let Some(next) = next.map(|quest| quest.id) {
                    self.take_quest(id, next, now);
                }
            }
            QuestRequest::GoOn => self.go_on_quest(id, now),
            &QuestRequest::Reject(quest) => self.give_up_quest(id, quest, now),
            QuestRequest::Tasks => self.tell_tasks(id, now),
            &QuestRequest::ClaimTask(number) => self.claim_task(id, number, now),
            QuestRequest::RejectDaily => {
                let tracked = self.tracked_quest(id).filter(|quest| quest.is_daily);
                if let Some(quest) = tracked.map(|quest| quest.id) {
                    self.give_up_quest(id, quest, now);
                }
            }
        }
    }

    /// The quest somebody is on, if there still is one like that.
    fn tracked_quest(&self, id: ConnectionId) -> Option<&Arc<Quest>> {
        let accepted = self.guest(id)?.account.quests.accepted()?;
        self.quests.get(accepted)
    }

    fn list_quests(&mut self, id: ConnectionId, is_seasonal: bool, now: Moment) {
        self.expire_quest(id, now);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let pursuits = &guest.account.quests;
        let list = self.quests.list(is_seasonal, pursuits, now.seconds());
        self.tell(
            id,
            if is_seasonal {
                packet::seasonal(&list)
            } else {
                packet::list(&list, true)
            },
        );
    }

    fn show_daily(&mut self, id: ConnectionId, which: (bool, i32), now: Moment) {
        self.expire_quest(id, now);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (pursuits, now) = (&guest.account.quests, now.seconds());
        let (quest, left) = self.quests.of_today(which, pursuits, now);
        let shown = quest.map(|quest| self.quests.show(quest, pursuits, now));
        self.tell(id, packet::of_today(shown.as_ref(), left));
    }

    /// Tells somebody which quest they are on, if they are on one.
    pub(super) fn tell_tracked_quest(&mut self, id: ConnectionId, now: Moment) {
        self.expire_quest(id, now);
        if let Some(quest) = self.tracked_quest(id) {
            self.show_quest(id, quest, now);
        }
    }

    fn show_quest(&self, id: ConnectionId, quest: &Quest, now: Moment) {
        if let Some(guest) = self.guest(id) {
            let pursuits = &guest.account.quests;
            let shown = self.quests.show(quest, pursuits, now.seconds());
            self.tell(id, packet::tracked(&shown));
        }
    }

    /// Somebody is no longer on this quest. How far they are with it is kept.
    fn stop_quest(&mut self, id: ConnectionId, quest: i32, is_over: bool, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let Some(pursuit) = guest.account.quests.0.get_mut(&quest) else {
            return;
        };
        pursuit.is_accepted = false;
        let pursuit = *pursuit;
        self.keep_quest(user, quest, pursuit);
        if let (Some(guest), Some(quest)) = (self.guest(id), self.quests.get(quest)) {
            let pursuits = &guest.account.quests;
            let shown = self.quests.show(quest, pursuits, now.seconds());
            self.tell(id, packet::stopped(&shown, is_over));
        }
        self.tell_headway(id, None, now);
    }

    /// Looks whether the time of the quest somebody is on is over.
    fn expire_quest(&mut self, id: ConnectionId, now: Moment) {
        let tracked = self.tracked_quest(id);
        let over = tracked.filter(|quest| quest.has_ended(now.seconds()));
        if let Some(quest) = over.map(|quest| quest.id) {
            self.stop_quest(id, quest, true, now);
        }
    }

    fn keep_quest(&self, user: i32, quest: i32, pursuit: Pursuit) {
        let is_daily = self.quests.get(quest).is_some_and(|quest| quest.is_daily);
        self.desk.note(
            key(user),
            "how far somebody is with a quest",
            move |store| store.keep_quest(user, (quest, is_daily), pursuit),
        );
    }

    /// Somebody goes on this quest, and is on no other then. Says whether they can.
    pub(super) fn take_quest(&mut self, id: ConnectionId, quest: i32, now: Moment) -> bool {
        let seconds = now.seconds();
        let quest = self.quests.get(quest).cloned();
        let (Some(quest), Some(guest)) = (quest, self.guest(id)) else {
            return false;
        };
        let pursuits = &guest.account.quests;
        if !self.quests.can_take(&quest, pursuits, seconds) {
            return false;
        }
        self.expire_quest(id, now);
        let before = self.guest(id).and_then(|g| g.account.quests.accepted());
        if let Some(before) = before.filter(|before| *before != quest.id) {
            self.stop_quest(id, before, false, now);
        }
        let Some(guest) = self.guest_mut(id) else {
            return false;
        };
        let user = guest.account.id;
        let pursuit = guest.account.quests.0.entry(quest.id).or_default();
        if pursuit.is_completed() {
            // One of an earlier day.
            *pursuit = Pursuit::default();
        }
        pursuit.is_accepted = true;
        pursuit.accepted_at = seconds;
        let pursuit = *pursuit;
        self.keep_quest(user, quest.id, pursuit);
        self.show_quest(id, &quest, now);
        self.tell_headway(id, None, now);
        true
    }

    /// Somebody wants to see the quest they are on, or, if they are on none, goes on with the campaign they were at last.
    fn go_on_quest(&mut self, id: ConnectionId, now: Moment) {
        self.expire_quest(id, now);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let pursuits = &guest.account.quests;
        if pursuits.accepted().is_some() {
            self.tell_tracked_quest(id, now);
            return;
        }
        let next = self.quests.next_after_last(pursuits, now.seconds());
        if let Some(next) = next.map(|quest| quest.id) {
            self.take_quest(id, next, now);
        }
    }

    fn give_up_quest(&mut self, id: ConnectionId, quest: i32, now: Moment) {
        let is_on_it = self
            .guest(id)
            .is_some_and(|guest| guest.account.quests.of(quest).is_accepted);
        if is_on_it && self.quests.get(quest).is_some() {
            self.stop_quest(id, quest, false, now);
        }
    }

    /// Somebody has done something that there may be something for. It counts if they are here.
    pub(super) fn strive(&mut self, user: i32, goal: Goal, now: Moment) {
        self.do_quest(user, goal, now);
        self.strive_besides(user, goal, now);
    }

    /// The same where it is nothing that a quest asks for.
    pub(super) fn strive_besides(&mut self, user: i32, goal: Goal, now: Moment) {
        self.do_task(user, goal, now);
        self.go_on_tracks(user, goal, now);
    }

    /// Somebody has done something that a quest may ask for. It counts if they are on one that does.
    fn do_quest(&mut self, user: i32, goal: Goal, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        self.expire_quest(id, now);
        let tracked = self.tracked_quest(id).filter(|quest| quest.goal == goal);
        if let Some(quest) = tracked.cloned() {
            let progress = self
                .guest(id)
                .map(|guest| guest.account.quests.of(quest.id));
            let progress = progress.unwrap_or_default().progress;
            self.go_on_with(id, quest, progress.max(0).saturating_add(1), now);
        }
    }

    /// Wired has somebody have done a quest they are on so many times, which may be less than they had.
    pub(super) fn set_quest(&mut self, id: ConnectionId, quest: i32, progress: i32, now: Moment) {
        self.expire_quest(id, now);
        let tracked = self.tracked_quest(id).filter(|known| known.id == quest);
        if let Some(quest) = tracked.cloned() {
            let progress = progress.clamp(0, quest.needed);
            let is_news = self
                .guest(id)
                .is_some_and(|guest| guest.account.quests.of(quest.id).progress != progress);
            if is_news {
                self.go_on_with(id, quest, progress, now);
            }
        }
    }

    /// Somebody has done the quest they are on so many times. They are rewarded if that is enough.
    fn go_on_with(&mut self, id: ConnectionId, quest: Arc<Quest>, progress: i32, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let pursuit = guest.account.quests.0.entry(quest.id).or_default();
        let before = *pursuit;
        pursuit.progress = progress;
        if pursuit.progress < quest.needed {
            let pursuit = *pursuit;
            self.keep_quest(user, quest.id, pursuit);
            self.show_quest(id, &quest, now);
            self.tell_headway(id, None, now);
            return;
        }
        *pursuit = Pursuit {
            progress: quest.needed,
            is_accepted: false,
            accepted_at: before.accepted_at,
            completed_at: now.seconds(),
        };
        let pursuit = *pursuit;
        let doubles =
            quest.currency == Currency::DUCKETS && guest.account.is_in_club(now.seconds());
        let reward = quest.reward.saturating_mul(if doubles { 2 } else { 1 });
        let pay = (reward > 0 && quest.currency.exists()).then(|| Booking {
            name: Name::Only(name_of_pay(user, quest.id, now.seconds())),
            ..Booking::grant(user, quest.currency, reward, "quests.reward")
        });
        let completion = Completion {
            user,
            quest: quest.id,
            is_daily: quest.is_daily,
            pursuit,
            pay,
            badge: quest.badge.clone(),
        };
        let asked = completion.clone();
        self.desk.ask(
            key(user),
            move |store| store.complete_quest(&asked),
            move |came_to| {
                Message::Achieved(Box::new(achievements::News::Quest(Completed {
                    quest,
                    completion,
                    before,
                    came_to,
                })))
            },
        );
        self.tell_headway(id, None, now);
    }

    /// The database has given somebody what there is for a quest, or could not.
    pub(super) fn quest_completed(&mut self, completed: Completed, now: Moment) {
        let Completed {
            quest,
            completion,
            before,
            came_to,
        } = completed;
        let user = completion.user;
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let rewards = match came_to {
            Ok(Some(rewards)) => rewards,
            refused => {
                tracing::error!(user, quest = quest.id, ?refused, "a quest is not completed");
                self.take_back_quest(id, &completion, before);
                self.tell_headway(id, None, now);
                return;
            }
        };
        if let (Some(pay), Some(line)) = (&completion.pay, &rewards.paid) {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.purse.settle(pay.currency, line);
            }
            self.tell_balance(user, pay.currency, pay.amount);
        }
        if let Some(badge) = &rewards.badge {
            self.badge_here(id, badge, "");
        }
        if let Some(guest) = self.guest(id) {
            let pursuits = &guest.account.quests;
            let shown = self.quests.show(&quest, pursuits, now.seconds());
            self.tell(id, packet::completed(&shown));
        }
        if rewards.was_done {
            return;
        }
        self.strive_besides(user, Goal::CompleteQuest, now);
        if !quest.campaign.is_empty() && !quest.code.is_empty() {
            let name = format!("{}.{}", quest.campaign, quest.code);
            self.tell_friends_of(id, self.house.friends.tells_quests, |user| {
                friend_packet::completed_quest(user, &name)
            });
        }
    }

    /// Somebody has not completed a quest after all. They are as far as they were, and on it again unless they have taken
    /// another.
    fn take_back_quest(&mut self, id: ConnectionId, completion: &Completion, before: Pursuit) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let pursuits = &mut guest.account.quests;
        if pursuits.of(completion.quest) == completion.pursuit {
            let is_accepted = pursuits.accepted().is_none();
            let before = Pursuit {
                is_accepted,
                ..before
            };
            pursuits.0.insert(completion.quest, before);
        }
    }
}
