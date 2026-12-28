//! What grows from the seed of a monster plant.

use polaris_game::room::pet::{BODIES, HUES, LIVES_FOR, MonsterPlant};

/// How finely luck is cut that is weighed.
const PARTS: i32 = 1_000_000;

/// How many noses, eyes and mouths there are.
const FACES: i32 = 12;

/// Decides what grows from a seed in this state, planted now. `below` says any number below another.
#[must_use]
pub fn sprouting(state: &str, now: i64, below: &mut impl FnMut(i32) -> i32) -> MonsterPlant {
    let rarity = state
        .trim()
        .parse::<i32>()
        .map_or(0, |state| state.saturating_sub(1));
    let body = pick(BODIES.len(), rarity, below).saturating_add(1);
    let hue = pick(HUES.len(), rarity, below);
    let hues = i32::try_from(HUES.len()).unwrap_or(i32::MAX);
    let mut part = || [below(FACES).saturating_add(1), below(hues)];
    MonsterPlant {
        body,
        hue,
        nose: part(),
        eyes: part(),
        mouth: part(),
        dies_at: now.saturating_add(LIVES_FOR),
        may_breed: true,
        is_public: false,
        has_died: false,
        stage: 0,
    }
}

/// Any of so many, in their order. A rarer seed skips some of the first, and the first are likelier.
fn pick(count: usize, rarity: i32, below: &mut impl FnMut(i32) -> i32) -> i32 {
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    let least = i64::from(rarity.saturating_sub(1).max(0));
    let (luck, parts) = (i64::from(below(PARTS)), i64::from(PARTS));
    let past = count
        .saturating_sub(least)
        .saturating_mul(luck.saturating_mul(luck))
        .checked_div_euclid(parts.saturating_mul(parts));
    let picked = least.saturating_add(past.unwrap_or(0));
    let picked = picked.clamp(0, count.saturating_sub(1).max(0));
    i32::try_from(picked).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_seeds_grow_into_rare_plants() {
        let mut lowest = |_| 0;
        let mut highest = |limit| limit - 1;
        let of = |state: &str, below: &mut dyn FnMut(i32) -> i32| {
            let plant = sprouting(state, 100, &mut |limit| below(limit));
            (plant.body, plant.hue, plant.nose, plant.dies_at)
        };
        assert_eq!(of("1", &mut lowest), (1, 0, [1, 0], 259_300));
        assert_eq!(of("1", &mut highest), (12, 10, [12, 10], 259_300));
        assert_eq!(of("8", &mut lowest), (7, 6, [1, 0], 259_300));
        assert_eq!(of("50", &mut lowest), (12, 10, [1, 0], 259_300));
        assert_eq!(of("", &mut lowest), (1, 0, [1, 0], 259_300));
    }

    #[test]
    fn half_the_luck_is_a_quarter_of_the_way() {
        let mut half = |limit| {
            if limit == PARTS {
                PARTS.div_euclid(2)
            } else {
                0
            }
        };
        assert_eq!(sprouting("1", 0, &mut half).body, 4);
        assert_eq!(sprouting("5", 0, &mut half).hue, 5);
    }
}
