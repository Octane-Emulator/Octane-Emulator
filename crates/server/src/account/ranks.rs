use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::Rank;

/// Every rank the hotel has, and what goes by how high one is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ranks {
    ranks: BTreeMap<i32, Rank>,
    /// The lowest rank that may wear an effect, for those that not everybody may.
    effects: HashMap<i32, i32>,
}

impl Ranks {
    /// These ranks, and the lowest rank each of these effects is for.
    #[must_use]
    pub fn new(ranks: impl IntoIterator<Item = Rank>, effects: HashMap<i32, i32>) -> Self {
        Self {
            ranks: ranks.into_iter().map(|rank| (rank.id, rank)).collect(),
            effects,
        }
    }

    /// A rank, by its number.
    #[must_use]
    pub fn find(&self, id: i32) -> Option<&Rank> {
        self.ranks.get(&id)
    }

    /// Every rank, the lowest number first.
    pub fn iter(&self) -> impl Iterator<Item = &Rank> {
        self.ranks.values()
    }

    /// The numbers of the ranks that hold a permission everywhere.
    #[must_use]
    pub fn holding(&self, permission: &str) -> Vec<i32> {
        let ranks = self.ranks.values();
        let holding = ranks.filter(|rank| rank.holds(permission));
        holding.map(|rank| rank.id).collect()
    }

    /// Whether somebody of a rank may do something to somebody else of another: only to those below
    /// them. The highest rank may do so to each other as well, or nobody could.
    #[must_use]
    pub fn may_act_on(&self, rank: i32, other: i32) -> bool {
        let is_highest = self
            .ranks
            .last_key_value()
            .is_some_and(|(&highest, _)| highest > 0 && rank >= highest);
        other < rank || is_highest && other <= rank
    }

    /// Whether somebody of this rank may wear an effect.
    #[must_use]
    pub fn may_wear(&self, effect: i32, rank: i32) -> bool {
        self.effects
            .get(&effect)
            .is_none_or(|&lowest| lowest <= rank)
    }

    /// The lowest rank for each effect that is not for everybody.
    #[must_use]
    pub fn reserved_effects(&self) -> BTreeMap<i32, i32> {
        self.effects
            .iter()
            .map(|(&effect, &rank)| (effect, rank))
            .collect()
    }

    /// In how many places the ranks are not what they were `before`. A rank that is new or gone is
    /// one, whatever it may do.
    #[must_use]
    pub fn changes_since(&self, before: &Self) -> usize {
        let ids: BTreeSet<&i32> = self.ranks.keys().chain(before.ranks.keys()).collect();
        ids.into_iter()
            .map(|id| match (self.ranks.get(id), before.ranks.get(id)) {
                (Some(now), Some(then)) => {
                    let (now, then) = (&now.permissions, &then.permissions);
                    let keys: BTreeSet<&String> = now.keys().chain(then.keys()).collect();
                    keys.into_iter()
                        .filter(|key| now.get(*key) != then.get(*key))
                        .count()
                }
                _ => 1,
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::Ranks;
    use crate::account::{Grant, Rank};

    fn rank(id: i32, permissions: &[(&str, Grant)]) -> Rank {
        Rank {
            id,
            permissions: permissions
                .iter()
                .map(|&(key, grant)| (key.to_owned(), grant))
                .collect(),
            ..Rank::default()
        }
    }

    #[test]
    fn one_acts_on_those_below_and_at_the_top_on_each_other() {
        let ranks = Ranks::new([1, 4, 7].map(|id| rank(id, &[])), HashMap::new());
        assert!(ranks.may_act_on(4, 1));
        assert!(!ranks.may_act_on(4, 4));
        assert!(!ranks.may_act_on(4, 7));
        assert!(ranks.may_act_on(7, 7));
        assert!(!ranks.may_act_on(7, 8), "a rank that is new");
        assert!(!Ranks::default().may_act_on(1, 1), "who is the highest?");
    }

    #[test]
    fn some_effects_are_for_some_ranks() {
        let ranks = Ranks::new([], [(102, 5)].into());
        assert!(!ranks.may_wear(102, 4));
        assert!(ranks.may_wear(102, 5));
        assert!(ranks.may_wear(103, 1));
    }

    #[test]
    fn what_has_changed_is_counted() {
        let before = Ranks::new(
            [
                rank(1, &[("a", Grant::Held), ("b", Grant::Denied)]),
                rank(2, &[("a", Grant::Held)]),
            ],
            HashMap::new(),
        );
        let after = Ranks::new(
            [
                rank(1, &[("a", Grant::InOwnRooms), ("c", Grant::Denied)]),
                rank(3, &[("a", Grant::Held), ("b", Grant::Held)]),
            ],
            HashMap::new(),
        );
        assert_eq!(before.changes_since(&before), 0);
        // One is held otherwise, one is gone and one is new; and one rank for another.
        assert_eq!(after.changes_since(&before), 3 + 2);
    }
}
