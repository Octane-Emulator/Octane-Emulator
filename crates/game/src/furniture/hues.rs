//! The colours of furniture of which each is a piece of its own, such as `chair*1` and `chair*2`. What of that is on loan
//! from the builders' club can be given another by wired, and becomes the other piece.

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use super::definition::{Definition, Mount};

/// What a piece is called without its colour, if that is by a number behind a star.
#[must_use]
pub(crate) fn family(name: &str) -> Option<&str> {
    let (family, number) = name.rsplit_once('*')?;
    let is_number = !number.is_empty() && number.chars().all(char::is_numeric);
    (is_number && !family.is_empty()).then_some(family)
}

/// How far apart two colours are.
pub(crate) fn distance(one: [u8; 3], other: [u8; 3]) -> u32 {
    let parts = one.into_iter().zip(other);
    parts
        .map(|(one, other)| u32::from(one.abs_diff(other)).pow(2))
        .sum()
}

/// Whether one can stand where the other does without anybody noticing but for the colour.
fn is_alike(one: &Definition, other: &Definition) -> bool {
    let is_as_high = one.height.total_cmp(&other.height).is_eq();
    let allows = |piece: &Definition| {
        [
            piece.allows_stacking,
            piece.allows_walking,
            piece.allows_sitting,
            piece.allows_lying,
        ]
    };
    other.mount == Mount::Floor
        && (one.width, one.length) == (other.width, other.length)
        && is_as_high
        && allows(one) == allows(other)
        && one.states == other.states
        && one.kind == other.kind
}

#[derive(Debug, Default)]
struct Mixed {
    /// The colour of each piece that has one, by its number.
    colours: HashMap<i32, [u8; 3]>,
    /// What can be had on loan, by what it is called without its colour, written small.
    lent: HashMap<String, Vec<Arc<Definition>>>,
}

/// Which colours there are. What is learnt later is known to every room that shares it.
#[derive(Debug, Clone, Default)]
pub struct Hues(Arc<RwLock<Arc<Mixed>>>);

impl Hues {
    /// These are the colours from now on: those of pieces, by their numbers, and all that can be had on loan. Of two that
    /// are as near to what is asked for, the first of those counts.
    pub fn learn(
        &self,
        colours: HashMap<i32, [u8; 3]>,
        lent: impl IntoIterator<Item = Arc<Definition>>,
    ) {
        let mut mixed = Mixed {
            colours,
            ..Mixed::default()
        };
        for piece in lent {
            if let Some(family) = family(&piece.name) {
                let family = family.to_lowercase();
                mixed.lent.entry(family).or_default().push(piece);
            }
        }
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(mixed);
    }

    fn mixed(&self) -> Arc<Mixed> {
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// The colour of a piece, if it comes in several and it is known which it is.
    #[must_use]
    pub fn of(&self, piece: &Definition) -> Option<[u8; 3]> {
        if piece.mount != Mount::Floor {
            return None;
        }
        family(&piece.name)?;
        self.mixed().colours.get(&piece.id).copied()
    }

    /// The piece that can be had on loan in the place of this one whose colour is nearest to one. `None` when that is the
    /// one it is, or there is none.
    #[must_use]
    pub fn nearest(&self, piece: &Definition, wanted: [u8; 3]) -> Option<Arc<Definition>> {
        let mixed = self.mixed();
        let family = family(&piece.name)?.to_lowercase();
        let others = mixed.lent.get(&family)?.iter();
        let others = others.filter(|other| other.id == piece.id || is_alike(piece, other));
        let far = others.filter_map(|other| {
            let colour = mixed.colours.get(&other.id)?;
            Some((distance(*colour, wanted), other))
        });
        // Of two that are as near it stays the one it is.
        let nearest = far.min_by_key(|(far, other)| (*far, other.id != piece.id));
        let (_, nearest) = nearest?;
        (nearest.id != piece.id).then(|| Arc::clone(nearest))
    }
}

/// Two are the same if what one learns is known to the other.
impl PartialEq for Hues {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Hues {}

#[cfg(test)]
mod tests {
    use super::family;

    #[test]
    fn a_colour_is_a_number_behind_the_last_star() {
        assert_eq!(family("chair*3"), Some("chair"));
        assert_eq!(family("a*b*12"), Some("a*b"));
        for name in ["chair", "chair*", "*3", "chair*3a", "chair*-1", ""] {
            assert_eq!(family(name), None, "{name}");
        }
    }
}
