//! What light there is in a room, which its dimmer sets.
//!
//! A room keeps three presets, whether it has a dimmer or not. The state of a dimmer is one of them, as it was when it
//! was last switched or set.

use std::fmt;

/// The least light there may be: three tenths of the most.
const DARKEST: i32 = 76;
const BRIGHTEST: i32 = 255;
/// The colours the client's window has.
const COLOURS: [&str; 7] = [
    "#74F5F5", "#0053F7", "#E759DE", "#EA4532", "#F2F851", "#82F349", "#000000",
];

/// Some light, by its number from 1 to 3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Light {
    /// Which of the presets it is.
    pub number: i32,
    /// Whether it is the one that is on.
    pub is_on: bool,
    /// Whether it falls on the walls and the floor only.
    pub is_behind: bool,
    /// The colour, as in `#74F5F5`.
    pub colour: String,
    /// How bright it is, up to 255.
    pub brightness: i32,
    /// Whether furniture that shines keeps its own light.
    pub spares_lamps: bool,
}

impl Light {
    /// What the emulator takes for one it cannot read.
    fn plain(number: i32) -> Self {
        Self {
            number,
            is_on: true,
            is_behind: true,
            colour: "#000000".to_owned(),
            brightness: BRIGHTEST,
            spares_lamps: false,
        }
    }

    /// What a dimmer shows in a room that has none of its presets on.
    fn unset() -> Self {
        Self {
            colour: "#FF00FF".to_owned(),
            ..Self::plain(1)
        }
    }

    /// Reads one, as it is written down.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let fields: Vec<&str> = text.trim_end_matches(',').split(',').collect();
        let (first, spares_lamps) = match fields.as_slice() {
            [first @ .., spares] if first.len() == 5 => (first, *spares == "1"),
            all => (all, false),
        };
        let &[is_on, number, is_behind, colour, brightness] = first else {
            return None;
        };
        Some(Self {
            number: number.parse().ok()?,
            is_on: is_on == "2",
            is_behind: is_behind == "2",
            colour: colour.to_owned(),
            brightness: brightness.parse().ok()?,
            spares_lamps,
        })
    }

    /// Whether the state of a dimmer says that it is on. A new one says nothing yet, and counts as on for
    /// whoever switches it.
    fn is_on_in(state: &str) -> bool {
        Self::read(state).is_none_or(|light| light.is_on)
    }

    /// What there is against it as somebody has set it, if anything.
    #[must_use]
    pub fn fault(&self, in_any_colour: bool) -> Option<String> {
        let digits = self.colour.strip_prefix('#').unwrap_or_default();
        let is_colour = digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        if !is_colour {
            return Some("User tried to set a moodlight to a malformed color".to_owned());
        }
        if !in_any_colour && !COLOURS.contains(&self.colour.as_str()) {
            let colour = &self.colour;
            return Some(format!(
                "User tried to set a moodlight to a non-whitelisted color: {colour}"
            ));
        }
        let brightness = self.brightness;
        (!(DARKEST..=BRIGHTEST).contains(&brightness)).then(|| {
            format!(
                "User tried to set a moodlight's brightness to out-of-bounds \
                 ([{DARKEST}, {BRIGHTEST}]): {brightness}"
            )
        })
    }
}

impl fmt::Display for Light {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let number = |is: bool| if is { 2 } else { 1 };
        write!(
            f,
            "{},{},{},{},{}",
            number(self.is_on),
            self.number,
            number(self.is_behind),
            self.colour,
            self.brightness
        )?;
        if self.spares_lamps {
            f.write_str(",1")?;
        }
        Ok(())
    }
}

/// The three presets of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lights([Light; 3]);

impl Default for Lights {
    fn default() -> Self {
        Self([1, 2, 3].map(Light::plain))
    }
}

impl Lights {
    /// Reads them, with a `;` after each. What cannot be read, and what is not there, is as in a new room.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let mut lights = Self::default();
        for light in text.split(';').filter_map(Light::read) {
            lights.put(light);
        }
        lights
    }

    fn put(&mut self, light: Light) {
        let mut lights = self.0.iter_mut();
        if let Some(place) = lights.find(|place| place.number == light.number) {
            *place = light;
        }
    }

    /// Them in the order clients are told of them, which is the one a hash map of the emulator has.
    pub(crate) const fn in_order(&self) -> [&Light; 3] {
        let [first, second, third] = &self.0;
        [second, first, third]
    }

    /// The first that is on.
    pub(crate) fn that_is_on(&self) -> Option<&Light> {
        self.in_order().into_iter().find(|light| light.is_on)
    }

    /// Sets one, and has it be the only one that is on if it is `applied`. Otherwise it is on if it was. Says how
    /// it is now, if there is one of that number.
    pub(crate) fn set(&mut self, set: &Light, is_applied: bool) -> Option<Light> {
        let mut now = None;
        for light in &mut self.0 {
            if light.number == set.number {
                *light = Light {
                    is_on: is_applied || light.is_on,
                    ..set.clone()
                };
                now = Some(light.clone());
            } else if is_applied {
                light.is_on = false;
            }
        }
        now
    }

    /// The state of a dimmer once it is switched that is in this one.
    pub(crate) fn switched(&self, state: &str) -> String {
        let light = self.that_is_on().cloned().unwrap_or_else(Light::unset);
        let light = Light {
            is_on: !Light::is_on_in(state),
            ..light
        };
        light.to_string()
    }
}

impl fmt::Display for Lights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|light| write!(f, "{light};"))
    }
}

#[cfg(test)]
mod tests {
    use super::{Light, Lights};

    #[test]
    fn lights_are_kept_as_they_are_read() {
        let text = "1,1,2,#74F5F5,100;2,2,1,#0053F7,76,1;1,3,1,#E759DE,200;";
        assert_eq!(Lights::read(text).to_string(), text);
        let new = "2,1,2,#000000,255;2,2,2,#000000,255;2,3,2,#000000,255;";
        for text in ["", "x;", "2,7,1,#000000,90", "2,one,1,#000000,90;"] {
            assert_eq!(Lights::read(text).to_string(), new, "{text}");
        }
        // What the column has in a room that was never lit.
        let old = Lights::read("2,1,1,#000000,255;2,3,1,#000000,255;2,3,1,#000000,255;");
        let light = "2,1,1,#000000,255;2,2,2,#000000,255;2,3,1,#000000,255;";
        assert_eq!(old.to_string(), light);
    }

    #[test]
    fn a_dimmer_is_switched_to_the_light_that_is_on() {
        let lit = Lights::read("1,1,2,#74F5F5,100;1,2,2,#000000,80;2,3,1,#E759DE,200,1");
        assert_eq!(lit.switched("1,1,2,#74F5F5,100"), "2,3,1,#E759DE,200,1");
        assert_eq!(lit.switched("2,3,1,#E759DE,200,1"), "1,3,1,#E759DE,200,1");
        assert_eq!(lit.switched(""), "1,3,1,#E759DE,200,1");
        let dark = Lights::read("1,1,2,#74F5F5,100;1,2,2,#000000,80;1,3,1,#E759DE,200");
        assert_eq!(dark.switched("1,1,2,#74F5F5,100"), "2,1,2,#FF00FF,255");
    }

    #[test]
    fn a_light_is_one_the_client_has() {
        let fault = |colour: &str, brightness, in_any_colour| {
            let light = Light {
                colour: colour.to_owned(),
                brightness,
                ..Light::plain(1)
            };
            light.fault(in_any_colour)
        };
        assert_eq!(fault("#74F5F5", 76, false), None);
        assert_eq!(fault("#123abc", 255, true), None);
        for (colour, brightness, in_any_colour) in [
            ("#123ABC", 255, false),
            ("#74f5f5", 255, false),
            ("#74F5F5", 75, false),
            ("#74F5F5", 256, false),
            ("74F5F5", 255, true),
            ("#74F5F;", 255, true),
            ("#74F5F55", 255, true),
        ] {
            assert!(fault(colour, brightness, in_any_colour).is_some());
        }
    }
}
