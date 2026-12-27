//! What somebody gets for nothing who buys many of the same at once.

/// How many of the same anybody may buy at once, whatever the hotel says.
const MOST_AT_ONCE: i32 = 1000;

/// How much is given away with how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discount {
    /// How many of the same may be bought at once.
    pub most: i32,
    /// How many make a batch.
    pub batch: i32,
    /// How many are free in each batch.
    pub free_in_batch: i32,
    /// How many batches it takes before there is one free for every further batch.
    pub batches_for_bonus: i32,
    /// From how many on there is one more free, for each of these.
    pub thresholds: Vec<i32>,
}

impl Default for Discount {
    fn default() -> Self {
        Self {
            most: 100,
            batch: 6,
            free_in_batch: 1,
            batches_for_bonus: 1,
            thresholds: vec![40, 99],
        }
    }
}

impl Discount {
    /// The same within what makes sense.
    #[must_use]
    pub fn sound(self) -> Self {
        let batch = self.batch.clamp(0, MOST_AT_ONCE);
        let mut thresholds = self.thresholds;
        thresholds.retain(|threshold| (1..=MOST_AT_ONCE).contains(threshold));
        thresholds.sort_unstable();
        thresholds.dedup();
        Self {
            most: self.most.clamp(1, MOST_AT_ONCE),
            batch,
            free_in_batch: self.free_in_batch.clamp(0, batch.saturating_sub(1).max(0)),
            batches_for_bonus: self.batches_for_bonus.clamp(0, MOST_AT_ONCE),
            thresholds,
        }
    }

    /// How many of this many are to be paid for.
    #[must_use]
    pub fn payable(&self, amount: i32) -> i32 {
        amount.saturating_sub(self.free(amount)).max(0)
    }

    fn free(&self, amount: i32) -> i32 {
        let (Some(batches), Some(rest)) = (
            amount.checked_div(self.batch),
            amount.checked_rem(self.batch),
        ) else {
            return 0;
        };
        if amount <= 0 || self.batch < 0 {
            return 0;
        }
        let mut free = batches.saturating_mul(self.free_in_batch);
        if batches >= self.batches_for_bonus {
            if rest == self.batch.saturating_sub(1) {
                free = free.saturating_add(1);
            }
            free = free.saturating_add(batches.saturating_sub(self.batches_for_bonus));
        }
        for &threshold in &self.thresholds {
            if amount >= threshold {
                free = free.saturating_add(1);
            }
        }
        free.min(amount)
    }

    /// The thresholds in a setting, which has them with a semicolon or a comma between them. `None`
    /// when there is something in it and none of it is a number.
    #[must_use]
    pub fn thresholds(text: &str) -> Option<Vec<i32>> {
        let thresholds: Vec<i32> = text
            .split([';', ','])
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        (text.trim().is_empty() || !thresholds.is_empty()).then_some(thresholds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_in_six_is_free_and_more_of_many() {
        let discount = Discount::default();
        let free = [1, 5, 6, 11, 12, 40, 99, 100].map(|amount| amount - discount.payable(amount));
        assert_eq!(free, [0, 0, 1, 2, 3, 12, 33, 33]);
    }

    #[test]
    fn a_hotel_that_gives_nothing_away_has_no_batches() {
        let discount = Discount {
            batch: 0,
            thresholds: Vec::new(),
            ..Discount::default()
        };
        assert_eq!(discount.sound().payable(50), 50);
    }

    #[test]
    fn what_makes_no_sense_is_put_right() {
        let discount = Discount {
            most: 5000,
            batch: 3,
            free_in_batch: 9,
            batches_for_bonus: -1,
            thresholds: vec![40, 0, 7, 40, 1001],
        };
        let sound = Discount {
            most: 1000,
            batch: 3,
            free_in_batch: 2,
            batches_for_bonus: 0,
            thresholds: vec![7, 40],
        };
        assert_eq!(discount.sound(), sound);
    }

    #[test]
    fn thresholds_that_are_no_numbers_are_left_out() {
        assert_eq!(Discount::thresholds("40; x,99"), Some(vec![40, 99]));
        assert_eq!(Discount::thresholds(" "), Some(vec![]));
        assert_eq!(Discount::thresholds("many"), None);
    }
}
