//! What people do for the tasks of the day, and what they take for it. See [`task`](crate::task).

use std::sync::Arc;

use polaris_game::Goal;
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment, achievements};
use crate::prize::{Present, Prize};
use crate::shop::Receipt;
use crate::store::StoreError;
use crate::task::{Effort, OnDay, Status, Task, day, left, name_of_reward, packet, show};

/// Somebody was to have the reward for a task.
#[derive(Debug)]
pub struct Claimed {
    user: i32,
    /// The number they asked for it by.
    number: i32,
    task: Arc<Task>,
    at: OnDay,
    came_to: Result<Option<Receipt>, StoreError>,
}

impl Hotel {
    /// Shows somebody all there is to do today.
    pub(super) fn tell_tasks(&self, id: ConnectionId, now: Moment) {
        if let Some(guest) = self.guest(id) {
            let tasks = self.tasks.list(&guest.account.efforts, now.seconds());
            self.tell(id, packet::list(&tasks, &self.catalogue));
        }
    }

    /// Shows somebody who comes in what there is to do today, if there is anything.
    pub(super) fn tell_tasks_at_the_door(&self, id: ConnectionId, now: Moment) {
        if !self.tasks.is_empty() {
            self.tell_tasks(id, now);
        }
    }

    /// Somebody has done something that a task may ask for.
    pub(super) fn do_task(&mut self, user: i32, goal: Goal, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let tasks: Vec<_> = self.tasks.with(goal).cloned().collect();
        let mut is_further = false;
        for task in tasks {
            // One that asks for less than it did may have been done often enough already. The next time completes it.
            let once_more = |repeats: i32| Some(repeats.saturating_add(1));
            is_further |= self.do_task_times(id, &task, once_more, now);
        }
        if is_further {
            self.tell_headway(id, None, now);
        }
    }

    /// Somebody has done a task of today as many times as this makes of how often they had, if it makes anything of that. Says
    /// whether it did, which is never so once the task is completed.
    pub(super) fn do_task_times(
        &mut self,
        id: ConnectionId,
        task: &Task,
        times: impl FnOnce(i32) -> Option<i32>,
        now: Moment,
    ) -> bool {
        let seconds = now.seconds();
        let at = (day(seconds), task.id);
        let Some(guest) = self.guest_mut(id) else {
            return false;
        };
        let user = guest.account.id;
        let effort = guest.account.efforts.0.entry(at).or_default();
        if effort.status != Status::Open {
            return false;
        }
        let Some(repeats) = times(effort.repeats) else {
            return false;
        };
        effort.repeats = repeats.clamp(0, task.needed);
        if effort.repeats >= task.needed {
            effort.status = Status::Completed;
        }
        let effort = *effort;
        self.desk
            .note(key(user), "how far somebody is with a task", move |store| {
                store.keep_task(user, at, effort, seconds)
            });
        let time = Some(left(seconds));
        self.tell(id, packet::moved(task.id, effort, time));
        if effort.status == Status::Completed
            && task.is_bonus
            && let Some(guest) = self.guest(id)
        {
            let shown = show(task, &guest.account.efforts, seconds);
            self.tell(id, packet::bonus(shown, &self.catalogue));
        }
        true
    }

    /// Somebody wants the reward for a task.
    pub(super) fn claim_task(&mut self, id: ConnectionId, number: i32, now: Moment) {
        let seconds = now.seconds();
        let Some(guest) = self.guest(id) else {
            return;
        };
        let (user, efforts) = (guest.account.id, &guest.account.efforts);
        let at = efforts.meant(number, day(seconds));
        if efforts.of(at).status != Status::Completed {
            return;
        }
        let is_member = guest.account.is_in_club(seconds);
        let Some(task) = self.tasks.get(at.1).cloned() else {
            return;
        };
        let mut reward = task.reward.clone();
        match reward.prize() {
            Prize::Money(currency) if currency.get() == 0 && is_member => {
                reward.amount = reward.amount.saturating_mul(2);
            }
            // The hotel does not have these yet. It waits for them.
            Prize::Habbicon(_) => {
                tracing::warn!(task = task.id, "nobody can be given a habbicon yet");
                return;
            }
            _ => {}
        }
        let known = (&*self.catalogue, &self.fauna);
        let present = reward.present(user, name_of_reward(user, at), known);
        // What there is not they do not get, and it is over with.
        let present = present.unwrap_or_else(|| Present::nothing(user));
        let Some(effort) = self.set_task(id, at, Status::Claimed) else {
            return;
        };
        let fauna = self.fauna.clone();
        self.desk.ask(
            key(user),
            move |store| store.claim_task(&present, (at, effort), &fauna, seconds),
            move |came_to| {
                Message::Achieved(Box::new(achievements::News::Task(Claimed {
                    user,
                    number,
                    task,
                    at,
                    came_to,
                })))
            },
        );
    }

    fn set_task(&mut self, id: ConnectionId, at: OnDay, status: Status) -> Option<Effort> {
        let efforts = &mut self.guest_mut(id)?.account.efforts;
        let effort = efforts.0.get_mut(&at)?;
        effort.status = status;
        Some(*effort)
    }

    /// The database has given somebody the reward for a task, or could not.
    pub(super) fn task_claimed(&mut self, claimed: Claimed, now: Moment) {
        let Claimed {
            user,
            number,
            task,
            at,
            came_to,
        } = claimed;
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let receipt = match came_to {
            Ok(Some(receipt)) => receipt,
            refused => {
                tracing::error!(user, task = task.id, ?refused, "a reward is not given");
                self.set_task(id, at, Status::Completed);
                return;
            }
        };
        self.hand_present(id, receipt, now);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let effort = guest.account.efforts.of(at);
        let is_earlier = number != task.id;
        let time = (!is_earlier).then(|| left(now.seconds()));
        self.tell(id, packet::moved(number, effort, time));
        if !is_earlier && !task.is_bonus {
            self.strive_besides(user, Goal::ClaimDailyTask, now);
        }
    }
}
