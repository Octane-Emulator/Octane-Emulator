//! What boxes are set to that have people wear an effect, or that give them a tag.

use std::collections::{BTreeMap, BTreeSet};

use super::letters::is_same;
use super::person::{Quality, trimmed};
use super::source::{FurniSource, Picks, UserSource};
use crate::furniture::details::{Details, Values};
use crate::furniture::{Arrangement, Conduct, Goods, Item, Shown, Tread};
use crate::room::profile::Gender;

/// What an effect does about how people look, or about their tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Style {
    /// They get a tag, or lose it.
    Tag {
        /// The tag.
        tag: String,
        /// Who gets it.
        users: UserSource,
        /// Whether they do not get but lose it.
        is_taken: bool,
    },
    /// They wear an effect.
    Effect(Costume),
    /// They wear one of those of the room.
    Outfit(Outfit),
    /// They wear any there is.
    AnyOutfit(Outfit),
}

/// The sorts of such effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StyleKind {
    /// They get a tag.
    Tag,
    /// They lose one.
    TagLost,
    /// They wear an effect.
    Effect,
    /// They wear one of those of the room.
    Outfit,
    /// They wear any there is.
    AnyOutfit,
}

/// An effect that people wear unless what they have on goes before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Costume {
    /// The effect, or zero for none. Nothing is a box whose effect cannot be made out, and which does nothing.
    pub effect: Option<u16>,
    /// How much it matters. They keep what another box has them wear if that matters more.
    pub priority: u8,
    /// Whether they keep on what no box has them wear.
    pub spares_own: bool,
    /// Who wears it.
    pub users: UserSource,
}

/// An effect that people are to wear, or are asked whether they do: one by its number, or that of some furniture.
///
/// Its numbers can be any that somebody has sent, and mean nothing if they are none of those there are. They are kept that
/// way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outfit {
    /// The effect, or zero for none that a box has them wear.
    pub effect: i32,
    /// Whose effect it is: if this is one, that of the furniture.
    pub choice: i32,
    /// The furniture.
    pub picks: Picks,
    /// The people.
    pub users: UserSource,
    /// What was typed, which means nothing.
    pub text: String,
}

/// What is wrong with a form for a box that has people wear something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleFault {
    /// It does not say what they are to wear.
    NoEffect,
    /// Only a higher rank than that of whoever sets it may wear it.
    Reserved,
    /// The box cannot wait for that long, or for less than half a second.
    Delay,
    /// There is no such effect in the room.
    Effect,
    /// The furniture that was picked has none, or nothing was.
    Furniture,
    /// The hotel does not let boxes have people wear it.
    Barred,
}

/// The effects there are for the boxes of a room, as the hotel has settled it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wardrobe {
    /// Those a box can have people wear in any room, in this order.
    pub offered: Vec<i32>,
    /// Those that none can that takes any other.
    pub barred: BTreeSet<i32>,
}

/// Whoever sets a box, as far as it matters for what people are to wear.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tailor<'a> {
    /// What the hotel has settled.
    pub wardrobe: Option<&'a Wardrobe>,
    /// The lowest rank that may wear an effect, of those that are not for everybody.
    pub reserved: Option<&'a BTreeMap<i32, i32>>,
    /// The rank of whoever sets the box.
    pub rank: i32,
}

impl StyleFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NoEffect => "Invalid effect",
            Self::Reserved => "This effect is reserved for a higher rank",
            Self::Delay => "Delay too long",
            Self::Effect => "wiredfurni.error.user_effect.invalid_effect",
            Self::Furniture => "wiredfurni.error.user_effect.require_fx_furni",
            Self::Barred => "wiredfurni.error.user_effect.invalid_sandbox_effect",
        }
    }
}

impl Tailor<'_> {
    /// Whether only a higher rank than theirs may wear an effect.
    pub(super) fn reserves(self, effect: i32) -> bool {
        let lowest = self.reserved.and_then(|reserved| reserved.get(&effect));
        lowest.is_some_and(|&lowest| self.rank < lowest)
    }

    /// Whether no box has anybody wear an effect that takes any other.
    pub(super) fn bars(self, effect: i32) -> bool {
        let wardrobe = self.wardrobe;
        wardrobe.is_some_and(|wardrobe| wardrobe.barred.contains(&effect))
    }

    /// Whether boxes can have people wear an effect in a room with this furniture.
    pub(super) fn offers(self, effect: i32, arrangement: &Arrangement) -> bool {
        let nothing = Wardrobe::default();
        let wardrobe = self.wardrobe.unwrap_or(&nothing);
        wardrobe.in_room(arrangement).contains(&effect)
    }
}

impl Costume {
    /// The highest number an effect can have on a form.
    const LAST: i32 = 10_000;

    /// How much an effect matters that a box has somebody wear, unless it says otherwise. Nothing matters more.
    pub const TOP_PRIORITY: u8 = 2;

    /// The nearest number an effect can have.
    #[must_use]
    pub fn effect(number: i32) -> u16 {
        u16::try_from(number.clamp(0, Self::LAST)).unwrap_or_default()
    }

    /// The nearest an effect can matter.
    #[must_use]
    pub fn priority(number: i32) -> u8 {
        u8::try_from(number.clamp(0, Self::TOP_PRIORITY.into())).unwrap_or_default()
    }

    /// The numbers on its form.
    pub(super) fn numbers(self) -> [i32; 3] {
        [
            self.effect.map_or(-1, i32::from),
            self.priority.into(),
            self.spares_own.into(),
        ]
    }
}

impl Default for Costume {
    fn default() -> Self {
        Self {
            effect: Some(13),
            priority: Self::TOP_PRIORITY,
            spares_own: false,
            users: UserSource::Trigger,
        }
    }
}

impl Outfit {
    /// Whether it is the effect of some furniture.
    #[must_use]
    pub const fn is_from_furniture(&self) -> bool {
        self.choice == 1
    }
}

impl Default for Outfit {
    fn default() -> Self {
        Self {
            effect: 0,
            choice: 0,
            picks: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            users: UserSource::Trigger,
            text: String::new(),
        }
    }
}

impl Wardrobe {
    /// The numbers in a list that has commas, semicolons or spaces between them, each once. What is none is passed over.
    #[must_use]
    pub fn listed(text: &str) -> Vec<i32> {
        let mut numbers = Vec::new();
        for part in text.split([',', ';', ' ', '\t', '\n', '\r']) {
            if let Ok(number) = part.parse::<i32>()
                && number >= 0
                && !numbers.contains(&number)
            {
                numbers.push(number);
            }
        }
        numbers
    }

    /// What people can be had to wear in a room with this furniture: nothing, what they can in any, and what some of it
    /// gives.
    #[must_use]
    pub fn in_room(&self, arrangement: &Arrangement) -> Vec<i32> {
        let mut effects = vec![0];
        let furniture = arrangement.floor_items();
        let of_furniture = furniture.flat_map(|item| item.item.effects());
        for effect in self.offered.iter().copied().chain(of_furniture) {
            if !effects.contains(&effect) {
                effects.push(effect);
            }
        }
        effects
    }
}

impl Style {
    /// A tag that somebody has typed, as boxes know it.
    #[must_use]
    pub fn typed_tag(typed: &str) -> String {
        Quality::tag(typed)
    }

    pub(super) fn fresh(kind: StyleKind) -> Self {
        match kind {
            StyleKind::Tag | StyleKind::TagLost => Self::Tag {
                tag: String::new(),
                users: UserSource::Trigger,
                is_taken: kind == StyleKind::TagLost,
            },
            StyleKind::Effect => Self::Effect(Costume::default()),
            StyleKind::Outfit => Self::Outfit(Outfit::default()),
            StyleKind::AnyOutfit => Self::AnyOutfit(Outfit::default()),
        }
    }

    pub(super) const fn kind(&self) -> StyleKind {
        match self {
            Self::Tag {
                is_taken: false, ..
            } => StyleKind::Tag,
            Self::Tag { .. } => StyleKind::TagLost,
            Self::Effect(_) => StyleKind::Effect,
            Self::Outfit(_) => StyleKind::Outfit,
            Self::AnyOutfit(_) => StyleKind::AnyOutfit,
        }
    }

    /// Whether it does nothing without whoever set the trigger off.
    pub(super) const fn needs_somebody(&self) -> bool {
        let users = match self {
            Self::Tag { users, .. } | Self::Effect(Costume { users, .. }) => users,
            Self::Outfit(outfit) | Self::AnyOutfit(outfit) => &outfit.users,
        };
        matches!(users, UserSource::Trigger)
    }

    /// The furniture that was picked for it.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::Outfit(outfit) | Self::AnyOutfit(outfit) => Some(&outfit.picks),
            Self::Tag { .. } | Self::Effect(_) => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::Outfit(outfit) | Self::AnyOutfit(outfit) => Some(&mut outfit.picks),
            Self::Tag { .. } | Self::Effect(_) => None,
        }
    }
}

impl Item {
    /// The effects it gives people, each once: that for men before that for women. Gates that only open for some effects give
    /// none.
    pub(crate) fn effects(&self) -> Vec<i32> {
        let service = &self.definition.service;
        let all = if self.dresses_by_gender() {
            vec![service.effect_on_men, service.effect_on_women]
        } else {
            let kind = &self.definition.kind;
            match kind.conduct {
                Conduct::Serve(Goods::Effect) | Conduct::Vend(Goods::Effect, _) => {
                    service.hands_out.clone()
                }
                _ if kind.shown == Shown::Details(Details::Values(Values::Effect)) => {
                    vec![Values::Effect.read(&self.state).number("effectId")]
                }
                _ => Vec::new(),
            }
        };
        let mut effects = Vec::new();
        for effect in all {
            if effect > 0 && !effects.contains(&effect) {
                effects.push(effect);
            }
        }
        effects
    }

    /// The effect it gives somebody, if it gives any: that for them if it goes by that, or else the first it has.
    pub(crate) fn effect_for(&self, gender: Gender) -> Option<i32> {
        let own = self
            .dresses_by_gender()
            .then(|| self.definition.service.effect_on(gender));
        own.filter(|&effect| effect > 0)
            .or_else(|| self.effects().first().copied())
    }

    fn dresses_by_gender(&self) -> bool {
        let kind = &self.definition.kind;
        matches!(kind.tread, Tread::Costume | Tread::Exercise)
            || kind.conduct == Conduct::PressInCostume
    }
}

/// The most room there is for all tags somebody has, in letters and with something between each two.
const MOST_OF_TAGS: usize = 255;

/// The tags somebody has once they get what has been typed on a box, or nothing if that changes nothing. A `;` stands
/// between two, for that is how they are written down.
pub(crate) fn with_tags(tags: &[String], typed: &str) -> Option<Vec<String>> {
    let mut all: Vec<String> = tags.iter().filter(|tag| !tag.is_empty()).cloned().collect();
    let mut has_changed = false;
    for tag in typed.split(';').map(trimmed) {
        let room = all.iter().map(|tag| tag.chars().count() + 1).sum::<usize>();
        let is_new = !tag.is_empty() && !all.iter().any(|own| is_same(own, tag));
        if is_new && room + tag.chars().count() <= MOST_OF_TAGS {
            all.push(tag.to_owned());
            has_changed = true;
        }
    }
    has_changed.then_some(all)
}

/// The same once they have it no more. Tags without a name go with it.
pub(crate) fn without_tags(tags: &[String], typed: &str) -> Option<Vec<String>> {
    let gone: Vec<&str> = typed.split(';').map(trimmed).collect();
    let is_gone = |tag: &String| !tag.is_empty() && gone.iter().any(|gone| is_same(gone, tag));
    let left = tags.iter().filter(|tag| !tag.is_empty() && !is_gone(tag));
    let left: Vec<String> = left.cloned().collect();
    tags.iter().any(is_gone).then_some(left)
}

#[cfg(test)]
mod tests {
    use super::{Wardrobe, with_tags, without_tags};

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|&tag| tag.to_owned()).collect()
    }

    #[test]
    fn a_list_has_each_number_once_and_passes_over_what_is_none() {
        assert_eq!(Wardrobe::listed("4, 9;x 4,0,-3"), [4, 9, 0]);
        assert_eq!(Wardrobe::listed(""), [0; 0]);
    }

    #[test]
    fn a_tag_somebody_has_already_is_none_more() {
        assert_eq!(with_tags(&tags(&["Uno"]), " uno "), None);
        assert_eq!(
            with_tags(&tags(&["Uno"]), " due "),
            Some(tags(&["Uno", "due"]))
        );
        assert_eq!(with_tags(&tags(&[""]), "a; b;;A"), Some(tags(&["a", "b"])));
        assert_eq!(with_tags(&tags(&["Uno"]), " ; "), None);
    }

    #[test]
    fn there_are_no_more_tags_than_there_is_room_for() {
        let full = tags(&[&"x".repeat(250)]);
        assert_eq!(with_tags(&full, "abcde"), None);
        assert_eq!(
            with_tags(&full, "abcd").map(|all| all.join(";").len()),
            Some(255)
        );
    }

    #[test]
    fn a_tag_goes_whatever_its_capitals() {
        assert_eq!(
            without_tags(&tags(&["Uno", "due"]), "UNO"),
            Some(tags(&["due"]))
        );
        assert_eq!(without_tags(&tags(&["Uno"]), "tre"), None);
        assert_eq!(without_tags(&tags(&[""]), ""), None);
        assert_eq!(without_tags(&tags(&["", "tre"]), "Tre"), Some(Vec::new()));
    }
}
