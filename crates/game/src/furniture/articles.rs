//! Every piece of furniture there is in the hotel, for rooms in which some of it is made.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::definition::Definition;

/// All of it, by the numbers of the articles. It is the hotel's, and every room has the same.
#[derive(Debug, Clone, Default)]
pub struct Articles(Arc<BTreeMap<i32, Arc<Definition>>>);

impl Articles {
    /// The article with a number, if there is one.
    #[must_use]
    pub fn get(&self, article: i32) -> Option<&Arc<Definition>> {
        self.0.get(&article)
    }

    /// All of them, by their numbers.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Definition>> {
        self.0.values()
    }
}

impl FromIterator<Arc<Definition>> for Articles {
    fn from_iter<T: IntoIterator<Item = Arc<Definition>>>(articles: T) -> Self {
        let articles = articles.into_iter();
        let articles = articles.map(|definition| (definition.id, definition));
        Self(Arc::new(articles.collect()))
    }
}

/// Two are the same if they are out of one catalogue.
impl PartialEq for Articles {
    fn eq(&self, other: &Self) -> bool {
        let both = || self.0.values().zip(other.0.values());
        self.0.len() == other.0.len() && both().all(|(one, other)| Arc::ptr_eq(one, other))
    }
}

impl Eq for Articles {}
