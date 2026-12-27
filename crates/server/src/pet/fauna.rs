//! What animals there are.

use std::sync::Arc;

use polaris_game::room::pet::Species;

/// Every kind of animal the hotel knows something of.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fauna {
    species: Arc<[Arc<Species>]>,
    breeds: Arc<[Breed]>,
}

/// A breed of some species that the shop sells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Breed {
    /// The number of the species.
    pub species: i32,
    /// The two numbers it goes by.
    pub colours: (i32, i32),
    /// Whether a pet of it comes in either of two colours, for the client.
    pub has_colours: (bool, bool),
    /// Whether only the club may have it.
    pub is_for_the_club: bool,
}

impl Fauna {
    /// The kind of animal with this number. One the hotel knows nothing of can do no tricks and has
    /// only common things to say, but is drawn as what it is.
    #[must_use]
    pub fn species(&self, number: i32) -> Arc<Species> {
        let known = self.species.iter().find(|species| species.number == number);
        known.map_or_else(
            || {
                Arc::new(Species {
                    number,
                    ..Species::default()
                })
            },
            Arc::clone,
        )
    }

    /// All of them.
    #[must_use]
    pub fn all(&self) -> Arc<[Arc<Species>]> {
        Arc::clone(&self.species)
    }

    /// The same, with these breeds in the shop.
    #[must_use]
    pub fn with_breeds(self, breeds: Vec<Breed>) -> Self {
        Self {
            breeds: breeds.into(),
            ..self
        }
    }

    /// Whether anything is known of a species.
    #[must_use]
    pub fn knows(&self, species: i32) -> bool {
        self.species.iter().any(|known| known.number == species)
    }

    /// The breeds of a species that are sold.
    pub fn breeds(&self, species: i32) -> impl Iterator<Item = &Breed> {
        self.breeds
            .iter()
            .filter(move |breed| breed.species == species)
    }

    /// Whether somebody may buy this breed who is in the club or not.
    #[must_use]
    pub fn sells(&self, species: i32, number: i32, is_in_club: bool) -> bool {
        self.breeds(species)
            .find(|breed| breed.colours.0 == number || breed.colours.1 == number)
            .is_some_and(|breed| is_in_club || !breed.is_for_the_club)
    }
}

impl FromIterator<Species> for Fauna {
    fn from_iter<T: IntoIterator<Item = Species>>(species: T) -> Self {
        Self {
            species: species.into_iter().map(Arc::new).collect(),
            breeds: Arc::default(),
        }
    }
}
