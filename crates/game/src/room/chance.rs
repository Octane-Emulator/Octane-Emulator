//! Chance: which square a bot strolls to, which of its lines it says next, and what wired picks.

/// The increment of `SplitMix64`, which this is.
const STRIDE: u64 = 0x9e37_79b9_7f4a_7c15;

/// A run of numbers that nobody in the room can foresee, and that is the same again for the same seed.
///
/// A room never asks the machine for chance: it is given a seed once, and a room that is given the
/// same one and asked the same things does the same.
#[derive(Debug, Clone)]
pub(super) struct Chance(u64);

impl Chance {
    pub(super) const fn from_seed(seed: u64) -> Self {
        Self(seed)
    }

    /// A number below this one, each as likely as the others. Below zero there is only zero.
    pub(super) fn below(&mut self, limit: usize) -> usize {
        // The number as a fraction of all there are, times the limit: what is left of the high half is
        // below it.
        let scaled = (u128::from(self.next()) * limit as u128) >> 64;
        usize::try_from(scaled).unwrap_or_default()
    }

    /// A number from nought up to one, which it never is.
    pub(super) fn fraction(&mut self) -> f64 {
        let half = u32::try_from(self.next() >> 32).unwrap_or_default();
        f64::from(half) / (f64::from(u32::MAX) + 1.0)
    }

    /// Any number at all.
    pub(super) const fn lot(&mut self) -> i64 {
        self.next().cast_signed()
    }

    /// One of these, or nothing if there are none.
    pub(super) fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        from.get(self.below(from.len()))
    }

    /// Puts these in any order, each as likely as the others.
    pub(super) fn shuffle<T>(&mut self, these: &mut [T]) {
        for last in (1..these.len()).rev() {
            these.swap(last, self.below(last + 1));
        }
    }

    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(STRIDE);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::Chance;

    /// The first numbers of the published generator, for the seed its author gives them for.
    #[test]
    fn the_numbers_are_those_of_the_published_generator() {
        let mut chance = Chance::from_seed(1_234_567);
        let numbers = [(); 3].map(|()| chance.next());
        let published = [
            6_457_827_717_110_365_317,
            3_203_168_211_198_807_973,
            9_817_491_932_198_370_423,
        ];
        assert_eq!(numbers, published);
    }

    #[test]
    fn everything_ends_up_everywhere() {
        let mut chance = Chance::from_seed(7);
        let mut seen = std::collections::BTreeMap::new();
        for _ in 0..6_000 {
            let mut these = [1, 2, 3];
            chance.shuffle(&mut these);
            *seen.entry(these).or_insert(0) += 1;
        }
        assert_eq!(seen.len(), 6);
        assert!(seen.values().all(|&times| times > 850), "{seen:?}");
    }

    #[test]
    fn everything_comes_up_and_nothing_else() {
        let mut chance = Chance::from_seed(7);
        let mut seen = [0_u32; 5];
        for _ in 0..5_000 {
            *seen.get_mut(chance.below(5)).unwrap_or(&mut 0) += 1;
        }
        assert_eq!(seen.iter().sum::<u32>(), 5_000);
        assert!(seen.iter().all(|&times| times > 850), "{seen:?}");
        assert_eq!(chance.below(0), 0);
        assert_eq!(chance.pick::<u8>(&[]), None);
    }
}
