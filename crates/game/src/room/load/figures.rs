//! What a crowd looks like, of which no two look the same.
//!
//! Clients draw each figure once and keep it. A crowd of people who look alike says nothing of how they hold up.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::room::chance::Chance;
use crate::room::profile::Gender;

const SKIN: [u16; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
const HAIR_COLOURS: [u16; 13] = [31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 42, 45, 61];
const CLOTH_COLOURS: [u16; 25] = [
    62, 63, 64, 66, 68, 70, 72, 73, 74, 76, 78, 80, 82, 84, 85, 88, 90, 91, 92, 96, 100, 102, 104,
    106, 110,
];

const HATS: [u16; 10] = [1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010];
const WAIST: [u16; 9] = [2001, 2002, 2003, 2004, 2005, 2006, 2007, 2008, 2009];
const EYEWEAR: [u16; 6] = [1401, 1402, 1403, 1404, 1405, 1406];
const FACE: [u16; 6] = [1201, 1202, 1203, 1204, 1205, 1206];

/// What not everybody wears: the part, how many go without for each who has it, one included, and what there is.
const EXTRAS: [(&str, usize, &[u16]); 4] = [
    ("ha", 4, &HATS),
    ("wa", 5, &WAIST),
    ("ea", 5, &EYEWEAR),
    ("fa", 8, &FACE),
];

/// What everybody wears: the part, what there is, and in which colours.
type Wardrobe = [(&'static str, &'static [u16], &'static [u16]); 5];

const FOR_MEN: Wardrobe = [
    ("hd", &[180, 185, 190, 195, 200, 205], &SKIN),
    (
        "hr",
        &[100, 105, 110, 115, 125, 135, 145, 155, 165, 170],
        &HAIR_COLOURS,
    ),
    (
        "ch",
        &[210, 215, 220, 225, 230, 235, 240, 245, 250, 255],
        &CLOTH_COLOURS,
    ),
    ("lg", &[270, 275, 280, 285, 290], &CLOTH_COLOURS),
    ("sh", &[290, 295, 300, 305], &CLOTH_COLOURS),
];

const FOR_WOMEN: Wardrobe = [
    ("hd", &[600, 605, 610, 615, 620, 625], &SKIN),
    (
        "hr",
        &[500, 505, 510, 515, 520, 525, 530, 535, 540, 545],
        &HAIR_COLOURS,
    ),
    (
        "ch",
        &[630, 635, 640, 645, 650, 655, 660, 665, 670, 675],
        &CLOTH_COLOURS,
    ),
    ("lg", &[695, 700, 705, 710, 715, 716, 720], &CLOTH_COLOURS),
    ("sh", &[725, 730, 735, 740], &CLOTH_COLOURS),
];

/// Somebody of a crowd.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) figure: String,
    pub(super) gender: Gender,
}

/// How often it is tried for each before there is nothing more to be found.
const TRIES: usize = 50;

/// So many who look different.
pub(super) fn different(count: usize, chance: &mut Chance) -> Vec<Look> {
    let mut seen = HashSet::new();
    let looks = (0..count.saturating_mul(TRIES)).map(|_| any(chance));
    let looks = looks.filter(|look| seen.insert(look.figure.clone()));
    looks.take(count).collect()
}

fn any(chance: &mut Chance) -> Look {
    let is_man = chance.below(2) == 0;
    let mut figure = String::new();
    let mut wear = |part: &str, sets: &[u16], colours: &[u16], chance: &mut Chance| {
        let set = chance.pick(sets).copied().unwrap_or_default();
        let colour = chance.pick(colours).copied().unwrap_or_default();
        let dot = if figure.is_empty() { "" } else { "." };
        // There is always room for more of a text.
        let _ = write!(figure, "{dot}{part}-{set}-{colour}");
    };
    for (part, sets, colours) in if is_man { FOR_MEN } else { FOR_WOMEN } {
        wear(part, sets, colours, chance);
    }
    for (part, one_in, sets) in EXTRAS {
        if chance.below(one_in) == 0 {
            wear(part, sets, &CLOTH_COLOURS, chance);
        }
    }
    Look {
        figure,
        gender: if is_man { Gender::Male } else { Gender::Female },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Chance, Gender, different};

    #[test]
    fn no_two_of_a_crowd_look_the_same() {
        let looks = different(2000, &mut Chance::from_seed(1));
        let figures: HashSet<_> = looks.iter().map(|look| &look.figure).collect();
        assert_eq!((looks.len(), figures.len()), (2000, 2000));
    }

    #[test]
    fn everybody_wears_what_there_is_for_them() {
        for look in different(500, &mut Chance::from_seed(2)) {
            let parts: Vec<_> = look.figure.split('.').collect();
            let names: Vec<_> = parts.iter().filter_map(|part| part.get(..2)).collect();
            let (always, sometimes) = names.split_at(5);
            assert_eq!(always, ["hd", "hr", "ch", "lg", "sh"]);
            let order = ["ha", "wa", "ea", "fa"];
            let extras: Vec<_> = order.iter().filter(|p| sometimes.contains(p)).collect();
            assert_eq!(extras.len(), sometimes.len(), "{}", look.figure);
            let head = parts.first().and_then(|part| part.split('-').nth(1));
            let head = head.and_then(|set| set.parse::<u16>().ok());
            let is_man = look.gender == Gender::Male;
            assert_eq!(head.map(|set| set < 600), Some(is_man));
        }
    }
}
