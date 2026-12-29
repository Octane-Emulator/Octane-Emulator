//! What a room has to know of furniture that need not be in it.

use std::collections::BTreeMap;

/// A piece of furniture there is in the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ware {
    /// Whether it hangs on walls.
    pub is_wall: bool,
    /// The number of its picture.
    pub sprite: i32,
    /// Whether a contract can be about it.
    pub is_fit: bool,
}

/// All of it, by the numbers of the articles. Clients know it by its pictures.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wares {
    all: BTreeMap<i32, Ware>,
    /// The articles with a picture, the lowest number first.
    by_sprite: BTreeMap<(bool, i32), Vec<i32>>,
}

impl FromIterator<(i32, Ware)> for Wares {
    fn from_iter<T: IntoIterator<Item = (i32, Ware)>>(wares: T) -> Self {
        let all: BTreeMap<i32, Ware> = wares.into_iter().collect();
        let mut by_sprite: BTreeMap<(bool, i32), Vec<i32>> = BTreeMap::new();
        for (&article, ware) in &all {
            let same = by_sprite.entry((ware.is_wall, ware.sprite)).or_default();
            same.push(article);
        }
        Self { all, by_sprite }
    }
}

impl Wares {
    /// Whether a contract can be about an article.
    pub(super) fn is_fit(&self, article: i32) -> bool {
        self.all.get(&article).is_some_and(|ware| ware.is_fit)
    }

    /// The number clients know an article by, which is that of its picture, or its own if it has none.
    #[must_use]
    pub fn sprite(&self, article: i32) -> i32 {
        let sprite = self.all.get(&article).map_or(0, |ware| ware.sprite);
        if sprite > 0 { sprite } else { article.max(0) }
    }

    /// The article that a client means by a picture: this one if it has that, or else the first that a contract can be about, or
    /// else the first.
    pub(super) fn article(&self, is_wall: bool, sprite: i32, preferred: i32) -> Option<i32> {
        let same = self.by_sprite.get(&(is_wall, sprite))?;
        if same.contains(&preferred) {
            return Some(preferred);
        }
        let mut fit = same.iter().filter(|&&article| self.is_fit(article));
        fit.next().or_else(|| same.first()).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{Ware, Wares};

    #[test]
    fn a_picture_stands_for_the_first_article_that_will_do() {
        let ware = |is_wall, sprite, is_fit| Ware {
            is_wall,
            sprite,
            is_fit,
        };
        let wares: Wares = [
            (3, ware(false, 70, false)),
            (4, ware(false, 70, true)),
            (5, ware(false, 70, true)),
            (6, ware(true, 70, true)),
            (7, ware(false, 0, true)),
        ]
        .into_iter()
        .collect();
        assert_eq!(wares.article(false, 70, 0), Some(4));
        assert_eq!(wares.article(false, 70, 5), Some(5));
        assert_eq!(wares.article(false, 70, 6), Some(4), "it hangs on a wall");
        assert_eq!(wares.article(true, 71, 0), None);
        assert_eq!([4, 7, 99, -1].map(|id| wares.sprite(id)), [70, 7, 99, 0]);
    }
}
