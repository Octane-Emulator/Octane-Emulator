//! What the rooms of one owner let each other go by.
//!
//! A room has variables that others can [refer to](Reference), and texts that hold in all of it. Both are its [offer](Offer),
//! and a room that goes by any of it has a copy of [those](Offers) it goes by. No room ever looks into another.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::Layout;
use super::gauge::Gauge;
use super::letters::{cut, on_one_line};
use super::setup::{Extra, Setup};
use super::variable::{
    Calendar, Captions, Echo, Holder, Lasting, Levels, Maker, Pointer, Trimmings,
};
use crate::furniture::{Arrangement, ItemId};

/// The longest name a text can have that holds in all of a room, in the client's units, and the longest such text.
const LONGEST_NAME: usize = 32;
const LONGEST_WORDS: usize = 100;

/// A variable that several rooms go by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SharedId {
    /// The room it belongs to.
    pub room: i32,
    /// The box there that makes it.
    pub item: ItemId,
}

impl SharedId {
    /// None at all.
    pub const NONE: Self = Self {
        room: 0,
        item: ItemId::new(0),
    };
}

/// What a box makes that has a variable of another room be one of this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The variable as it is here. It has a name of its own.
    pub made: Maker,
    /// The one it stands for.
    pub of: SharedId,
    /// What the other room was called when it was chosen, and the variable there.
    pub room_title: String,
    /// The same of the variable.
    pub name_there: String,
    /// Whether it is only read here.
    pub is_read_only: bool,
}

impl Reference {
    /// One that nobody has set.
    #[must_use]
    pub fn unset() -> Self {
        Self::new(Holder::User, String::new(), false)
    }

    /// One that stands for nothing yet. Only people and rooms have variables that others can go by.
    #[must_use]
    pub fn new(of: Holder, name: String, has_value: bool) -> Self {
        let of = match of {
            Holder::Room => Holder::Room,
            _ => Holder::User,
        };
        Self {
            made: Maker {
                of,
                name,
                has_value,
                table: None,
                lasts: Lasting::Shared,
            },
            of: SharedId::NONE,
            room_title: String::new(),
            name_there: String::new(),
            is_read_only: true,
        }
    }

    /// What a room is called, as it is kept.
    #[must_use]
    pub fn title(title: &str) -> String {
        on_one_line(trimmed(title))
    }
}

/// Which of what lies with a variable goes with it to other rooms. It has to be ticked both on the extra beside the
/// variable and on the one beside what refers to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ticks {
    /// What its numbers are called.
    pub names: bool,
    /// What is worked out of it.
    pub parts: bool,
    /// What is drawn beside whoever has it.
    pub drawings: bool,
}

impl Ticks {
    /// What any of two says.
    const fn or(self, other: Self) -> Self {
        Self {
            names: self.names || other.names,
            parts: self.parts || other.parts,
            drawings: self.drawings || other.drawings,
        }
    }

    /// What some extras say together, `chosen` picking those that count.
    pub(super) fn of<'a>(
        extras: impl IntoIterator<Item = &'a Extra>,
        chosen: impl Fn(&Extra) -> Option<Self>,
    ) -> Self {
        let ticks = extras.into_iter().filter_map(chosen);
        ticks.fold(Self::default(), Self::or)
    }
}

/// A text that is written into every message of a room by its name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notice {
    /// The name of its place. It is nowhere if that is empty.
    pub name: String,
    /// The text.
    pub words: Words,
}

/// Where the text comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    /// Somebody has typed it.
    Typed(String),
    /// It is that of another room.
    Of {
        /// Which room.
        room: i32,
        /// By which name it goes there.
        name: String,
        /// What it was when somebody chose it, for when that room says nothing.
        otherwise: String,
    },
}

impl Default for Words {
    fn default() -> Self {
        Self::Typed(String::new())
    }
}

impl Notice {
    /// A name as it is kept, be it typed or stored: without `$(...)` around it, and no longer than there is room for.
    #[must_use]
    pub fn name(typed: &str) -> String {
        let name = on_one_line(trimmed(typed));
        let has_lines = name.contains(['\u{85}', '\u{2028}', '\u{2029}']);
        let inside = name
            .strip_prefix("$(")
            .and_then(|name| name.strip_suffix(')'));
        let inside = inside.filter(|_| !has_lines);
        cut(inside.map_or(&*name, trimmed), LONGEST_NAME)
    }

    /// A text as it is kept.
    #[must_use]
    pub fn words(typed: &str) -> String {
        cut(&on_one_line(typed), LONGEST_WORDS)
    }

    /// The text on a form that has a name before it.
    #[must_use]
    pub fn words_on_form(typed: &str) -> String {
        Self::words(typed.split('\t').nth(1).unwrap_or_default())
    }

    /// The text of another room by a name there, `otherwise` being what it was. If there is no such room or no name it is
    /// one somebody has typed.
    #[must_use]
    pub fn of_room(name: String, room: i32, there: String, otherwise: String) -> Option<Self> {
        (room > 0 && !there.is_empty()).then_some(Self {
            name,
            words: Words::Of {
                room,
                name: there,
                otherwise,
            },
        })
    }
}

/// A text without what is empty around it, as the reference implementation goes by it.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|character| character <= ' ')
}

/// What a room lets the others of its owner go by.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offer {
    /// The room.
    pub room: i32,
    /// Whose that is.
    pub owner: i32,
    /// Its variables, in the order of the boxes that make them.
    pub variables: Vec<Offered>,
    /// The texts somebody has typed there, by name. Of several with one name it is the one of the first box.
    pub notices: Vec<(String, String)>,
}

/// A variable others can go by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The box that makes it.
    pub item: ItemId,
    /// The variable.
    pub made: Maker,
    /// What goes with it.
    pub lent: Lent,
}

/// What lies with a variable and goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lent {
    /// What its numbers are called.
    pub(super) captions: Vec<Captions>,
    /// How far one gets with them.
    pub(super) levels: Option<Levels>,
    /// What they say as times.
    pub(super) calendar: Option<Calendar>,
    /// What shows them beside people, each with the box that does.
    pub(super) gauges: Vec<(ItemId, Gauge)>,
}

impl Offer {
    /// What a room offers, `boxes` being those in it and `setup` what any of them is set to.
    #[must_use]
    pub fn of<'a>(
        (room, owner): (i32, i32),
        boxes: impl IntoIterator<Item = ItemId>,
        arrangement: &Arrangement,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Self {
        let mut offer = Self {
            room,
            owner,
            ..Self::default()
        };
        for item in boxes {
            match setup(item) {
                Some(Setup::Maker(made)) if made.is_shared() => {
                    let lies = arrangement.floor_item(item);
                    let lent = lies.map(|lies| Trimmings::lent(lies, arrangement, &setup));
                    offer.variables.push(Offered {
                        item,
                        made: made.clone(),
                        lent: lent.unwrap_or_default(),
                    });
                }
                Some(Setup::Extra(Extra::Notice(notice))) => offer.add(notice),
                _ => {}
            }
        }
        offer
    }

    /// Whether there is nothing to go by.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.variables.is_empty() && self.notices.is_empty()
    }

    fn add(&mut self, notice: &Notice) {
        let is_known = |name: &str| self.notices.iter().any(|(other, _)| other == name);
        if let Words::Typed(words) = &notice.words
            && !notice.name.is_empty()
            && !is_known(&notice.name)
        {
            self.notices
                .push((notice.name.clone(), Notice::words(words)));
        }
    }

    /// A variable it offers, if something of this sort has it.
    fn variable(&self, item: ItemId, holder: Holder) -> Option<&Offered> {
        let mut variables = self.variables.iter();
        variables.find(|offered| offered.item == item && offered.made.of == holder)
    }
}

impl Setup {
    /// The variable it makes, if it is a box that makes one.
    #[must_use]
    pub const fn made(&self) -> Option<&Maker> {
        match self {
            Self::Maker(made)
            | Self::Reference(Reference { made, .. })
            | Self::Echo(Echo { made, .. })
            | Self::Pointer(Pointer { made, .. }) => Some(made),
            _ => None,
        }
    }

    /// The other room it goes by, if it does.
    #[must_use]
    pub const fn goes_by(&self) -> Option<i32> {
        match self {
            Self::Reference(reference) if reference.of.room > 0 => Some(reference.of.room),
            Self::Extra(Extra::Notice(Notice {
                words: Words::Of { room, .. },
                ..
            })) => Some(*room),
            _ => None,
        }
    }
}

/// What the rooms offer that a room goes by.
#[derive(Debug, Clone, Default)]
pub struct Offers {
    /// Whose the room is. The others have to be theirs as well.
    owner: i32,
    by_room: BTreeMap<i32, Arc<Offer>>,
}

impl Offers {
    /// Says whose the room is.
    pub(crate) const fn belong_to(&mut self, owner: i32) {
        self.owner = owner;
    }

    /// A room offers this from now on.
    pub fn note(&mut self, offer: Arc<Offer>) {
        self.by_room.insert(offer.room, offer);
    }

    /// Lets go of all but these.
    pub(crate) fn keep(&mut self, rooms: &BTreeSet<i32>) {
        self.by_room.retain(|room, _| rooms.contains(room));
    }

    /// Whether there still is such a variable to go by.
    pub(crate) fn has(&self, id: SharedId, holder: Holder) -> bool {
        let offer = self.by_room.get(&id.room);
        offer.is_some_and(|offer| offer.variable(id.item, holder).is_some())
    }

    /// Whether there is, and it is still the table it was when it was chosen, if it is one.
    pub(crate) fn has_as_it_was(&self, reference: &Reference) -> bool {
        let SharedId { room, item } = reference.of;
        let offer = self.by_room.get(&room);
        let offered = offer.and_then(|offer| offer.variable(item, reference.made.of));
        offered.is_some_and(
            |offered| match (&offered.made.table, &reference.made.table) {
                (Some(now), Some(then)) => now.is_like(then),
                (None, None) => true,
                _ => false,
            },
        )
    }

    /// How a variable is laid out by now, if it is a table.
    pub(crate) fn table(&self, id: SharedId, holder: Holder) -> Option<&Arc<Layout>> {
        let offer = self.by_room.get(&id.room)?;
        offer.variable(id.item, holder)?.made.table.as_ref()
    }

    /// What goes with a variable.
    pub(super) fn lent(&self, reference: &Reference) -> Option<&Lent> {
        let SharedId { room, item } = reference.of;
        let offer = self.by_room.get(&room);
        let offer = offer.filter(|offer| offer.owner == self.owner)?;
        let offered = offer.variable(item, reference.made.of);
        offered.map(|offered| &offered.lent)
    }

    /// What a text is now.
    pub(crate) fn words<'a>(&'a self, words: &'a Words) -> &'a str {
        let (room, there, otherwise) = match words {
            Words::Typed(words) => return words,
            Words::Of {
                room,
                name,
                otherwise,
            } => (room, name, otherwise),
        };
        let offer = self.by_room.get(room);
        let offer = offer.filter(|offer| offer.owner == self.owner);
        let mut notices = offer.into_iter().flat_map(|offer| &offer.notices);
        let words = notices.find(|(name, _)| name == there);
        words.map_or(otherwise, |(_, words)| words)
    }
}

/// Another room of an owner, as somebody can choose from what it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbour {
    /// What it is called.
    pub title: String,
    /// What it offers.
    pub offer: Offer,
}

impl Neighbour {
    /// How many texts there are to choose from.
    const MOST_NOTICES: usize = 100;

    /// One that is called this.
    #[must_use]
    pub fn new(title: &str, offer: Offer) -> Self {
        Self {
            title: Reference::title(title),
            offer,
        }
    }

    /// The texts to choose from, each with its room, as they come.
    pub(super) fn notices(all: &[Self]) -> impl Iterator<Item = (&Self, &str, &str)> {
        let notices = all.iter().flat_map(|neighbour| {
            let notices = neighbour.offer.notices.iter();
            notices.map(move |(name, words)| (neighbour, name.as_str(), words.as_str()))
        });
        notices.take(Self::MOST_NOTICES)
    }

    /// The variables to choose from, room by room. Neither goes by whether letters are capitals.
    pub(super) fn variables(all: &[Self]) -> Vec<(&Self, &Offered)> {
        let mut variables: Vec<(&Self, &Offered)> = all
            .iter()
            .flat_map(|neighbour| {
                let variables = neighbour.offer.variables.iter();
                variables.map(move |offered| (neighbour, offered))
            })
            .collect();
        variables.sort_by_cached_key(|(neighbour, offered)| {
            let title = neighbour.title.to_uppercase().to_lowercase();
            let name = offered.made.name.to_uppercase().to_lowercase();
            (title, neighbour.offer.room, name, offered.item)
        });
        variables
    }

    /// A variable to choose from.
    pub(super) fn variable(
        all: &[Self],
        id: SharedId,
        holder: Holder,
    ) -> Option<(&Self, &Offered)> {
        let neighbour = all.iter().find(|other| other.offer.room == id.room)?;
        Some((neighbour, neighbour.offer.variable(id.item, holder)?))
    }

    /// The room that has a variable, if any does that can be chosen from.
    pub(super) fn room_of(all: &[Self], item: ItemId, holder: Holder) -> Option<i32> {
        let mut all = all.iter().map(|neighbour| &neighbour.offer);
        let offer = all.find(|offer| offer.variable(item, holder).is_some());
        offer.map(|offer| offer.room)
    }
}

#[cfg(test)]
mod tests {
    use super::Notice;

    #[test]
    fn a_name_is_what_is_in_the_brackets() {
        for (typed, kept) in [
            (" $(greeting) ", "greeting"),
            ("$( )", ""),
            ("$($(x))", "$(x)"),
            ("$(a)b)", "a)b"),
            ("$(a", "$(a"),
            ("\u{a0}$(a)", "\u{a0}$(a)"),
            ("Ab\tc\n", "Abc"),
        ] {
            assert_eq!(Notice::name(typed), kept);
        }
        assert_eq!(Notice::name(&"n".repeat(40)).len(), 32);
    }

    #[test]
    fn a_text_is_as_long_as_there_is_room_and_keeps_its_spaces() {
        assert_eq!(Notice::words_on_form("name\t  a b \tmore"), "  a b ");
        assert_eq!(Notice::words_on_form("name"), "");
        assert_eq!(Notice::words(&"n".repeat(140)).len(), 100);
    }
}
