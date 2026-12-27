//! What animals there are.

use std::sync::Arc;

use polaris_game::room::pet::Species;

/// Every kind of animal the hotel knows something of.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fauna(Arc<[Arc<Species>]>);

impl Fauna {
    /// The kind of animal with this number. One the hotel knows nothing of can do no tricks and has
    /// only common things to say, but is drawn as what it is.
    #[must_use]
    pub fn species(&self, number: i32) -> Arc<Species> {
        let known = self.0.iter().find(|species| species.number == number);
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
        Arc::clone(&self.0)
    }
}

impl FromIterator<Species> for Fauna {
    fn from_iter<T: IntoIterator<Item = Species>>(species: T) -> Self {
        Self(species.into_iter().map(Arc::new).collect())
    }
}
