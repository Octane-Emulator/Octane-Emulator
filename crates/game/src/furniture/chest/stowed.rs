//! Furniture in a chest.

use crate::furniture::item::Limited;

/// A piece of furniture in a chest. It is in no room and in nobody's inventory.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stowed {
    /// The number it had, and has again once it comes out, unless something else has it by then.
    pub id: i32,
    /// What it came in with. What came in later has a larger number.
    pub batch: i64,
    /// The number of what it is a copy of.
    pub article: i32,
    /// The number of its picture, or that of the article if it has none.
    pub sprite: i32,
    /// Whether it hangs on walls.
    pub is_wall: bool,
    /// Which poster it is, if it is one.
    pub poster: String,
    /// Its state, as it is written down.
    pub state: String,
    /// Which copy of a limited edition it is, if it is one.
    pub limited: Option<Limited>,
    /// Which part of an inventory it is shown in, by the client's number.
    pub category: i32,
    /// Whether copies of it are shown on one pile.
    pub is_stackable: bool,
}

/// What sort of thing something in a chest is: two of the same are as good as each other.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sort {
    /// Whether it hangs on walls.
    pub is_wall: bool,
    /// The number of the article.
    pub article: i32,
    /// The number of its picture.
    pub sprite: i32,
    /// Which poster it is, if it is one.
    pub poster: String,
}

/// So much of something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// Coins.
    Coins(i32),
    /// Furniture of some sort.
    Furniture(Sort, i32),
}

impl Stowed {
    /// Whether nobody could tell it from another by its picture.
    #[must_use]
    pub fn looks_like(&self, other: &Self) -> bool {
        (self.is_wall, self.sprite) == (other.is_wall, other.sprite)
            && (!self.is_wall || self.poster == other.poster)
    }

    /// Whether it is of a sort. Any poster is of one that names none.
    #[must_use]
    pub fn is_of(&self, sort: &Sort) -> bool {
        (self.is_wall, self.article) == (sort.is_wall, sort.article)
            && (!self.is_wall || sort.poster.is_empty() || self.poster == sort.poster)
    }

    /// What sort of thing it is.
    #[must_use]
    pub fn sort(&self) -> Sort {
        Sort {
            is_wall: self.is_wall,
            article: self.article,
            sprite: self.sprite,
            poster: if self.is_wall {
                self.poster.clone()
            } else {
                String::new()
            },
        }
    }
}

/// How much there is of what: the coins first, and then each sort of furniture, in the order they come in.
#[must_use]
pub fn sum_up<'a>(coins: i32, furniture: impl IntoIterator<Item = &'a Stowed>) -> Vec<Term> {
    let mut terms = Vec::new();
    if coins > 0 {
        terms.push(Term::Coins(coins));
    }
    for stowed in furniture {
        let sort = stowed.sort();
        let known = terms.iter_mut().find_map(|term| match term {
            Term::Furniture(known, count) if *known == sort => Some(count),
            _ => None,
        });
        match known {
            Some(count) => *count = count.saturating_add(1),
            None => terms.push(Term::Furniture(sort, 1)),
        }
    }
    terms
}

#[cfg(test)]
mod tests {
    use super::{Stowed, Term, sum_up};

    #[test]
    fn the_same_things_are_counted_together() {
        let stowed = |article, poster: &str| Stowed {
            article,
            is_wall: !poster.is_empty(),
            poster: poster.to_owned(),
            ..Stowed::default()
        };
        let all = [stowed(1, ""), stowed(2, "7"), stowed(1, ""), stowed(2, "8")];
        let counts: Vec<(i32, i32)> = sum_up(5, &all)
            .iter()
            .map(|term| match term {
                Term::Coins(coins) => (0, *coins),
                Term::Furniture(sort, count) => (sort.article, *count),
            })
            .collect();
        assert_eq!(counts, [(0, 5), (1, 2), (2, 1), (2, 1)]);
        assert_eq!(sum_up(0, []), []);
    }
}
