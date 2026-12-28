//! What a chest shows of what is in it, and in which order it gives it away.

use super::{Inside, Stowed};

/// What a chest shows of what is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preview {
    /// Which things.
    pub which: Showcase,
    /// How many, from 1 to 4.
    pub count: u8,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            which: Showcase::Nothing,
            count: 1,
        }
    }
}

impl Preview {
    /// The one with these numbers, or the nearest there is.
    #[must_use]
    pub fn of(which: i32, count: i32) -> Self {
        Self {
            which: Showcase::ALL
                .into_iter()
                .find(|showcase| showcase.number() == which.clamp(0, 7))
                .unwrap_or_default(),
            count: u8::try_from(count.clamp(1, 4)).unwrap_or(1),
        }
    }
}

/// Which things a chest shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Showcase {
    /// None.
    #[default]
    Nothing,
    /// Any.
    Any,
    /// Any, of as many kinds as there are.
    AnyKinds,
    /// The last that were put in.
    Newest,
    /// The last of as many kinds as there are.
    NewestKinds,
    /// The first that were put in.
    Oldest,
    /// The first of as many kinds as there are.
    OldestKinds,
    /// Those that wired gives away next when it takes any.
    Next,
}

impl Showcase {
    const ALL: [Self; 8] = [
        Self::Nothing,
        Self::Any,
        Self::AnyKinds,
        Self::Newest,
        Self::NewestKinds,
        Self::Oldest,
        Self::OldestKinds,
        Self::Next,
    ];

    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Nothing => 0,
            Self::Any => 1,
            Self::AnyKinds => 2,
            Self::Newest => 3,
            Self::NewestKinds => 4,
            Self::Oldest => 5,
            Self::OldestKinds => 6,
            Self::Next => 7,
        }
    }

    const fn is_by_kind(self) -> bool {
        matches!(self, Self::AnyKinds | Self::NewestKinds | Self::OldestKinds)
    }
}

/// What lots are drawn with for a chest: what it shows by chance, and what it gives away by chance. Nobody is ever told
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seeds {
    /// For what it shows.
    pub shown: i64,
    /// For what it gives away.
    pub given: i64,
}

/// In which order wired gives things away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// Any first.
    #[default]
    Any,
    /// The oldest first.
    Oldest,
    /// The newest first.
    Newest,
}

impl Order {
    /// The one clients know by this number.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Oldest,
            2 => Self::Newest,
            _ => Self::Any,
        }
    }

    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Any => 0,
            Self::Oldest => 1,
            Self::Newest => 2,
        }
    }
}

/// The things a chest shows.
#[must_use]
pub fn shown(furniture: &[Stowed], preview: Preview, seeds: Seeds) -> Vec<&Stowed> {
    let ranked = (0_i64..).zip(furniture);
    let mut ranked: Vec<(i64, &Stowed)> = ranked
        .map(|(age, stowed)| {
            let rank = match preview.which {
                Showcase::Any | Showcase::AnyKinds => lot(seeds.shown, stowed.id),
                Showcase::Next => lot(seeds.given, stowed.id),
                Showcase::Newest | Showcase::NewestKinds => age.saturating_neg(),
                Showcase::Nothing | Showcase::Oldest | Showcase::OldestKinds => age,
            };
            (rank, stowed)
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);

    let count = if preview.which == Showcase::Nothing {
        0
    } else {
        usize::from(preview.count)
    };
    let mut shown: Vec<&Stowed> = Vec::new();
    while shown.len() < count {
        let is_left = |(_, stowed): &&(i64, &Stowed)| shown.iter().all(|one| one.id != stowed.id);
        let is_new = |stowed: &Stowed| shown.iter().all(|one| !one.looks_like(stowed));
        let mut left = ranked.iter().filter(is_left);
        let of_a_new_kind = left
            .clone()
            .find(|(_, stowed)| !preview.which.is_by_kind() || is_new(stowed));
        let Some((_, next)) = of_a_new_kind.or_else(|| left.next()) else {
            break;
        };
        shown.push(next);
    }
    shown
}

/// The numbers of what is given away next, at most so many. Where it is any, this luck says which.
#[must_use]
pub fn in_order(chest: &Inside, order: Order, seeds: Seeds, luck: i64, most: usize) -> Vec<i32> {
    let mut ids: Vec<i32> = chest.furniture.iter().map(|stowed| stowed.id).collect();
    match order {
        Order::Oldest => {}
        Order::Newest => ids.reverse(),
        // What it says that it gives next it gives next.
        Order::Any => {
            let says_so = chest.care.preview.which == Showcase::Next;
            let seed = if says_so { seeds.given } else { luck };
            ids.sort_by_key(|&id| lot(seed, id));
        }
    }
    ids.truncate(most);
    ids
}

/// The lot that a piece of furniture draws, always the same with the same seed.
fn lot(seed: i64, id: i32) -> i64 {
    let mut lot = seed.cast_unsigned().wrapping_add(
        i64::from(id)
            .cast_unsigned()
            .wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    lot = (lot ^ (lot >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    lot = (lot ^ (lot >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (lot ^ (lot >> 31)).cast_signed()
}

#[cfg(test)]
mod tests {
    use super::{Order, Preview, Seeds, in_order, shown};
    use crate::furniture::chest::{Inside, Stowed};

    #[test]
    fn a_chest_shows_what_it_is_set_to() {
        let furniture: Vec<Stowed> = (1..)
            .zip([10, 10, 20, 30, 20, 10])
            .map(|(id, sprite)| Stowed {
                id,
                // They are told apart by their pictures.
                article: id,
                sprite,
                ..Stowed::default()
            })
            .collect();
        for (which, count, ids) in [
            (0, 4, vec![]),
            (3, 3, vec![6, 5, 4]),
            (5, 3, vec![1, 2, 3]),
            (4, 4, vec![6, 5, 4, 3]),
            (6, 4, vec![1, 3, 4, 2]),
        ] {
            let shown = shown(&furniture, Preview::of(which, count), Seeds::default());
            let shown: Vec<i32> = shown.iter().map(|stowed| stowed.id).collect();
            assert_eq!(shown, ids, "{which}");
        }
    }

    #[test]
    fn what_is_shown_as_next_is_given_next() {
        let mut chest = Inside {
            furniture: (1..20)
                .map(|id| Stowed {
                    id,
                    ..Stowed::default()
                })
                .collect(),
            ..Inside::default()
        };
        let seeds = Seeds {
            shown: 3,
            given: 77,
        };
        assert_eq!(in_order(&chest, Order::Oldest, seeds, 0, 3), [1, 2, 3]);
        assert_eq!(in_order(&chest, Order::Newest, seeds, 0, 2), [19, 18]);
        assert_ne!(
            in_order(&chest, Order::Any, seeds, 1, 5),
            in_order(&chest, Order::Any, seeds, 2, 5)
        );
        chest.care.preview = Preview::of(7, 4);
        let next = shown(&chest.furniture, chest.care.preview, seeds);
        let next: Vec<i32> = next.iter().map(|stowed| stowed.id).collect();
        assert_eq!(in_order(&chest, Order::Any, seeds, 1, 4), next);
    }
}
