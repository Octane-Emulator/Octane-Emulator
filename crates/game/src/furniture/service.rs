//! What a piece of furniture does for whoever uses it or stands on it.

use super::super::room::profile::Gender;

/// What a piece of furniture does for people, as the catalogue lists it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Service {
    /// What it hands out, one at a time and any of them: by the client's numbers for what people hold, or
    /// for effects.
    pub hands_out: Vec<i32>,
    /// The effect it has on men, by the client's number. Zero is none.
    pub effect_on_men: i32,
    /// The effect it has on women.
    pub effect_on_women: i32,
    /// How it comes to be in one of its states by chance, if it can.
    pub shuffle: Option<Shuffle>,
}

impl Service {
    /// The effect it has on somebody. Zero is none.
    #[must_use]
    pub const fn effect_on(&self, gender: Gender) -> i32 {
        match gender {
            Gender::Male => self.effect_on_men,
            Gender::Female => self.effect_on_women,
        }
    }

    /// Whether it has an effect on anybody.
    #[must_use]
    pub const fn has_effect(&self) -> bool {
        self.effect_on_men > 0 || self.effect_on_women > 0
    }

    /// Reads what it hands out: numbers with something between them. What is no number above zero is
    /// passed over.
    #[must_use]
    pub fn hands_out(text: &str) -> Vec<i32> {
        text.split([',', ';', '.'])
            .filter_map(|number| number.trim().parse().ok())
            .filter(|&number| number > 0)
            .collect()
    }
}

/// How something comes to be in one of its states by chance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shuffle {
    /// In how many. They are counted from one.
    pub states: u32,
    /// How many thousandths of a second it takes.
    pub takes: u32,
}

impl Shuffle {
    /// Reads it from the details in the catalogue: `states=6,delay=1500`. Nothing comes of it unless both
    /// are there.
    #[must_use]
    pub fn parse(details: &str) -> Option<Self> {
        let (mut states, mut takes) = (None, None);
        for pair in details.split(',') {
            let mut halves = pair.split('=');
            let (Some(name), Some(value), None) = (halves.next(), halves.next(), halves.next())
            else {
                continue;
            };
            match name {
                "states" => states = Some(value.parse().ok()?),
                "delay" => takes = Some(value.parse().ok()?),
                _ => {}
            }
        }
        let shuffle = Self {
            states: states?,
            takes: takes?,
        };
        (shuffle.states > 0).then_some(shuffle)
    }
}

#[cfg(test)]
mod tests {
    use super::{Service, Shuffle};

    #[test]
    fn what_is_handed_out_is_told_apart_in_three_ways() {
        assert_eq!(Service::hands_out("5, 6;7.8,0,-3,x,"), [5, 6, 7, 8]);
        assert_eq!(Service::hands_out("0"), []);
    }

    #[test]
    fn chance_needs_to_know_how_many_and_how_long() {
        let both = Some(Shuffle {
            states: 6,
            takes: 1500,
        });
        assert_eq!(Shuffle::parse("states=6,delay=1500"), both);
        assert_eq!(Shuffle::parse("delay=1500,colour=red,states=6"), both);
        for text in [
            "",
            "states=6",
            "delay=1",
            "states=0,delay=1",
            "states=x,delay=1",
        ] {
            assert_eq!(Shuffle::parse(text), None, "{text}");
        }
    }
}
