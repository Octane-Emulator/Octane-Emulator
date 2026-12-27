//! What is in a box with a pet in it, once somebody opens it.

use polaris_game::furniture::Parcel;

use super::Fauna;

/// Somebody small in clothes, a gnome or a leprechaun.
const GNOME: i32 = 26;
const LEPRECHAUN: i32 = 27;

/// What a leprechaun wears.
const LEPRECHAUN_LOOKS: &str = "5 0 -1 0 1 102 19 2 201 27 3 302 23 4 401 27";

/// The skins a gnome may have.
const SKINS: [i32; 4] = [0, 1, 6, 7];

/// How many colours there are for what a gnome wears, and which of them only leprechauns do.
const COLOURS: i32 = 34;
const GREENS: [i32; 2] = [19, 27];

const COLOURLESS: &str = "FFFFFF";

/// A pet that is about to be in the hotel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newborn {
    /// What kind of animal it is, by its number.
    pub species: i32,
    /// Its breed, by the client's number.
    pub breed: i32,
    /// Its colour.
    pub colour: String,
    /// What it wears, if it is somebody small.
    pub looks: Option<String>,
}

/// A box somebody opens, and what they get for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacking {
    /// The box.
    pub item: i32,
    /// Whose it is.
    pub owner: i32,
    /// What the pet is called.
    pub name: String,
    /// The pet.
    pub pet: Newborn,
    /// What it lies in, by its number in the catalogue.
    pub nest: Option<i32>,
    /// What time it is, in seconds since 1970.
    pub now: i64,
}

impl Newborn {
    /// Decides what is in a box in this state. `None` when the hotel does not know such animals. `below` says any
    /// number below another.
    #[must_use]
    pub fn of(
        parcel: &Parcel,
        state: &str,
        fauna: &Fauna,
        below: &mut impl FnMut(i32) -> i32,
    ) -> Option<Self> {
        let looks = match parcel.species {
            GNOME => Some(gnome(below)),
            LEPRECHAUN => Some(LEPRECHAUN_LOOKS.to_owned()),
            _ => None,
        };
        if looks.is_none() && !fauna.knows(parcel.species) {
            return None;
        }
        // Only a box with something to lie in may say which it is.
        let figure = parcel.nest.as_ref().and_then(|_| parcel.figure(state));
        let known = figure.as_ref().map(|figure| figure.breed);
        let breed = match known.or(parcel.breed) {
            Some(breed) => breed,
            None if looks.is_some() => 0,
            None => {
                let breeds = fauna.breeds(parcel.species).count();
                below(i32::try_from(breeds).unwrap_or(i32::MAX).saturating_add(1))
            }
        };
        Some(Self {
            species: parcel.species,
            breed,
            colour: figure.map_or_else(|| COLOURLESS.to_owned(), |figure| figure.colour),
            looks,
        })
    }
}

/// What a gnome wears: any skin, and of all else any there is.
fn gnome(below: &mut impl FnMut(i32) -> i32) -> String {
    let skin = usize::try_from(below(4)).ok();
    let skin = skin.and_then(|skin| SKINS.get(skin)).unwrap_or(&0);
    let (coat, in_coat) = (below(2).saturating_add(1), colour(below));
    let in_trousers = colour(below);
    let (shoes, in_shoes) = (below(2).saturating_add(1), colour(below));
    let (hat, in_hat) = (below(2), colour(below));
    format!(
        "5 0 -1 {skin} 1 10{coat} {in_coat} 2 201 {in_trousers} 3 30{shoes} {in_shoes} 4 40{hat} {in_hat}"
    )
}

/// Any colour but those only leprechauns wear.
fn colour(below: &mut impl FnMut(i32) -> i32) -> i32 {
    let any = below(COLOURS.saturating_sub(2));
    let past = |any: i32, &green: &i32| any.saturating_add(i32::from(any >= green));
    GREENS.iter().fold(any, past)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_gnome_wears_green() {
        let (mut lowest, mut highest) = (|_| 0, |limit| limit - 1);
        assert_eq!(
            gnome(&mut lowest),
            "5 0 -1 0 1 101 0 2 201 0 3 301 0 4 400 0"
        );
        assert_eq!(
            gnome(&mut highest),
            "5 0 -1 7 1 102 33 2 201 33 3 302 33 4 401 33"
        );
        for (any, right) in [(18, "18"), (19, "20"), (25, "26"), (26, "28")] {
            let mut below = |limit| if limit == 32 { any } else { 0 };
            assert_eq!(gnome(&mut below).split(' ').next_back(), Some(right));
        }
    }

    #[test]
    fn there_is_nothing_in_a_box_with_an_animal_nobody_knows() {
        let fauna = Fauna::default();
        let mut below = |limit| limit - 1;
        let mut inside = |name| {
            let parcel = Parcel::of(name, "")?;
            let pet = Newborn::of(&parcel, "", &fauna, &mut below)?;
            Some((pet.species, pet.breed))
        };
        assert_eq!(inside("gnome_box"), Some((26, 0)));
        assert_eq!(inside("cowbox"), None, "nobody knows cows");
    }
}
