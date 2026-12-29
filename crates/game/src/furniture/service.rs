//! What a piece of furniture does for whoever uses it or stands on it.

use super::super::room::pet::Attire;
use super::super::room::profile::Gender;

use super::parcel::Parcel;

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
    /// The effects that a gate opens for, if it is not for the usual ones.
    pub costumes: Option<Vec<i32>>,
    /// What it takes to break it, and what is in it, if it is something that breaks.
    pub cracks: Option<Cracks>,
    /// The colours it comes in, if it may be had in any of several: how much red, green and blue there is in each.
    pub colours: Vec<[u8; 3]>,
    /// The pet that is in it, if it is a box with one.
    pub parcel: Option<Parcel>,
    /// How long it is going off, in milliseconds, if it is fireworks.
    pub burns_for: u32,
    /// What it does to a horse, if it is for one.
    pub attire: Option<Attire>,
    /// How often it grows, and the state it has once it is dead, if it is a plant of which that is known.
    pub grows: Option<(i32, i32)>,
    /// The times it can be set to, in seconds and the shortest first, if it is a clock.
    pub times: Vec<i32>,
    /// The part of a figure that whoever walks onto it has from then on. Empty for none.
    pub clothes: String,
    /// What it is worth to whoever takes it, if it is a blob of the games.
    pub worth: Option<Worth>,
}

/// What a blob is worth, and when it is there to be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worth {
    /// The points it gives.
    pub points: i32,
    /// Whether it is there again whenever a round begins.
    pub comes_back: bool,
}

impl Worth {
    /// Reads what the catalogue says of a blob: `5,true`. One it says nothing of that makes sense is worth nothing.
    #[must_use]
    pub fn read(listed: &str) -> Self {
        let nothing = Self {
            points: 0,
            comes_back: true,
        };
        let listed = listed.trim_end_matches(',');
        let Some((points, comes_back)) = listed.split_once(',') else {
            return nothing;
        };
        match points.parse() {
            Ok(points) if !comes_back.contains(',') => Self {
                points,
                comes_back: comes_back.eq_ignore_ascii_case("true"),
            },
            _ => nothing,
        }
    }
}

/// What it takes to break something, and what is in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cracks {
    /// How many blows it takes.
    pub blows: i32,
    /// The effect one has to wear to strike it. Zero is none.
    pub costume: i32,
    /// What may be in it, by its number in the catalogue, and how likely that is next to the others.
    pub prizes: Vec<(i32, i32)>,
    /// What each blow counts for, and what breaking it does, by the names of achievements. They are empty for nothing.
    pub counts_for: (String, String),
    /// How many days in which club whoever breaks it gets.
    pub membership: Option<(Membership, i32)>,
}

/// A club that something in a box lets people into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    /// The one that is just called the club.
    Club,
    /// The one for builders.
    Builders,
}

impl Cracks {
    /// Reads what may be in something: numbers with a semicolon between them, each with how likely it is after a
    /// colon, which is a hundred if it does not say. What is no number is left out, and what has more to it than that
    /// stands for nothing, which may be in it as well.
    #[must_use]
    pub fn prizes(text: &str) -> Vec<(i32, i32)> {
        let mut prizes: Vec<(i32, i32)> = Vec::new();
        for prize in text.split(';') {
            let parts: Vec<&str> = prize.trim_end_matches(':').split(':').collect();
            let (what, weight) = match *parts.as_slice() {
                [what] if !prize.contains(':') => (what, "100"),
                [what, weight] => (what, weight),
                _ => ("0", "100"),
            };
            if let (Ok(what), Ok(weight)) = (what.parse(), weight.parse()) {
                prizes.retain(|&(other, _)| other != what);
                prizes.push((what, weight));
            }
        }
        prizes
    }

    /// Which of so many looks something has after so many blows.
    #[must_use]
    pub fn look(&self, blows: i32, looks: i32) -> String {
        if blows <= 0 || self.blows <= 0 || looks <= 0 {
            return "0".to_owned();
        }
        let part = 1.0 / (f64::from(self.blows) / f64::from(blows));
        format!("{:.0}", (part * f64::from(looks)).floor())
    }
}

/// The effects a gate for costumes opens for that names none itself: strong arms, a ringmaster, a fly's head, an
/// executioner's hood, a clown's paint and a marionette.
const COSTUMES: [i32; 6] = [114, 115, 116, 117, 118, 135];

impl Service {
    /// Whether a gate for costumes opens for whoever wears this effect.
    #[must_use]
    pub fn admits(&self, effect: i32) -> bool {
        let costumes = self.costumes.as_deref().unwrap_or(&COSTUMES);
        costumes.contains(&effect)
    }

    /// Reads which effects a gate opens for: numbers with semicolons between them. What is not written just as a
    /// number is counts for none, and nothing at all is the usual ones.
    #[must_use]
    pub fn costumes(details: &str) -> Option<Vec<i32>> {
        let details = details.trim();
        let number = |text: &str| text.parse().ok().filter(|n: &i32| n.to_string() == text);
        (!details.is_empty()).then(|| details.split(';').filter_map(number).collect())
    }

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
    use super::{Service, Shuffle, Worth};

    #[test]
    fn what_is_handed_out_is_told_apart_in_three_ways() {
        assert_eq!(Service::hands_out("5, 6;7.8,0,-3,x,"), [5, 6, 7, 8]);
        assert_eq!(Service::hands_out("0"), [0_i32; 0]);
    }

    #[test]
    fn a_gate_for_costumes_goes_by_what_it_names_or_the_usual_ones() {
        let gate = |details| Service {
            costumes: Service::costumes(details),
            ..Service::default()
        };
        assert!(gate("  ").admits(114) && !gate("").admits(0) && !gate("").admits(119));
        let named = gate("12;0; 13;07;x;40;");
        let open: Vec<i32> = (0..=135).filter(|&effect| named.admits(effect)).collect();
        assert_eq!(open, [0, 12, 40]);
        assert!(!gate("nothing").admits(114));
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

    #[test]
    fn a_blob_is_worth_what_the_catalogue_says_if_that_is_both_things() {
        let read = |listed| {
            let worth = Worth::read(listed);
            (worth.points, worth.comes_back)
        };
        assert_eq!(read("5,true"), (5, true));
        assert_eq!(read("5,TRUE,"), (5, true));
        assert_eq!(read("7,no"), (7, false));
        for nothing in ["", "5", "5,", "5,,", "5,true,1", "x,false"] {
            assert_eq!(read(nothing), (0, true), "{nothing}");
        }
    }
}
