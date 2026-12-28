//! What is promised on statues, without a database.

use std::collections::BTreeMap;

use polaris_server::promise::{Look, Promise, Seen};

/// The promises there are, by the numbers of the statues.
#[derive(Debug, Default)]
pub(crate) struct Promises(pub(crate) BTreeMap<i32, Promise>);

impl Promises {
    pub(crate) fn see(&mut self, look: &Look) -> Seen {
        let is_over = |old: &Promise| old.user != look.user || old.is_broken(look.now);
        if self.0.get(&look.item).is_some_and(is_over) {
            self.0.remove(&look.item);
        }
        let open = self.0.values();
        let open = open.filter(|old| old.user == look.user && !old.is_kept());
        let taken: Vec<i32> = open.map(|old| old.achievement).collect();
        if let Some(new) = &look.promise
            && !taken.contains(&new.achievement)
        {
            self.0.entry(look.item).or_insert_with(|| new.clone());
        }
        let Some(promise) = self.0.get_mut(&look.item) else {
            return Seen::Nothing(taken);
        };
        let level = look.levels.get(&promise.achievement).copied();
        if !promise.is_kept() && level >= Some(promise.level) {
            promise.kept_at = look.now;
        }
        Seen::Promise(promise.clone())
    }

    pub(crate) fn take_back(&mut self, item: i32) -> bool {
        let is_open = self.0.get(&item).is_some_and(|old| !old.is_kept());
        if is_open {
            self.0.remove(&item);
        }
        is_open
    }

    pub(crate) fn keep(
        &mut self,
        (user, achievement, level): (i32, i32, i32),
        now: i64,
    ) -> Vec<Promise> {
        let kept = self.0.values_mut().filter(|old| {
            old.user == user
                && old.achievement == achievement
                && old.level <= level
                && !old.is_kept()
                && old.until > now
        });
        kept.map(|promise| {
            promise.kept_at = now;
            promise.clone()
        })
        .collect()
    }
}
