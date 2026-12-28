//! Boxes with a pet in them, and seeds that one grows from.

/// A pet that is not in the hotel before somebody opens the box it is in, and says what it is called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parcel {
    /// What kind of animal it is, by its number.
    pub species: i32,
    /// Its breed, by the client's number, if it is not any.
    pub breed: Option<i32>,
    /// What the piece is called that it lies in once the box is open.
    pub nest: Option<String>,
    /// Whether using the box asks for a name.
    pub opens: bool,
    /// Whether the state of the box may say which pet of its kind is in it.
    pub says_which: bool,
}

/// The pet the state of a box says is in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure {
    /// What kind of animal it is, by its number.
    pub species: i32,
    /// Its breed, by the client's number.
    pub breed: i32,
    /// Its colour: six figures.
    pub colour: String,
}

/// Boxes with nothing said about them but what they are called: which animal is in it, and of which breed.
const BOXES: [(&str, i32, Option<i32>); 8] = [
    ("val11_present", 11, None),
    ("gnome_box", 26, None),
    ("leprechaun_box", 27, None),
    ("velociraptor_egg", 34, None),
    ("pterosaur_egg", 33, None),
    ("petbox_epic", 32, None),
    ("cowbox", 35, None),
    ("cowbox_gold", 35, Some(28)),
];

/// Crates with a cursed dragon in them, and its breed.
const CURSED: [(&str, i32); 2] = [("drago_cursed_1_package", 0), ("drago_cursed_2_package", 1)];

/// The kind of animal that is.
const CURSED_DRAGON: i32 = 37;

/// What is in a box, and what that lies in afterwards, where the catalogue does not say it of these.
const NESTS: [(&str, i32, &str); 7] = [
    ("newbie_present", 1, "newbie_nest"),
    ("newbie_present_2014", 1, "newbie_nest"),
    ("newbie_cat_package", 1, "newbie_nest"),
    ("newbie_crocodile_package", 2, "waterbowl*2"),
    ("nest_with_egg", 8, "nest_chick"),
    ("newbie_bronze_cave_dragon_package", 12, "nest_dragon"),
    ("nest_with_statue", 14, "nest_monkey"),
];

impl Parcel {
    /// The box an animal of this kind is given away in, if there is one for it.
    #[must_use]
    pub fn for_gift_of(species: i32) -> Option<&'static str> {
        let known = NESTS.iter().find(|&&(_, inside, _)| inside == species);
        known.map(|&(name, ..)| name)
    }

    /// The box that a piece of this name is, of which the catalogue says this besides.
    #[must_use]
    pub fn of(name: &str, details: &str) -> Option<Self> {
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        let nest = described(details).or_else(|| {
            let known = NESTS.iter().find(|&&(other, ..)| is(other));
            known.map(|&(_, species, nest)| (species, nest.to_owned()))
        });
        if let Some(&(plain, species, breed)) = BOXES.iter().find(|&&(other, ..)| is(other)) {
            return Some(Self {
                species,
                breed,
                nest: None,
                // This is told by the exact name, and otherwise by what is said of it.
                opens: name == plain || nest.is_some(),
                says_which: name != plain,
            });
        }
        if let Some(&(_, breed)) = CURSED.iter().find(|&&(other, _)| is(other)) {
            return Some(Self {
                species: CURSED_DRAGON,
                breed: Some(breed),
                nest: None,
                opens: nest.is_some(),
                says_which: true,
            });
        }
        nest.map(|(species, nest)| Self {
            species,
            breed: None,
            nest: Some(nest),
            opens: true,
            says_which: true,
        })
    }

    /// The pet in a box in this state, if that says which.
    #[must_use]
    pub fn figure(&self, state: &str) -> Option<Figure> {
        let [species, breed, colour] = *state.split_ascii_whitespace().collect::<Vec<_>>() else {
            return None;
        };
        let (species, breed): (i32, i32) = (species.parse().ok()?, breed.parse().ok()?);
        let is_colour = colour.len() == 6 && colour.bytes().all(|sign| sign.is_ascii_hexdigit());
        let is_it = self.says_which && species == self.species && breed >= 0 && is_colour;
        is_it.then(|| Figure {
            species,
            breed,
            colour: colour.to_uppercase(),
        })
    }
}

/// Reads what the catalogue says of a box: the kind of animal, and what it lies in.
fn described(details: &str) -> Option<(i32, String)> {
    let mut parts = details.split_ascii_whitespace();
    let species: i32 = parts.next()?.parse().ok()?;
    let nest = parts.next()?;
    let begins = nest.starts_with(|sign: char| sign.is_ascii_alphabetic() || sign == '_');
    let goes_on = |sign: char| sign.is_ascii_alphanumeric() || sign == '_' || sign == '*';
    (species >= 0 && begins && nest.chars().all(goes_on)).then(|| (species, nest.to_owned()))
}

/// How rare the plant is that grows from a seed in this state, from 0. `None` when that is not known yet.
#[must_use]
pub fn rarity(state: &str) -> Option<i32> {
    let rarity = state.trim().parse::<i32>().ok()?.saturating_sub(1);
    (rarity >= 0).then_some(rarity)
}

/// The state of a seed nobody knew that of. `luck` is any number: seeds with the same are as rare.
#[must_use]
pub fn seeded(name: &str, luck: u64) -> String {
    let luck = luck.checked_rem(66).unwrap_or(0);
    let first: u64 = if name.contains("rare") { 8 } else { 1 };
    let mut most = 0;
    let found = (first..11).find(|level| {
        most += 11_u64.saturating_sub(*level);
        luck <= most
    });
    found.unwrap_or(10).to_string()
}

#[cfg(test)]
mod tests {
    use super::seeded;

    #[test]
    fn rare_seeds_are_rarer() {
        let all = |name: &str| -> Vec<String> { (0..66).map(|luck| seeded(name, luck)).collect() };
        let common = all("mnstr_seed");
        let count = |of: &[String], level: &str| of.iter().filter(|one| *one == level).count();
        assert_eq!((count(&common, "1"), count(&common, "10")), (11, 11));
        let rare = all("mnstr_seed_rare");
        assert_eq!((count(&rare, "8"), count(&rare, "9")), (4, 2));
        assert_eq!(count(&rare, "10"), 60);
    }
}
