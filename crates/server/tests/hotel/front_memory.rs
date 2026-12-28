//! What people see who are in no room, and what everybody works for, as it is kept without a database.

use std::collections::HashMap;

use polaris_server::front::config::{counted, kept};
use polaris_server::front::records::{Ballot, FrontRecords};
use polaris_server::front::{Choices, Countdown, Front, News, Scene, Slot, View, Winner};
use polaris_server::goal::records::GoalRecords;
use polaris_server::goal::{Goal, Share, Won};
use polaris_server::pet::Fauna;
use polaris_server::purse::Verdict;
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::shop::{Good, Receipt};
use polaris_server::store::{Store as _, StoreError};

use crate::memory::Memory;

/// All of it.
#[derive(Debug, Default)]
pub(crate) struct Lobby {
    pub(crate) front: Front,
    pub(crate) choices: HashMap<i32, Choices>,
    pub(crate) goal: Option<Goal>,
    pub(crate) shares: HashMap<i32, Share>,
    /// What people have won, by who they are.
    pub(crate) prizes: Vec<(i32, Won)>,
    /// What they have fetched.
    pub(crate) fetched: Vec<(String, i32)>,
    /// What they have chosen for the goal.
    pub(crate) chosen: HashMap<i32, i32>,
}

impl FrontRecords for Memory {
    fn front_view(&self, _countdown: &Countdown) -> Result<View, StoreError> {
        let lobby = &self.tables()?.lobby;
        let mut view = lobby.front.view.clone();
        for slot in &mut view.slots {
            let mut counts: HashMap<i32, i32> = HashMap::new();
            for option in lobby.choices.values().filter_map(|c| c.get(&slot.id)) {
                *counts.entry(*option).or_default() += 1;
            }
            let mut counts: Vec<_> = counts.into_iter().collect();
            counts.sort_unstable();
            slot.config = counted(&slot.config, counts);
        }
        Ok(view)
    }

    fn winners(&self, _question: &str) -> Result<Vec<Winner>, StoreError> {
        Ok(self.tables()?.lobby.front.winners.clone())
    }

    fn front_news(&self) -> Result<Vec<News>, StoreError> {
        Ok(self.tables()?.lobby.front.news.clone())
    }

    fn front_choices(&self, user: Option<i32>) -> Result<HashMap<i32, Choices>, StoreError> {
        let mut choices = self.tables()?.lobby.choices.clone();
        choices.retain(|whose, _| user.is_none_or(|user| user == *whose));
        Ok(choices)
    }

    fn arrange_slot(&self, slot: &Slot) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let mut slots = tables.lobby.front.view.slots.iter_mut();
        let Some(there) = slots.find(|there| there.id == slot.id) else {
            return Ok(false);
        };
        *there = Slot {
            config: kept(&slot.config),
            ..slot.clone()
        };
        Ok(true)
    }

    fn arrange_scene(&self, scene: &Scene) -> Result<bool, StoreError> {
        self.tables()?.lobby.front.view.scene = scene.clone();
        Ok(true)
    }

    fn choose_in_front(
        &self,
        ballot: &Ballot,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut tables = self.tables()?;
        let choices = tables.lobby.choices.entry(ballot.user).or_default();
        if choices.contains_key(&ballot.slot) {
            return Ok(None);
        }
        choices.insert(ballot.slot, ballot.option);
        drop(tables);
        let receipt = self.hand_goods(ballot.user, &ballot.goods, fauna, now)?;
        let mut receipt = receipt.unwrap_or_default();
        if let Some(pay) = &ballot.pay
            && let Verdict::Done(lines) = self.book(std::slice::from_ref(pay))?
        {
            let paid = lines
                .into_iter()
                .map(|line| (pay.currency, pay.amount, line));
            receipt.paid.extend(paid);
        }
        Ok(Some(receipt))
    }

    fn forget_choices(&self, slot: i32) -> Result<(), StoreError> {
        for choices in self.tables()?.lobby.choices.values_mut() {
            choices.remove(&slot);
        }
        Ok(())
    }
}

impl GoalRecords for Memory {
    fn goal(&self) -> Result<Option<Goal>, StoreError> {
        Ok(self.tables()?.lobby.goal.clone())
    }

    fn goal_share(&self, _goal: i32, user: i32) -> Result<Share, StoreError> {
        let shares = &self.tables()?.lobby.shares;
        Ok(shares.get(&user).copied().unwrap_or_default())
    }

    fn goal_leaders(&self, code: &str, most: i32) -> Result<Vec<Winner>, StoreError> {
        let tables = self.tables()?;
        let is_it = tables
            .lobby
            .goal
            .as_ref()
            .is_some_and(|goal| goal.code == code);
        let mut leaders: Vec<Winner> = tables
            .lobby
            .shares
            .iter()
            .filter(|_| is_it)
            .map(|(&id, share)| Winner {
                id,
                name: format!("user-{id}"),
                figure: String::new(),
                rank: share.rank,
                points: share.score,
            })
            .collect();
        leaders.sort_by_key(|leader| leader.rank);
        leaders.truncate(usize::try_from(most).unwrap());
        Ok(leaders)
    }

    fn choose_for_goal(
        &self,
        _goal: i32,
        (user, option): (i32, i32),
        _now: i64,
    ) -> Result<bool, StoreError> {
        let chosen = &mut self.tables()?.lobby.chosen;
        if chosen.contains_key(&user) {
            return Ok(false);
        }
        chosen.insert(user, option);
        Ok(true)
    }

    fn goal_prizes(&self, user: i32, _now: i64) -> Result<Vec<Won>, StoreError> {
        let lobby = &self.tables()?.lobby;
        let theirs = lobby.prizes.iter().filter(|(whose, prize)| {
            *whose == user && !lobby.fetched.contains(&(prize.code.clone(), user))
        });
        Ok(theirs.map(|(_, prize)| prize.clone()).collect())
    }

    fn has_fetched(&self, name: &str, user: i32) -> Result<bool, StoreError> {
        let fetched = &self.tables()?.lobby.fetched;
        Ok(fetched.contains(&(name.to_owned(), user)))
    }

    fn fetch_prize(
        &self,
        name: &str,
        user: i32,
        goods: &[Good],
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        if self.has_fetched(name, user)? {
            return Ok(None);
        }
        self.tables()?.lobby.fetched.push((name.to_owned(), user));
        self.hand_goods(user, goods, fauna, now)
    }
}
