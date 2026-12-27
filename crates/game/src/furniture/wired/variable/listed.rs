//! The list of a room's variables that clients keep.
//!
//! A client that has the list already is only told what has changed about it, which it finds out by a number
//! each variable has for all there is to know about it.

use polaris_protocol::{PacketWriter, WriteError};

use super::{Holder, Maker, Variable};
use crate::furniture::ItemId;

/// The number of a variable that a box makes, among the sorts there are.
const MADE: i32 = 0;

/// A variable as it stands in that list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed<'a> {
    /// The box that makes it.
    pub id: ItemId,
    /// The variable.
    pub maker: &'a Maker,
}

/// What can be done with a variable, in the order in which the client is told.
#[derive(Debug, Clone, Copy)]
struct Uses {
    is_always_there: bool,
    has_value: bool,
    /// Whether a trigger can wait for it to change, which is so of what outlasts an occasion.
    is_lasting: bool,
}

impl Listed<'_> {
    const fn uses(&self) -> Uses {
        Uses {
            is_always_there: matches!(self.maker.of, Holder::Room),
            has_value: self.maker.has_value,
            is_lasting: !matches!(self.maker.of, Holder::Context),
        }
    }

    /// Whether the client can ask when it changed last. What goes with an occasion only changes if it is a
    /// number.
    const fn tells_changes(&self) -> bool {
        let uses = self.uses();
        uses.is_lasting || uses.has_value
    }

    /// What the client calls it.
    #[must_use]
    pub fn name(&self) -> String {
        Variable::Made(self.id).on_the_wire(self.maker.of)
    }

    /// The variables of some boxes in the order they are listed in. A box nobody has named makes none.
    #[must_use]
    pub fn all<'a>(makers: impl IntoIterator<Item = (ItemId, &'a Maker)>) -> Vec<Listed<'a>> {
        let named = makers.into_iter().filter(|(_, maker)| maker.is_named());
        let mut all: Vec<Listed<'a>> = named.map(|(id, maker)| Listed { id, maker }).collect();
        all.sort_by_cached_key(|listed| {
            let maker = listed.maker;
            let name = maker.name.to_lowercase();
            (maker.of.on_the_wire(), name, listed.name())
        });
        all
    }

    /// Writes all there is to know about it.
    pub(crate) fn write(&self, packet: &mut PacketWriter) -> Result<(), WriteError> {
        let uses = self.uses();
        packet.write_string(&self.name())?;
        packet.write_i32(MADE);
        packet.write_string(&self.maker.name)?;
        packet.write_i32(self.maker.availability());
        packet.write_i32(self.maker.of.on_the_wire());
        let is_hidden = false;
        let is_of_the_moment = false;
        for is_so in [
            uses.is_always_there,
            // What is always there is neither given nor taken.
            !uses.is_always_there,
            uses.has_value,
            // Whether its number can be changed.
            uses.has_value,
            uses.is_lasting,
            is_hidden,
            is_of_the_moment,
            // Whether it is known when it was got.
            true,
            self.tells_changes(),
            // Whether its numbers have names.
            false,
        ] {
            packet.write_bool(is_so);
        }
        Ok(())
    }

    /// The number that changes when anything about it does.
    #[must_use]
    pub fn digest(&self) -> i32 {
        let uses = self.uses();
        let flags = [
            (uses.has_value, 1),
            (uses.is_always_there, 16),
            (!uses.is_always_there, 32),
            (uses.has_value, 64),
            (uses.is_lasting, 128),
            (true, 512),
            (self.tells_changes(), 1_024),
        ];
        let flags = flags.into_iter().filter(|(is_so, _)| *is_so);
        let flags = flags.map(|(_, flag)| flag).sum();
        let no_names = 0;
        [
            digest_of(&self.maker.name),
            MADE,
            self.maker.availability(),
            self.maker.of.on_the_wire(),
            flags,
            no_names,
        ]
        .into_iter()
        .fold(digest_of(&self.name()), mixed)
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
