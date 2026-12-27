//! Which furniture changes how a horse looks, and how: its name says so.

use polaris_game::room::pet::{Attire, Saddle};

/// The horse, by the client's number for it.
const HORSE: &str = "15";

/// What a piece of furniture does to a horse, by its number and its name in the catalogue and what else the
/// catalogue says of it.
pub(crate) fn attire(article: i32, name: &str, look: &str) -> Option<Attire> {
    let name = name.to_lowercase();
    if name.starts_with("horse_saddle") {
        return Some(Attire::Saddle(saddle(article, &name, look)));
    }
    let number = || name.split('_').nth(2)?.parse::<i32>().ok();
    if name.starts_with("horse_dye") {
        return Some(Attire::Coat(number()?));
    }
    if name.starts_with("horse_hairdye") {
        let number = number()?;
        return Some(Attire::ManeColour(said(look).unwrap_or(match number {
            0 => -1,
            1 => 1,
            13..=17 => number + 68,
            _ => number.saturating_add(48),
        })));
    }
    if name.starts_with("horse_hairstyle") {
        let number = number()?;
        return Some(Attire::Mane(said(look).unwrap_or(match number {
            0 => -1,
            _ => number.saturating_add(100),
        })));
    }
    None
}

/// The number that a dye or a cut says itself: which animal it is for, on which layers, and the number for each.
fn said(look: &str) -> Option<i32> {
    let mut words = look.split_whitespace();
    let (animal, layers, numbers) = (words.next()?, words.next()?, words.next()?);
    let is_told = animal == HORSE && layers.contains(',');
    numbers.split(',').next()?.parse().ok().filter(|_| is_told)
}

/// The saddle a piece of furniture of this name is. It may say itself how it is drawn, in five
/// numbers: for which animal, on which layer, which part, in which colours, and how its rider sits.
pub(crate) fn saddle(article: i32, name: &str, look: &str) -> Saddle {
    /// The layer of a horse that a saddle is drawn on.
    const LAYER: i32 = 4;

    let but_the_animal = look.split_whitespace().skip(1);
    let numbers: Option<Vec<i32>> = but_the_animal.map(|word| word.parse().ok()).collect();
    let (part, palette, effect) = match numbers.as_deref() {
        Some(&[LAYER, part, palette, effect]) if part > 0 && palette >= 0 && effect > 0 => {
            (part, palette, effect)
        }
        _ if name.eq_ignore_ascii_case("horse_saddle2") => (10, 0, 103),
        _ => (9, 0, 77),
    };
    Saddle {
        article,
        part,
        palette,
        effect,
    }
}

#[cfg(test)]
mod tests {
    use polaris_game::room::pet::Attire;

    use super::{attire, saddle};

    #[test]
    fn a_saddle_says_itself_how_it_is_drawn() {
        let drawn = |name, look| {
            let saddle = saddle(1, name, look);
            (saddle.part, saddle.palette, saddle.effect)
        };
        assert_eq!(drawn("horse_saddle1", ""), (9, 0, 77));
        assert_eq!(drawn("Horse_Saddle2", ""), (10, 0, 103));
        assert_eq!(drawn("horse_saddle2", " 15 4  12 3 77 "), (12, 3, 77));
        for unclear in [
            "15 4 12 3",
            "15 4 12 3 77 1",
            "15 3 12 3 77",
            "15 4 0 3 77",
            "15 4 12 -1 77",
            "15 4 12 3 0",
            "15 4 x 3 77",
        ] {
            assert_eq!(drawn("horse_saddle2", unclear), (10, 0, 103), "{unclear:?}");
        }
    }

    #[test]
    fn furniture_for_horses_says_by_its_name_what_it_does() {
        let does = |name| attire(1, name, "");
        for (name, right) in [
            ("horse_dye_3", Attire::Coat(3)),
            ("Horse_Dye_18", Attire::Coat(18)),
            ("horse_hairdye_0", Attire::ManeColour(-1)),
            ("horse_hairdye_1", Attire::ManeColour(1)),
            ("horse_hairdye_12", Attire::ManeColour(60)),
            ("horse_hairdye_13", Attire::ManeColour(81)),
            ("horse_hairstyle_0", Attire::Mane(-1)),
            ("horse_hairstyle_4", Attire::Mane(104)),
        ] {
            assert_eq!(does(name), Some(right), "{name}");
        }
        for none in ["horse_dye", "horse_dye_x", "horse_hairdye_", "chair"] {
            assert_eq!(does(none), None, "{none}");
        }
        let told = |look| attire(1, "horse_hairdye_2", look);
        assert_eq!(told("15 2,3 7,8"), Some(Attire::ManeColour(7)));
        for unclear in ["14 2,3 7,8", "15 2 7", "15 2,3", "15 2,3 x"] {
            assert_eq!(told(unclear), Some(Attire::ManeColour(50)), "{unclear}");
        }
    }
}
