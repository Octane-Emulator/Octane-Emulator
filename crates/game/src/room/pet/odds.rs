//! What comes of two pets that breed: a chance that goes by how far their parents have come.
//!
//! How far their young takes after which breed is spread like a bell around the parents' level, the wider the lower they
//! are.

use crate::room::chance::Chance;

/// The levels at which each kind of young ends, the commonest first.
const ENDS: [i32; 4] = [10, 15, 18, 20];

/// The bell around the parents' level: its middle and how wide it is.
fn bell(middle: f64) -> (f64, f64) {
    (middle, (20.0 - middle / 2.0) / 2.0)
}

/// How likely something is to be below a level.
fn below(level: i32, (middle, width): (f64, f64)) -> f64 {
    let away = f64::from(level) - middle;
    if away.abs() > 40.0 * width {
        return if away < 0.0 { 0.0 } else { 1.0 };
    }
    f64::midpoint(
        1.0,
        error_function(away / (width * std::f64::consts::SQRT_2)),
    )
}

/// The error function, by its series.
fn error_function(x: f64) -> f64 {
    let (mut term, mut sum, mut step) = (x, x, 0.0);
    while term.abs() > f64::EPSILON * sum.abs() && step < 500.0 {
        step += 1.0;
        term *= -x * x / step;
        sum += term / (2.0 * step + 1.0);
    }
    (sum * std::f64::consts::FRAC_2_SQRT_PI).clamp(-1.0, 1.0)
}

/// How many whole hundredths there are to a chance.
fn hundredths(chance: f64) -> i32 {
    let chance = chance * 100.0;
    (0..=100)
        .rev()
        .find(|&whole| f64::from(whole) <= chance)
        .unwrap_or(0)
}

/// How likely each kind of young is, in hundredths, the commonest first. They come to a hundred together.
#[must_use]
pub fn chances(levels: [i32; 2]) -> [i32; 4] {
    let [one, other] = levels.map(f64::from);
    let bell = bell(f64::midpoint(one, other));
    let mut sum = 0;
    let mut chances = ENDS.map(|end| {
        let chance = hundredths(below(end, bell)) - sum;
        sum += chance;
        chance
    });
    let left = 100 - sum;
    let [commonest, _, _, rarest] = &mut chances;
    if left > 0 {
        *commonest += left;
    } else {
        *rarest -= left;
    }
    chances
}

/// The breed of a young one, from one to twenty.
pub(super) fn breed(levels: [i32; 2], chance: &mut Chance) -> i32 {
    // The emulator counts in whole levels here, though it does not where it says how likely each kind is.
    let whole = levels.iter().sum::<i32>().div_euclid(2);
    let (middle, width) = bell(f64::from(whole));
    // Two numbers any as likely as the others make one that is spread like a bell.
    let far = (-2.0 * (1.0 - chance.fraction()).ln()).sqrt();
    let drawn = middle + width * far * (std::f64::consts::TAU * chance.fraction()).cos();
    (2..=20)
        .rev()
        .find(|&breed| drawn >= f64::from(breed) - 0.5)
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::{breed, chances};
    use crate::room::chance::Chance;

    #[test]
    fn the_chances_come_to_a_hundred() {
        for one in 1..=20 {
            for other in 1..=20 {
                let chances = chances([one, other]);
                assert_eq!(chances.iter().sum::<i32>(), 100, "{one} and {other}");
            }
        }
    }

    #[test]
    fn young_of_better_parents_are_rarer() {
        let mut chance = Chance::from_seed(3);
        let mut average = |level: i32| {
            let bred: i32 = (0..2_000).map(|_| breed([level; 2], &mut chance)).sum();
            f64::from(bred) / 2_000.0
        };
        let (low, high) = (average(1), average(20));
        assert!((4.0..9.0).contains(&low), "{low}");
        assert!((16.0..19.5).contains(&high), "{high}");
    }
}
