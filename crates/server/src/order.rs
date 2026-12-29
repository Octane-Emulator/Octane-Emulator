//! In which order the emulator comes by things it keeps by number.
//!
//! It goes through its hash maps, and what comes of a page depends on whether the page above it has
//! had its turn. That order is not left to chance: it follows from the numbers and how many there
//! are.

/// The numbers in the order of a map that they were put in one by one, in the order given.
pub(crate) fn put(numbers: Vec<i32>) -> Vec<i32> {
    put_in(numbers, 16)
}

/// The same for a map that was made with so many places.
pub(crate) fn put_in(mut numbers: Vec<i32>, mut places: usize) -> Vec<i32> {
    // It doubles once three quarters of the places are taken.
    while numbers.len().saturating_mul(4) > places.saturating_mul(3) {
        places = places.saturating_mul(2);
    }
    numbers.sort_by_key(|&number| place(number, places));
    numbers
}

/// The same for a map that was made at once, of all that is in another.
pub(crate) fn copied(numbers: Vec<i32>) -> Vec<i32> {
    let mut numbers = put(numbers);
    let wanted = numbers.len().saturating_mul(4).div_ceil(3).max(1);
    let places = wanted.checked_next_power_of_two().unwrap_or(wanted);
    numbers.sort_by_key(|&number| place(number, places));
    numbers
}

/// In which order the emulator comes by things that it has these numbers for, of which some can be the same.
/// What comes out is the place of each in what was given.
pub(crate) fn places_of(hashes: Vec<i32>) -> Vec<usize> {
    places_among(hashes, 16)
}

/// The same for a map that was made with so many places, which is a power of two.
pub(crate) fn places_among(hashes: Vec<i32>, mut places: usize) -> Vec<usize> {
    while hashes.len().saturating_mul(4) > places.saturating_mul(3) {
        places = places.saturating_mul(2);
    }
    let mut all: Vec<(usize, i32)> = hashes.into_iter().enumerate().collect();
    all.sort_by_key(|&(_, hash)| place(hash, places));
    all.into_iter().map(|(at, _)| at).collect()
}

/// The number that the emulator puts a text in its maps by.
pub(crate) fn hash_of(text: &str) -> i32 {
    let letters = text.encode_utf16().map(i32::from);
    letters.fold(0, |hash: i32, letter| {
        hash.wrapping_mul(31).wrapping_add(letter)
    })
}

/// Where a map with so many places has a number.
fn place(number: i32, places: usize) -> usize {
    let bits = number.cast_unsigned();
    let hash = usize::try_from(bits ^ (bits >> 16)).unwrap_or(usize::MAX);
    hash & places.saturating_sub(1)
}

/// A map of offers as the emulator has one for each page. What is on the same place of a page comes in
/// the order of this.
#[derive(Debug, Clone)]
pub(crate) struct Slots {
    /// What is in each place, or 0.
    slots: Vec<i32>,
    count: usize,
}

impl Default for Slots {
    fn default() -> Self {
        Self {
            slots: vec![0; 32],
            count: 0,
        }
    }
}

impl Slots {
    /// Puts a number in, which is not 0.
    pub(crate) fn put(&mut self, number: i32) {
        let Some(slot) = self.slot_for(number) else {
            return;
        };
        if let Some(slot) = self.slots.get_mut(slot) {
            *slot = number;
        }
        let is_full = self.count >= three_quarters(self.slots.len());
        self.count = self.count.saturating_add(1);
        if is_full {
            self.grow(places_for(self.count.saturating_add(1)));
        }
    }

    /// Puts all of another in, as they come out of it.
    pub(crate) fn put_all(&mut self, others: &[i32]) {
        let places = places_for(self.count.saturating_add(others.len()));
        if places > self.slots.len() {
            self.grow(places);
        }
        for &number in others {
            self.put(number);
        }
    }

    /// What is in it, as the emulator goes through it.
    pub(crate) fn all(&self) -> Vec<i32> {
        let slots = self.slots.iter().rev().copied();
        slots.filter(|&number| number != 0).collect()
    }

    /// The free place that a number goes to, unless it is there already.
    fn slot_for(&self, number: i32) -> Option<usize> {
        let mask = self.slots.len().saturating_sub(1);
        let spread = number.cast_unsigned().wrapping_mul(0x9E37_79B9);
        let mut slot = usize::try_from(spread ^ (spread >> 16)).ok()? & mask;
        loop {
            match self.slots.get(slot) {
                Some(0) => return Some(slot),
                Some(&other) if other != number => slot = slot.saturating_add(1) & mask,
                _ => return None,
            }
        }
    }

    fn grow(&mut self, places: usize) {
        let numbers = self.all();
        self.slots = vec![0; places];
        for number in numbers {
            if let Some(slot) = self.slot_for(number)
                && let Some(slot) = self.slots.get_mut(slot)
            {
                *slot = number;
            }
        }
    }
}

const fn three_quarters(places: usize) -> usize {
    places.saturating_mul(3).div_ceil(4)
}

/// How many places a map of offers has for so many.
fn places_for(count: usize) -> usize {
    let wanted = count.saturating_mul(4).div_ceil(3).max(2);
    wanted.checked_next_power_of_two().unwrap_or(wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_beyond_the_places_starts_over() {
        assert_eq!(put(vec![3, 17, 1, -1, 16]), [-1, 16, 17, 1, 3]);
    }

    #[test]
    fn a_map_grows_with_what_is_in_it() {
        // Thirteen do not fit in sixteen places, so there are thirty-two and 17 comes last.
        let numbers = (1..=12).chain([17]).collect();
        assert_eq!(put(numbers), (1..=12).chain([17]).collect::<Vec<_>>());
    }

    #[test]
    fn a_copy_of_a_few_has_fewer_places() {
        assert_eq!(copied(vec![188, 187, 3]), [188, 3, 187]);
    }

    #[test]
    fn offers_come_out_as_the_emulator_goes_through_them() {
        let mut slots = Slots::default();
        for number in 1..=26 {
            slots.put(number);
            slots.put(number);
        }
        let mut all = slots.all();
        assert_ne!(all, (1..=26).collect::<Vec<_>>());
        all.sort_unstable();
        assert_eq!(all, (1..=26).collect::<Vec<_>>());
    }
}
