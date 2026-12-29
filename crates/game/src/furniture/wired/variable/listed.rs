//! The list of a room's variables that clients keep.
//!
//! A client that has the list already is only told what has changed about it, which it finds out by a number
//! each variable has for all there is to know about it.

use std::borrow::Cow;

use polaris_protocol::{PacketWriter, WriteError};

use super::built_in::{self, BuiltIn};
use super::described::Origin;
use super::{Described, Holder, Naming, Variable};

/// What a variable is by the client's numbers: made by a box, there by itself, worked out of another, or there
/// by itself and about something that not every room has.
const MADE: i32 = 0;
const BUILT_IN: i32 = 1;
const PART: i32 = 2;
const SPECIAL: i32 = 3;

/// How long an echo lasts, by the client's number, however long what it stands for does.
const ECHO: i32 = 21;

/// What the numbers of a variable are called.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Texts<'a> {
    /// Whether they are called anything, which does not take any name.
    are_there: bool,
    names: Cow<'a, [(i32, &'a str)]>,
    /// What all others are called.
    others: Option<String>,
    /// Whether the client is told of the names though there are none.
    are_always_told: bool,
}

impl<'a> Texts<'a> {
    fn of(naming: &Naming<'a>) -> Self {
        Self {
            are_there: naming.is_there(),
            names: Cow::Owned(naming.names()),
            others: naming.name_of_others(),
            are_always_told: false,
        }
    }

    /// Those of a variable that is no number of its own, but has names beside it all the same.
    fn beside(naming: &Naming<'a>) -> Self {
        Self {
            are_there: false,
            ..Self::of(naming)
        }
    }

    const fn known(names: Option<&'static [(i32, &'static str)]>) -> Self {
        Self {
            are_there: names.is_some(),
            names: Cow::Borrowed(match names {
                Some(names) => names,
                None => &[],
            }),
            others: None,
            are_always_told: names.is_some(),
        }
    }

    fn are_told(&self) -> bool {
        self.are_always_told || !self.names.is_empty()
    }
}

/// A variable as it stands in that list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'a> {
    /// What the client calls it.
    id: String,
    sort: i32,
    /// What people read.
    name: Cow<'a, str>,
    /// How long it lasts, by the client's number.
    availability: i32,
    holder: Holder,
    uses: Uses,
    texts: Texts<'a>,
    /// Whether nobody here can do anything with it but read it.
    is_fixed: bool,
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
    /// Of a variable that a box makes, or that is worked out of one. What goes with an occasion cannot be waited
    /// for, and only changes if it is a number.
    const fn of_made(variable: &Described<'_>) -> Self {
        let is_always_there = matches!(variable.of, Holder::Room);
        let is_lasting = !matches!(variable.of, Holder::Context);
        let is_pointer = variable.is_pointer();
        // When whatever a pointer stands for was got is only known of what goes with an occasion.
        let is_untimed = variable.is_worked_out() || (is_pointer && is_lasting);
        Self {
            is_always_there,
            is_given: !is_always_there
                && matches!(
                    variable.origin,
                    Origin::Written | Origin::Pointed | Origin::Pursued
                ),
            has_number: variable.has_number,
            is_set: variable.is_set,
            is_awaited: is_lasting && !is_pointer,
            is_hidden: false,
            is_of_the_moment: is_pointer,
            tells_age: !is_untimed,
            tells_changes: !is_untimed && (is_lasting || variable.has_number),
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
    /// One that a box makes, or that is worked out of such a one.
    pub(in crate::furniture::wired) fn made(variable: Described<'a>) -> Self {
        Self {
            id: Variable::Made(variable.id).on_the_wire(variable.of),
            sort: if variable.is_worked_out() { PART } else { MADE },
            uses: Uses::of_made(&variable),
            texts: if variable.is_unnamed() {
                Texts::beside(&variable.naming)
            } else {
                Texts::of(&variable.naming)
            },
            is_fixed: variable.is_fixed(),
            name: variable.name,
            availability: if variable.is_echo {
                ECHO
            } else {
                variable.availability
            },
            holder: variable.of,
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

    /// The variables of the boxes in the order they are listed in, and then those that are there by
    /// themselves.
    ///
    /// Those about something that not every room has are hidden where `is_had` says that nothing has them.
    #[must_use]
    pub fn all(
        made: impl IntoIterator<Item = Described<'a>>,
        is_had: impl Fn(Holder, &str) -> bool,
    ) -> Vec<Self> {
        let mut all: Vec<Self> = made.into_iter().map(Self::made).collect();
        all.sort_by_cached_key(|listed| {
            let name = listed.name.to_lowercase();
            (listed.holder.on_the_wire(), name, listed.id.clone())
        });
        all.extend(built_in::listed().map(|(holder, number, variable)| {
            let is_special = variable.is_special();
            let is_hidden = is_special && !is_had(holder, variable.name());
            let uses = Uses::of_built_in(variable, is_hidden);
            Self {
                id: number.to_owned(),
                sort: if is_special { SPECIAL } else { BUILT_IN },
                name: Cow::Borrowed(variable.shown()),
                availability: 0,
                holder,
                uses,
                texts: Texts::known(variable.texts()),
                is_fixed: !uses.is_set,
            }
        }));
        all
    }

    /// Writes all there is to know about it.
    pub(crate) fn write(&self, packet: &mut PacketWriter) -> Result<(), WriteError> {
        packet.write_string(&self.id)?;
        packet.write_i32(self.sort);
        packet.write_string(&self.name)?;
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
            self.texts.are_told(),
        ] {
            packet.write_bool(is_so);
        }
        if self.texts.are_told() {
            let names = &self.texts.names;
            packet.write_i32(i32::try_from(names.len()).unwrap_or(i32::MAX));
            for (number, text) in names.iter() {
                packet.write_i32(*number);
                packet.write_string(text)?;
            }
            packet.write_bool(self.texts.others.is_some());
            if let Some(others) = &self.texts.others {
                packet.write_string(others)?;
            }
        }
        Ok(())
    }

    /// The number that changes when anything about it does.
    #[must_use]
    pub fn digest(&self) -> i32 {
        let uses = self.uses;
        let flags = [
            (uses.has_number, 1),
            (self.texts.are_there, 2),
            (self.is_fixed, 4),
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
        let others = self.texts.others.as_deref().map_or(0, digest_of);
        let own = [
            digest_of(&self.name),
            self.sort,
            self.availability,
            self.holder.on_the_wire(),
            flags,
            others,
        ];
        let own = own.into_iter().fold(digest_of(&self.id), mixed);
        let texts = self.texts.names.iter();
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
