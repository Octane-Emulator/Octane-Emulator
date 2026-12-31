//! Quests, without a database.

use std::collections::BTreeMap;

use octane_server::purse::Verdict;
use octane_server::quest::{Completion, Pursuit, Quest, Rewards};
use octane_server::shop::NewBadge;

use crate::memory::Tables;

/// The quests there are, and how far people are with them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) all: Vec<Quest>,
    /// By the numbers of the users and of the quests. It is only what was written down since they came.
    pub(crate) pursuits: BTreeMap<(i32, i32), Pursuit>,
}

impl Tables {
    pub(crate) fn keep_quest(&mut self, user: i32, (quest, is_daily): (i32, bool), how: Pursuit) {
        let before = self.quests.pursuits.entry((user, quest)).or_default();
        if !before.stands_against(how, is_daily) {
            *before = how;
        }
    }

    pub(crate) fn complete_quest(&mut self, done: &Completion) -> Option<Rewards> {
        let mut rewards = Rewards::default();
        let before = self.quests.pursuits.get(&(done.user, done.quest));
        if before.is_some_and(|before| before.stands_against(done.pursuit, done.is_daily)) {
            rewards.was_done = true;
            return Some(rewards);
        }
        if let Some(pay) = &done.pay {
            let verdict = self.book_money(std::slice::from_ref(pay));
            if matches!(verdict, Verdict::Refused(_)) {
                return None;
            }
            rewards.paid = verdict.first();
        }
        let at = (done.user, done.quest);
        self.quests.pursuits.insert(at, done.pursuit);
        let badge = (done.user, done.badge.clone());
        if !done.badge.is_empty() && !self.badges.contains(&badge) {
            self.badges.push(badge);
            rewards.badge = Some(NewBadge {
                id: 80,
                code: done.badge.clone(),
                owners: 1,
            });
        }
        Some(rewards)
    }
}
