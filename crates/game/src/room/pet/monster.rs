//! Monster plants, which are pets by all accounts but grow where they stand, and die when nobody looks after them.
//!
//! How far one has grown is never written down: it goes by when it was planted.

use super::{Looks, Pet};

/// How many seconds one takes until it is grown.
pub const GROWS_FOR: i64 = 30 * 60;
/// How many seconds one lives that nobody treats: three days.
pub const LIVES_FOR: i64 = 3 * 24 * 60 * 60;
/// How far one has come that is grown.
pub const GROWN: i32 = 7;
/// Only one that has less than this left takes water, light or a treatment.
const THIRSTY_BELOW: i64 = 254_016;

/// The bodies there are, from the first number on, and how rare each is.
pub const BODIES: [(&str, i32); 12] = [
    ("Blungon", 0),
    ("Wailzor", 1),
    ("Stumpy", 1),
    ("Sunspike", 2),
    ("Squarg", 0),
    ("Shroomer", 3),
    ("Zuchinu", 3),
    ("Abysswirl", 5),
    ("Weggylum", 2),
    ("Wystique", 4),
    ("Hairbullis", 4),
    ("Snozzle", 5),
];

/// The colours there are, from nought on, and how rare each is.
pub const HUES: [(&str, i32); 11] = [
    ("Aenueus", 0),
    ("Griseus", 1),
    ("Phoenicus", 2),
    ("Viridulus", 1),
    ("Cyaneus", 5),
    ("Incarnatus", 2),
    ("Azureus", 4),
    ("Atamasc", 4),
    ("Amethyst", 3),
    ("Fulvus", 0),
    ("Cinereus", 3),
];

/// What there is to a monster plant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterPlant {
    /// Its body, from one on.
    pub body: i32,
    /// The colour of that, from nought on.
    pub hue: i32,
    /// Its nose and the colour of that.
    pub nose: [i32; 2],
    /// Its eyes and their colour.
    pub eyes: [i32; 2],
    /// Its mouth and the colour of that.
    pub mouth: [i32; 2],
    /// When it dies, in seconds since 1970.
    pub dies_at: i64,
    /// Whether it still has its one time to breed.
    pub may_breed: bool,
    /// Whether others may ask to breed theirs with it.
    pub is_public: bool,
    /// Whether it has been seen that it is dead.
    pub has_died: bool,
    /// How far it has grown, up to [`GROWN`]. Nobody knows of one that has not been in a room since the hotel read it.
    pub stage: i32,
}

/// What has become of a plant since somebody last looked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Growth {
    /// It is dead, and whether that is news.
    Dead(bool),
    /// It is as far as it was.
    Same,
    /// It has come further, and it is seen growing.
    Sprouts,
    /// It has turned out to be grown.
    Grown,
}

impl MonsterPlant {
    fn listed(from: &'static [(&'static str, i32)], number: i32) -> Option<(&'static str, i32)> {
        from.get(usize::try_from(number).ok()?).copied()
    }

    /// What it is called, which goes by its looks.
    #[must_use]
    pub fn name(&self) -> String {
        let hue = Self::listed(&HUES, self.hue).map_or("Unknownis", |(name, _)| name);
        Self::listed(&BODIES, self.body.saturating_sub(1))
            .map_or_else(|| hue.to_owned(), |(body, _)| format!("{hue} {body}"))
    }

    /// How rare it is.
    #[must_use]
    pub fn rarity(&self) -> i32 {
        let body = Self::listed(&BODIES, self.body.saturating_sub(1));
        let hue = Self::listed(&HUES, self.hue);
        body.zip(hue)
            .map_or(0, |((_, body), (_, hue))| body.saturating_add(hue))
    }

    /// Whether it is dead at some time, in seconds since 1970.
    #[must_use]
    pub const fn is_dead(&self, now: i64) -> bool {
        now >= self.dies_at
    }

    /// Whether it has grown as far as it does.
    #[must_use]
    pub const fn is_grown(&self) -> bool {
        self.stage == GROWN
    }

    /// Whether it could breed.
    #[must_use]
    pub const fn is_breedable(&self, now: i64) -> bool {
        self.is_grown() && self.may_breed && !self.is_dead(now)
    }

    /// How many seconds it has to live.
    #[must_use]
    pub fn left(&self, now: i64) -> i32 {
        whole(self.dies_at.saturating_sub(now))
    }

    /// Whether it does it any good to be looked after.
    pub(super) const fn is_thirsty(&self, now: i64) -> bool {
        !self.is_dead(now) && self.dies_at.saturating_sub(now) < THIRSTY_BELOW
    }

    /// It has been looked after.
    pub(super) const fn renew(&mut self, now: i64) {
        self.dies_at = now.saturating_add(LIVES_FOR);
    }

    /// How it is drawn: its parts, each a layer, a part and its colour.
    #[must_use]
    pub const fn parts(&self) -> [[i32; 3]; 5] {
        let ([nose, nose_hue], [eyes, eyes_hue], [mouth, mouth_hue]) =
            (self.nose, self.eyes, self.mouth);
        [
            [0, -1, 10],
            [1, self.body, self.hue],
            [2, mouth, mouth_hue],
            [3, nose, nose_hue],
            [4, eyes, eyes_hue],
        ]
    }

    /// Sees how far one is that was planted then.
    pub(super) fn grow(&mut self, born: i64, now: i64) -> Growth {
        if self.is_dead(now) {
            let is_news = !std::mem::replace(&mut self.has_died, true);
            return Growth::Dead(is_news);
        }
        let age = now.saturating_sub(born).saturating_add(1);
        if age >= GROWS_FOR {
            let was = std::mem::replace(&mut self.stage, GROWN);
            return if was == GROWN {
                Growth::Same
            } else {
                Growth::Grown
            };
        }
        // Each stage takes as long as the others. One that is begun counts.
        let stages = age.saturating_mul(i64::from(GROWN));
        let stage = whole(stages.saturating_add(GROWS_FOR - 1).div_euclid(GROWS_FOR));
        if stage <= self.stage {
            return Growth::Same;
        }
        self.stage = stage;
        Growth::Sprouts
    }
}

/// So many seconds, and none for less.
fn whole(seconds: i64) -> i32 {
    i32::try_from(seconds.max(0)).unwrap_or(i32::MAX)
}

impl Pet {
    /// What there is to it as a plant, if it is one.
    #[must_use]
    pub const fn plant(&self) -> Option<&MonsterPlant> {
        match &self.looks {
            Looks::Plant(plant) => Some(plant),
            _ => None,
        }
    }

    pub(super) const fn plant_mut(&mut self) -> Option<&mut MonsterPlant> {
        match &mut self.looks {
            Looks::Plant(plant) => Some(plant),
            _ => None,
        }
    }

    /// How many seconds it is until a plant is grown.
    pub(in crate::room) fn grows_for(&self, now: i64) -> i32 {
        match self.plant() {
            Some(plant) if !plant.is_grown() => {
                whole(GROWS_FOR.saturating_sub(now.saturating_sub(self.born)))
            }
            _ => 0,
        }
    }

    /// Has it be called something. A plant goes by its looks, whatever it is called.
    pub fn rename(&mut self, name: &str) {
        if self.plant().is_none() {
            name.clone_into(&mut self.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GROWN, Growth, LIVES_FOR, MonsterPlant};

    const PLANT: MonsterPlant = MonsterPlant {
        body: 12,
        hue: 4,
        nose: [1, 2],
        eyes: [3, 4],
        mouth: [5, 6],
        dies_at: LIVES_FOR,
        may_breed: true,
        is_public: false,
        has_died: false,
        stage: 0,
    };

    #[test]
    fn a_plant_is_called_after_its_looks() {
        assert_eq!(
            (PLANT.name().as_str(), PLANT.rarity()),
            ("Cyaneus Snozzle", 10)
        );
        let odd = MonsterPlant { hue: 11, ..PLANT };
        assert_eq!(
            (odd.name().as_str(), odd.rarity()),
            ("Unknownis Snozzle", 0)
        );
        let odd = MonsterPlant { body: 0, ..PLANT };
        assert_eq!((odd.name().as_str(), odd.rarity()), ("Cyaneus", 0));
    }

    #[test]
    fn a_plant_grows_in_seven_stages_and_dies_once() {
        let mut plant = PLANT;
        assert_eq!((plant.grow(0, 0), plant.stage), (Growth::Sprouts, 1));
        assert_eq!((plant.grow(0, 256), plant.stage), (Growth::Same, 1));
        assert_eq!((plant.grow(0, 257), plant.stage), (Growth::Sprouts, 2));
        assert_eq!(
            (plant.grow(0, 1_798), plant.stage),
            (Growth::Sprouts, GROWN)
        );
        assert_eq!(plant.grow(0, 1_799), Growth::Same);
        plant.stage = 3;
        assert_eq!((plant.grow(0, 5_000), plant.stage), (Growth::Grown, GROWN));
        assert_eq!(plant.grow(0, LIVES_FOR), Growth::Dead(true));
        assert_eq!(plant.grow(0, LIVES_FOR), Growth::Dead(false));
    }

    #[test]
    fn a_plant_that_was_just_looked_after_takes_no_more() {
        assert!(!PLANT.is_thirsty(0));
        assert!(!PLANT.is_thirsty(LIVES_FOR - 254_016));
        assert!(PLANT.is_thirsty(LIVES_FOR - 254_015));
        assert!(!PLANT.is_thirsty(LIVES_FOR), "it is dead");
    }
}
