//! The list of a room's variables that clients keep.
//!
//! A client that has the list already is only told what has changed about it, which it finds out by a number
//! each variable has for all there is to know about it.

use polaris_protocol::{PacketWriter, WriteError};

use super::built_in::{self, BuiltIn};
use super::{Holder, Maker, Variable};
use crate::furniture::ItemId;

/// What a variable is by the client's numbers: made by a box, there by itself, or that and about something
/// that not every room has.
const MADE: i32 = 0;
const BUILT_IN: i32 = 1;
const SPECIAL: i32 = 3;

/// What its numbers are called, if they are called anything.
type Texts = Option<&'static [(i32, &'static str)]>;

/// A variable as it stands in that list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'a> {
    /// What the client calls it.
    id: String,
    sort: i32,
    /// What people read.
    name: &'a str,
    /// How long it lasts, by the client's number.
    availability: i32,
    holder: Holder,
    uses: Uses,
    texts: Texts,
}

/// What can be done with a variable, in the order in which the client is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are the ones the client is told, and nothing else knows them"
)]
struct Uses {
    is_always_there: bool,
    /// Whether it can be given and taken.
    is_given: bool,
    has_number: bool,
    /// Whether that can be changed.
    is_set: bool,
    /// Whether a trigger can wait for it.
    is_awaited: bool,
    is_hidden: bool,
    /// Whether it is only there while a stack goes off.
    is_of_the_moment: bool,
    /// Whether it is known when it was got.
    tells_age: bool,
    /// Whether it is known when it changed last.
    tells_changes: bool,
}

impl Uses {
    /// Of a variable that a box makes. What goes with an occasion cannot be waited for, and only changes if
    /// it is a number.
    const fn of_made(maker: &Maker) -> Self {
        let is_always_there = matches!(maker.of, Holder::Room);
        let is_lasting = !matches!(maker.of, Holder::Context);
        Self {
            is_always_there,
            is_given: !is_always_there,
            has_number: maker.has_value,
            is_set: maker.has_value,
            is_awaited: is_lasting,
            is_hidden: false,
            is_of_the_moment: false,
            tells_age: true,
            tells_changes: is_lasting || maker.has_value,
        }
    }

    fn of_built_in(variable: &BuiltIn, is_hidden: bool) -> Self {
        let is_set = variable.has_number() && variable.can_be_set();
        Self {
            is_always_there: variable.is_always_there(),
            is_given: variable.can_be_given(),
            has_number: variable.has_number(),
            is_set,
            // Rights come and go though there is no number to them.
            is_awaited: is_set || variable.is_rights(),
            is_hidden,
            is_of_the_moment: false,
            tells_age: false,
            tells_changes: false,
        }
    }
}

impl<'a> Listed<'a> {
    /// The one a box makes.
    pub(in crate::furniture::wired) fn made(id: ItemId, maker: &'a Maker) -> Self {
        Self {
            id: Variable::Made(id).on_the_wire(maker.of),
            sort: MADE,
            name: &maker.name,
            availability: maker.availability(),
            holder: maker.of,
            uses: Uses::of_made(maker),
            texts: None,
        }
    }

    /// What has it.
    pub(in crate::furniture::wired) const fn holder(&self) -> Holder {
        self.holder
    }

    /// What the client calls it.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The variables of some boxes in the order they are listed in, and then those that are there by
    /// themselves. A box nobody has named makes none.
    ///
    /// Those about something that not every room has are hidden where `is_had` says that nothing has them.
    #[must_use]
    pub fn all(
        makers: impl IntoIterator<Item = (ItemId, &'a Maker)>,
        is_had: impl Fn(Holder, &str) -> bool,
    ) -> Vec<Self> {
        let named = makers.into_iter().filter(|(_, maker)| maker.is_named());
        let mut all: Vec<Self> = named.map(|(id, maker)| Self::made(id, maker)).collect();
        all.sort_by_cached_key(|listed| {
            let name = listed.name.to_lowercase();
            (listed.holder.on_the_wire(), name, listed.id.clone())
        });
        all.extend(built_in::listed().map(|(holder, number, variable)| {
            let is_special = variable.is_special();
            let is_hidden = is_special && !is_had(holder, variable.name());
            Self {
                id: number.to_owned(),
                sort: if is_special { SPECIAL } else { BUILT_IN },
                name: variable.shown(),
                availability: 0,
                holder,
                uses: Uses::of_built_in(variable, is_hidden),
                texts: variable.texts(),
            }
        }));
        all
    }

    /// Writes all there is to know about it.
    pub(crate) fn write(&self, packet: &mut PacketWriter) -> Result<(), WriteError> {
        packet.write_string(&self.id)?;
        packet.write_i32(self.sort);
        packet.write_string(self.name)?;
        packet.write_i32(self.availability);
        packet.write_i32(self.holder.on_the_wire());
        let uses = self.uses;
        for is_so in [
            uses.is_always_there,
            uses.is_given,
            uses.has_number,
            uses.is_set,
            uses.is_awaited,
            uses.is_hidden,
            uses.is_of_the_moment,
            uses.tells_age,
            uses.tells_changes,
            self.texts.is_some(),
        ] {
            packet.write_bool(is_so);
        }
        if let Some(texts) = self.texts {
            packet.write_i32(i32::try_from(texts.len()).unwrap_or(i32::MAX));
            for (number, text) in texts {
                packet.write_i32(*number);
                packet.write_string(text)?;
            }
            // Whether there is a text for all other numbers.
            packet.write_bool(false);
        }
        Ok(())
    }

    /// The number that changes when anything about it does.
    #[must_use]
    pub fn digest(&self) -> i32 {
        let uses = self.uses;
        let is_fixed = self.sort != MADE && !uses.is_set;
        let flags = [
            (uses.has_number, 1),
            (self.texts.is_some(), 2),
            (is_fixed, 4),
            (uses.is_of_the_moment, 8),
            (uses.is_always_there, 16),
            (uses.is_given, 32),
            (uses.is_set, 64),
            (uses.is_awaited, 128),
            (uses.is_hidden, 256),
            (uses.tells_age, 512),
            (uses.tells_changes, 1_024),
        ];
        let flags = flags.into_iter().filter(|(is_so, _)| *is_so);
        let flags = flags.map(|(_, flag)| flag).sum();
        let for_all_others = 0;
        let own = [
            digest_of(self.name),
            self.sort,
            self.availability,
            self.holder.on_the_wire(),
            flags,
            for_all_others,
        ];
        let own = own.into_iter().fold(digest_of(&self.id), mixed);
        let texts = self.texts.into_iter().flatten();
        texts.fold(own, |all, (number, text)| {
            mixed(mixed(all, *number), digest_of(text))
        })
    }

    /// The number that changes when any of a list does.
    #[must_use]
    pub fn digest_of_all(all: &[Self]) -> i32 {
        let count = i32::try_from(all.len()).unwrap_or(i32::MAX);
        all.iter().map(Self::digest).fold(count, mixed)
    }
}

const fn mixed(all: i32, next: i32) -> i32 {
    all.wrapping_mul(31).wrapping_add(next)
}

/// The number of a text, by the client's units.
fn digest_of(text: &str) -> i32 {
    text.encode_utf16().map(i32::from).fold(0, mixed)
}
