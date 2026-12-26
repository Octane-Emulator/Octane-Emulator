//! What the hotel reads from its database before it opens, and keeps.

use std::collections::HashMap;

use crate::chat::{Bubble, Word};
use crate::furniture::Catalogue;
use crate::store::{Store, StoreError};

/// Everything the hotel has to know before anybody comes in.
#[derive(Debug, Default)]
pub struct Knowledge {
    /// What furniture there is.
    pub catalogue: Catalogue,
    /// The words it does not want to read.
    pub words: Vec<Word>,
    /// The speech bubbles it has listed.
    pub bubbles: Vec<Bubble>,
    /// What it says.
    pub texts: Texts,
}

impl Knowledge {
    /// Reads all of it, which takes as long as the database does.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    pub fn gather(store: &dyn Store) -> Result<Self, StoreError> {
        Ok(Self {
            catalogue: store.catalogue()?.into_iter().collect(),
            words: store.words()?,
            bubbles: store.bubbles()?,
            texts: Texts(store.texts()?),
        })
    }
}

/// What the hotel says to people, in the words its owner has chosen.
#[derive(Debug, Clone, Default)]
pub struct Texts(HashMap<String, String>);

impl Texts {
    /// The text of this name, or, in a hotel that does not have it, this one.
    #[must_use]
    pub fn say(&self, name: &str, otherwise: &str) -> String {
        self.0
            .get(name)
            .map_or(otherwise, String::as_str)
            .to_owned()
    }
}
