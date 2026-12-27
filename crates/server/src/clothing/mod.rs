//! Clothing that is sold as furniture, and is in somebody's wardrobe once they have used that up.
//!
//! A figure is made of sets, and each has a number. Some of these nobody may wear before they have a piece of
//! furniture that holds them, which the emulator's table `catalog_clothing` lists by the name of that.

pub mod packet;
pub(crate) mod table;

use std::collections::{HashMap, HashSet};

/// The longest name and the longest list of sets there is room for.
const LONGEST: usize = 75;

/// Some clothing there is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cloth {
    /// Its number.
    pub id: i32,
    /// What the furniture is called that holds it.
    pub name: String,
    /// The sets it is made of.
    pub sets: Vec<i32>,
}

/// All of it, by its numbers.
#[derive(Debug, Clone, Default)]
pub struct Clothing {
    all: Vec<Cloth>,
    /// Where each is by its name, in small letters.
    by_name: HashMap<String, usize>,
}

impl FromIterator<Cloth> for Clothing {
    fn from_iter<T: IntoIterator<Item = Cloth>>(all: T) -> Self {
        let mut all: Vec<Cloth> = all.into_iter().collect();
        all.sort_by_key(|cloth| cloth.id);
        let mut by_name = HashMap::new();
        for (place, cloth) in all.iter().enumerate() {
            by_name.entry(cloth.name.to_lowercase()).or_insert(place);
        }
        Self { all, by_name }
    }
}

impl Clothing {
    /// What a piece of furniture of this name holds.
    #[must_use]
    pub fn in_furniture(&self, name: &str) -> Option<&Cloth> {
        self.all.get(*self.by_name.get(&name.to_lowercase())?)
    }

    /// The clothing of this number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Cloth> {
        let place = self.all.binary_search_by_key(&id, |cloth| cloth.id).ok()?;
        self.all.get(place)
    }

    /// All there is.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Cloth> {
        self.all.iter()
    }
}

/// The sets a piece of furniture says it holds, as they are written down, if it says so and one of them is any.
#[must_use]
pub fn sets_in(details: &str) -> Option<String> {
    let sets: String = details.split_ascii_whitespace().collect();
    let is_number = |set: &str| !set.is_empty() && set.bytes().all(|byte| byte.is_ascii_digit());
    let is_list = sets.len() <= LONGEST && sets.split(',').all(is_number);
    let is_any = sets.bytes().any(|byte| byte != b'0' && byte != b',');
    (is_list && is_any).then_some(sets)
}

/// What is to be written into the list of clothing, as furniture says more than it does.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Additions {
    /// Clothing that is not in it: its name, and its sets.
    pub missing: Vec<(String, String)>,
    /// Clothing that has no sets there: its name, and which these are.
    pub empty: Vec<(String, String)>,
}

/// Compares what furniture holds with the list: each time a name, and the sets.
#[must_use]
pub fn additions(furniture: &[(String, String)], listed: &[(String, String)]) -> Additions {
    let plain = |name: &str| name.trim().to_lowercase();
    let mut held: HashMap<String, String> = HashMap::new();
    let mut known: HashSet<String> = listed.iter().map(|(name, _)| plain(name)).collect();
    let mut found = Additions::default();
    for (name, details) in furniture {
        let Some(sets) = sets_in(details) else {
            continue;
        };
        held.entry(plain(name)).or_insert_with(|| sets.clone());
        let name = name.trim();
        let fits = !name.is_empty() && name.chars().count() <= LONGEST;
        if fits && known.insert(plain(name)) {
            found.missing.push((name.to_owned(), sets));
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for (name, sets) in listed {
        let is_first = seen.insert(name);
        if is_first
            && sets_in(sets).is_none()
            && let Some(sets) = held.get(&plain(name))
        {
            found.empty.push((name.clone(), sets.clone()));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        let own = |&(one, other): &(&str, &str)| (one.to_owned(), other.to_owned());
        pairs.iter().map(own).collect()
    }

    #[test]
    fn sets_are_numbers_with_commas_between_them() {
        assert_eq!(
            sets_in(" 3359, 3360 ,3361").as_deref(),
            Some("3359,3360,3361")
        );
        for none in ["", "0", "0,00", "3359,", "12 a", "-3", &"1".repeat(76)] {
            assert_eq!(sets_in(none), None, "{none}");
        }
    }

    #[test]
    fn the_list_gets_what_only_furniture_says() {
        let furniture = pairs(&[
            ("clothing_hat", "12"),
            ("clothing_HAT", "13"),
            ("clothing_coat", "14,15"),
            ("clothing_shoe", "16"),
            ("clothing_none", "0"),
        ]);
        let listed = pairs(&[("Clothing_Coat ", "0"), ("clothing_shoe", "99")]);
        let found = additions(&furniture, &listed);
        assert_eq!(found.missing, pairs(&[("clothing_hat", "12")]));
        assert_eq!(found.empty, pairs(&[("Clothing_Coat ", "14,15")]));
    }

    #[test]
    fn clothing_is_found_however_its_name_is_written() {
        let cloth = |id, name: &str| Cloth {
            id,
            name: name.to_owned(),
            sets: vec![id],
        };
        let clothing: Clothing = [cloth(7, "hat"), cloth(3, "Hat")].into_iter().collect();
        assert_eq!(clothing.in_furniture("HAT").map(|cloth| cloth.id), Some(3));
        assert_eq!(clothing.get(7).map(|cloth| &cloth.name[..]), Some("hat"));
        assert_eq!(
            (clothing.get(4), clothing.in_furniture("coat")),
            (None, None)
        );
    }
}
