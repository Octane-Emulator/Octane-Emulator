//! What people dress up their names with: a text before it, an icon beside it, and the order these stand in.

pub mod packet;
pub mod records;
pub mod rules;
mod table;

use std::collections::BTreeMap;

use polaris_game::room::profile::NameStyle;

/// The order everything stands in unless somebody has another.
pub const USUAL_ORDER: &str = "icon-prefix-name";

/// A text before a name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prefix {
    /// Its number, or 0 before it has one.
    pub id: i32,
    /// What it says.
    pub text: String,
    /// The colour of all of it, or of each letter.
    pub colour: String,
    /// The icon beside it.
    pub icon: String,
    /// How it moves.
    pub effect: String,
    /// Which font it has.
    pub font: String,
    /// The offer in the shop it came from, or 0.
    pub offer: i32,
    /// What it is called.
    pub name: String,
    /// What was paid for it, besides credits.
    pub points: i32,
    /// Of what.
    pub currency: i32,
    /// Whether somebody has made it up themselves.
    pub is_own: bool,
    /// Whether they have it on.
    pub is_worn: bool,
}

/// An icon beside a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NickIcon {
    /// Its number.
    pub id: i32,
    /// Which one it is.
    pub key: String,
    /// Whether they have it on.
    pub is_worn: bool,
}

/// All of it that somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finery {
    /// The texts.
    pub prefixes: Vec<Prefix>,
    /// The icons.
    pub icons: Vec<NickIcon>,
    /// In which order they stand.
    pub order: String,
}

impl Default for Finery {
    fn default() -> Self {
        Self {
            prefixes: Vec::new(),
            icons: Vec::new(),
            order: USUAL_ORDER.to_owned(),
        }
    }
}

impl Finery {
    /// The text they have on.
    #[must_use]
    pub fn worn(&self) -> Option<&Prefix> {
        self.prefixes.iter().find(|prefix| prefix.is_worn)
    }

    /// What their name looks like with it.
    #[must_use]
    pub fn style(&self) -> NameStyle {
        let icon = self.icons.iter().find(|icon| icon.is_worn);
        let prefix = self.worn().cloned().unwrap_or_default();
        NameStyle {
            icon: icon.map(|icon| icon.key.clone()).unwrap_or_default(),
            prefix: prefix.text,
            prefix_colour: prefix.colour,
            prefix_icon: prefix.icon,
            prefix_effect: prefix.effect,
            prefix_font: prefix.font,
            order: self.order.clone(),
        }
    }
}

/// An icon that is for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconOffer {
    /// Which one.
    pub key: String,
    /// What it is called.
    pub name: String,
    /// What it costs.
    pub points: i32,
    /// Of what.
    pub currency: i32,
}

/// All that is for sale, and by which rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offers {
    /// The icons.
    pub icons: Vec<IconOffer>,
    /// The texts. Each has the number of its offer.
    pub prefixes: Vec<Prefix>,
    /// The prices and limits of texts people make up, by their names.
    pub settings: BTreeMap<String, i32>,
    /// Words that only the staff give away in a text.
    pub reserved: Vec<String>,
}

impl Offers {
    fn setting(&self, name: &str, otherwise: i32) -> i32 {
        self.settings.get(name).copied().unwrap_or(otherwise)
    }

    /// The icon of this name that is for sale.
    #[must_use]
    pub fn icon(&self, key: &str) -> Option<&IconOffer> {
        self.icons
            .iter()
            .find(|icon| icon.key.eq_ignore_ascii_case(key))
    }
}

/// The order somebody asks for, or the usual one when that is none.
#[must_use]
pub fn order(asked: &str) -> String {
    let asked = asked.trim_matches(|sign| sign <= ' ').to_lowercase();
    let parts: Vec<&str> = asked.trim_end_matches('-').split('-').collect();
    let mut sorted = parts.clone();
    sorted.sort_unstable();
    if sorted == ["icon", "name", "prefix"] {
        parts.join("-")
    } else {
        USUAL_ORDER.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{USUAL_ORDER, order};

    #[test]
    fn a_name_is_written_in_an_order_that_has_every_part_once() {
        assert_eq!(order(" Name-ICON-prefix- "), "name-icon-prefix");
        for wrong in [
            "",
            "name",
            "name-name-icon",
            "name-icon-prefix-name",
            "a-b-c",
            "name--icon-prefix",
        ] {
            assert_eq!(order(wrong), USUAL_ORDER, "{wrong:?}");
        }
    }
}
