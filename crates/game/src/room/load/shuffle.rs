//! The order something is gone through in, which is the same for the same number in the emulator.
//!
//! Whoever measures gives a number with what they want, and gets the same room for it each time. For it to be the one
//! they had before, chance has to be Java's.

const MULTIPLIER: u64 = 0x5_DEEC_E66D;
const MASK: u64 = (1 << 48) - 1;

/// Java's own chance.
struct Random(u64);

impl Random {
    const fn new(seed: i64) -> Self {
        Self((seed.cast_unsigned() ^ MULTIPLIER) & MASK)
    }

    /// The next 31 bits.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        self.0 >> 17
    }

    /// A number below this one.
    fn below(&mut self, limit: u64) -> u64 {
        if limit.is_power_of_two() {
            return (limit * self.next()) >> 31;
        }
        loop {
            let bits = self.next();
            let number = bits.checked_rem(limit).unwrap_or_default();
            // The last numbers there are would come up less often than the others.
            if bits - number + (limit - 1) < 1 << 31 {
                return number;
            }
        }
    }
}

/// Puts these in the order that belongs to a number.
pub(super) fn shuffle<T>(these: &mut [T], seed: i64) {
    let mut random = Random::new(seed);
    for last in (1..these.len()).rev() {
        let limit = u64::try_from(last).unwrap_or(u64::MAX).saturating_add(1);
        let other = usize::try_from(random.below(limit)).unwrap_or_default();
        these.swap(last, other);
    }
}

#[cfg(test)]
mod tests {
    use super::shuffle;

    /// What `Collections.shuffle` makes of the numbers up to twenty.
    #[test]
    fn the_order_is_java_s() {
        let order = |seed| {
            let mut numbers: Vec<u8> = (0..20).collect();
            shuffle(&mut numbers, seed);
            numbers
        };
        let of_nought = [
            6, 1, 15, 17, 4, 18, 12, 11, 14, 7, 19, 3, 16, 9, 8, 10, 2, 13, 5, 0,
        ];
        assert_eq!(order(0), of_nought);
        assert_eq!(order(i64::MIN), of_nought);
        assert_eq!(
            order(42),
            [
                15, 16, 14, 13, 5, 11, 17, 18, 8, 2, 6, 7, 3, 1, 19, 4, 12, 0, 9, 10
            ]
        );
        assert_eq!(
            order(-7),
            [
                15, 1, 0, 18, 6, 13, 17, 11, 5, 7, 4, 12, 9, 3, 19, 8, 14, 16, 10, 2
            ]
        );
        assert_eq!(
            order(-4_942_790_177_534_073_071),
            [
                6, 18, 15, 3, 19, 9, 0, 14, 8, 7, 10, 1, 5, 16, 2, 13, 4, 12, 17, 11
            ]
        );
    }
}
