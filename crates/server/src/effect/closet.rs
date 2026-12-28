//! What effects somebody has, and which of them they wear.

/// An effect somebody has, or several of the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owned {
    /// Which, by the client's number.
    pub effect: i32,
    /// How many seconds one lasts, or zero for good.
    pub lasts: i32,
    /// Since when one of them has been going, in seconds since 1970. Below zero is none.
    pub since: i64,
    /// How many of them there are.
    pub total: i32,
}

impl Owned {
    /// Whether one is going, for which wearing it does not matter.
    #[must_use]
    pub const fn is_going(&self) -> bool {
        self.since >= 0
    }

    /// When the one that is going is over.
    #[must_use]
    pub fn ends_at(&self) -> Option<i64> {
        (self.lasts > 0 && self.is_going())
            .then(|| self.since.saturating_add(i64::from(self.lasts)))
    }

    /// How many seconds one of them has left, or zero if that is for good.
    #[must_use]
    pub fn left(&self, now: i64) -> i32 {
        self.ends_at().map_or(self.lasts.max(0), |end| {
            let left = end.saturating_sub(now).max(0);
            i32::try_from(left).unwrap_or(i32::MAX)
        })
    }
}

/// The effects of somebody.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Closet {
    owned: Vec<Owned>,
    /// The effect that comes with their rank, which is theirs for as long as that is. Zero is none.
    of_rank: i32,
    /// What they wear of all that. Zero is nothing.
    worn: i32,
}

impl Closet {
    /// What somebody has who comes in. They wear what comes with their rank.
    #[must_use]
    pub fn new(owned: Vec<Owned>, of_rank: i32) -> Self {
        let mut closet = Self {
            owned,
            ..Self::default()
        };
        closet.give_rank(of_rank);
        closet
    }

    /// Somebody has a rank that this comes with, which they put on, and not what came with the one before.
    pub fn give_rank(&mut self, effect: i32) {
        let effect = effect.max(0);
        if effect == self.of_rank {
            return;
        }
        self.of_rank = effect;
        if effect > 0 {
            self.worn = effect;
        }
    }

    /// All of it. What comes with a rank is there for good, whatever else they have of it.
    pub fn all(&self) -> impl Iterator<Item = Owned> {
        let of_rank = (self.of_rank > 0).then_some(Owned {
            effect: self.of_rank,
            lasts: 0,
            since: 0,
            total: 1,
        });
        let owned = self.owned.iter().copied();
        owned
            .filter(|owned| owned.effect != self.of_rank)
            .chain(of_rank)
    }

    /// What they have of an effect.
    #[must_use]
    pub fn find(&self, effect: i32) -> Option<Owned> {
        self.all().find(|owned| owned.effect == effect)
    }

    /// The effect they wear, if they have it.
    #[must_use]
    pub fn worn(&self) -> Option<Owned> {
        self.find(self.worn)
    }

    /// Which effect that is, for the client. Zero is none.
    #[must_use]
    pub fn wears(&self) -> i32 {
        self.worn().map_or(0, |worn| worn.effect)
    }

    /// They wear this from now on. Zero is nothing.
    pub const fn wear(&mut self, effect: i32) {
        self.worn = effect;
    }

    /// Has an effect begin to run out, unless it does already. Gives it back if that is to be written down.
    pub fn begin(&mut self, effect: i32, now: i64) -> Option<Owned> {
        if effect == self.of_rank {
            return None;
        }
        let mut owned = self.owned.iter_mut();
        let owned = owned.find(|owned| owned.effect == effect && !owned.is_going())?;
        owned.since = now;
        Some(*owned)
    }

    /// They have got one more of an effect, which lasts this long. It has been going since then, or is not.
    pub fn add(&mut self, effect: i32, lasts: i32, since: Option<i64>) {
        let Some(owned) = self.owned.iter_mut().find(|owned| owned.effect == effect) else {
            self.owned.push(Owned {
                effect,
                lasts,
                since: since.unwrap_or(-1),
                total: 1,
            });
            self.owned.sort_by_key(|owned| owned.effect);
            return;
        };
        if let Some(since) = since {
            // The same one, which is going now.
            owned.since = since;
        } else if lasts > 0 && owned.lasts > 0 {
            owned.total = owned.total.saturating_add(1).min(100);
        } else {
            owned.lasts = 0;
        }
    }

    /// They have this of an effect now. What has been going goes on.
    pub fn put(&mut self, owned: Owned) {
        let mut all = self.owned.iter_mut();
        if let Some(known) = all.find(|known| known.effect == owned.effect) {
            (known.lasts, known.total) = (owned.lasts, owned.total);
        } else {
            self.owned.push(owned);
            self.owned.sort_by_key(|owned| owned.effect);
        }
    }

    /// Ends what is over, one of each. Gives back what that was, as it was before.
    pub fn end(&mut self, now: i64) -> Vec<Owned> {
        let is_over = |owned: &Owned| owned.ends_at().is_some_and(|end| end <= now);
        let over: Vec<Owned> = self
            .owned
            .iter()
            .filter(|owned| is_over(owned))
            .copied()
            .collect();
        for owned in self.owned.iter_mut().filter(|owned| is_over(owned)) {
            owned.since = -1;
            owned.total -= 1;
            if self.worn == owned.effect && self.of_rank != owned.effect {
                self.worn = 0;
            }
        }
        self.owned.retain(|owned| owned.total > 0);
        over
    }

    /// When the next of them is over.
    #[must_use]
    pub fn next_end(&self) -> Option<i64> {
        self.owned.iter().filter_map(Owned::ends_at).min()
    }
}

#[cfg(test)]
mod tests {
    use super::{Closet, Owned};

    const fn owned(effect: i32, lasts: i32, since: i64, total: i32) -> Owned {
        Owned {
            effect,
            lasts,
            since,
            total,
        }
    }

    #[test]
    fn one_of_several_is_over_at_a_time_and_the_next_does_not_begin_by_itself() {
        let mut closet = Closet::new(vec![owned(7, 100, -1, 2)], 0);
        assert_eq!(closet.begin(7, 1_000), Some(owned(7, 100, 1_000, 2)));
        assert_eq!(closet.begin(7, 1_050), None, "it goes on");
        closet.wear(7);
        assert_eq!(closet.next_end(), Some(1_100));
        assert_eq!(closet.end(1_099), []);
        assert_eq!(closet.end(1_100), [owned(7, 100, 1_000, 2)]);
        assert_eq!((closet.wears(), closet.next_end()), (0, None));
        assert_eq!(closet.find(7), Some(owned(7, 100, -1, 1)));
        closet.begin(7, 2_000);
        assert_eq!(closet.end(3_000).len(), 1);
        assert_eq!(closet.find(7), None);
    }

    #[test]
    fn what_comes_with_a_rank_is_worn_and_gone_with_it() {
        let mut closet = Closet::new(vec![owned(7, 100, 0, 1)], 7);
        assert_eq!((closet.wears(), closet.all().count()), (7, 1));
        assert_eq!(closet.find(7).map(|owned| owned.lasts), Some(0));
        closet.give_rank(9);
        assert_eq!(closet.wears(), 9);
        closet.give_rank(0);
        assert_eq!(closet.wears(), 0);
        assert_eq!(closet.find(7), Some(owned(7, 100, 0, 1)));
    }

    #[test]
    fn what_is_had_for_good_stays_so() {
        let mut closet = Closet::default();
        closet.add(7, 100, None);
        closet.add(7, 100, None);
        assert_eq!(closet.find(7), Some(owned(7, 100, -1, 2)));
        closet.add(7, 0, None);
        closet.add(7, 100, None);
        assert_eq!(closet.find(7).map(|owned| owned.lasts), Some(0));
    }
}
