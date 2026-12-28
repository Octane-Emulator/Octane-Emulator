//! All that is known of the variables the boxes of a room make.

use std::borrow::Cow;

use super::part::Trimmings;
use super::{Captions, Holder, Maker, Naming};
use crate::furniture::wired::setup::Setup;
use crate::furniture::wired::shared::{Offered, Offers, Reference};
use crate::furniture::wired::table::Layout;
use crate::furniture::{Arrangement, ItemId};

/// Where a variable comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    /// A box, which may be written to.
    Written,
    /// A box that has one of another room be one of this, only to be read.
    Read,
    /// It is worked out of another.
    WorkedOut,
}

/// A variable that a box makes, or that is worked out of such a one, with all that the boxes of the room say
/// about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described<'a> {
    pub(super) id: ItemId,
    pub(super) name: Cow<'a, str>,
    pub(super) of: Holder,
    /// How long it lasts, by the client's number.
    pub(super) availability: i32,
    pub(super) has_number: bool,
    /// Whether that can be set.
    pub(super) is_set: bool,
    pub(super) origin: Origin,
    /// What its numbers are called.
    pub(super) naming: Naming<'a>,
    /// How it is laid out, if it is a table, and all that say what its numbers are called.
    table: Option<&'a Layout>,
    captions: Vec<&'a Captions>,
}

impl<'a> Described<'a> {
    /// Whether it is this one, and whatever is of this sort has it.
    pub(in crate::furniture::wired) fn is(&self, id: ItemId, of: Holder) -> bool {
        self.id == id && self.of == of
    }

    /// The box that makes it.
    pub(in crate::furniture::wired) const fn id(&self) -> ItemId {
        self.id
    }

    /// What it is called.
    pub(in crate::furniture::wired) fn name(&self) -> &str {
        &self.name
    }

    /// What has it.
    pub(in crate::furniture::wired) const fn holder(&self) -> Holder {
        self.of
    }

    /// How it is laid out, if it is a table.
    pub(in crate::furniture::wired) const fn table(&self) -> Option<&'a Layout> {
        self.table
    }

    /// Whether it is remembered for good.
    pub(in crate::furniture::wired) const fn is_kept(&self) -> bool {
        self.availability >= 10
    }

    /// Whether it is another room's and only there to be read.
    pub(in crate::furniture::wired) const fn is_read_only(&self) -> bool {
        matches!(self.origin, Origin::Read)
    }

    /// Whether the numbers in some column are called something, if it is a table.
    pub(in crate::furniture::wired) fn has_names_in(&self, column: i32) -> bool {
        let captions = self.captions.iter().copied();
        self.table
            .is_some_and(|table| Naming::in_column(captions, table, column).is_there())
    }

    /// Something of a row that is marked for stacks that go off, by what a client calls it. It is no box that makes it,
    /// and it has a number below zero.
    pub(crate) const fn marked(number: i32, name: String, is_set: bool) -> Self {
        Self {
            id: ItemId::new(number),
            name: Cow::Owned(name),
            of: Holder::Context,
            availability: 0,
            has_number: true,
            is_set,
            origin: if is_set {
                Origin::Written
            } else {
                Origin::Read
            },
            naming: Naming::NONE,
            table: None,
            captions: Vec::new(),
        }
    }

    /// Whether it is a number.
    pub(in crate::furniture::wired) const fn has_number(&self) -> bool {
        self.has_number
    }

    /// Whether it is worked out of another.
    pub(in crate::furniture::wired) const fn is_worked_out(&self) -> bool {
        matches!(self.origin, Origin::WorkedOut)
    }

    /// Whether its numbers are called something.
    pub(in crate::furniture::wired) const fn has_names(&self) -> bool {
        self.has_number && self.naming.is_there()
    }

    /// The one a box makes, `naming` being what its numbers are called.
    pub(in crate::furniture::wired) fn made(
        id: ItemId,
        maker: &'a Maker,
        naming: Naming<'a>,
    ) -> Self {
        Self {
            id,
            name: Cow::Borrowed(&maker.name),
            of: maker.of,
            availability: maker.availability(),
            has_number: maker.has_value,
            is_set: maker.has_value,
            origin: Origin::Written,
            naming,
            table: maker.table.as_deref(),
            captions: Vec::new(),
        }
    }

    /// One of another room, as it is there. What its numbers are called is not said.
    pub(in crate::furniture::wired) fn offered(offered: &'a Offered) -> Self {
        let is_in_numbers = offered.made.is_in_numbers();
        Self {
            has_number: is_in_numbers,
            is_set: is_in_numbers,
            ..Self::made(offered.item, &offered.made, Naming::default())
        }
    }

    /// The one a box has be one of this room though it is another's, by what that was when it was chosen.
    pub(in crate::furniture::wired) fn referred_to(reference: &'a Reference) -> Self {
        let is_in_numbers = reference.made.is_in_numbers();
        Self {
            name: Cow::Borrowed(&reference.name_there),
            has_number: is_in_numbers,
            is_set: is_in_numbers,
            ..Self::made(reference.of.item, &reference.made, Naming::default())
        }
    }

    /// The one of a box and all that are worked out of it. There are none if nobody has named it.
    fn of(id: ItemId, setup: &'a Setup, trimmings: Trimmings<'a>) -> Vec<Self> {
        let is_read_only = matches!(setup, Setup::Reference(reference) if reference.is_read_only);
        let Some(maker) = setup.made() else {
            return Vec::new();
        };
        if !maker.is_named() {
            return Vec::new();
        }
        let parts = trimmings.parts(id, maker.of, maker.has_value, &maker.name);
        let parts = parts.into_iter().map(|(id, part, name)| Self {
            id,
            name: Cow::Owned(name),
            of: maker.of,
            availability: maker.availability(),
            has_number: !part.is_a_sign(),
            is_set: part.can_be_set() && !is_read_only,
            origin: Origin::WorkedOut,
            naming: Naming::default(),
            table: None,
            captions: Vec::new(),
        });
        let parts: Vec<Self> = parts.collect();
        let made = Self {
            captions: trimmings.captions,
            ..Self::made(id, maker, trimmings.naming)
        };
        let made = if is_read_only {
            Self {
                is_set: false,
                origin: Origin::Read,
                ..made
            }
        } else {
            made
        };
        std::iter::once(made).chain(parts).collect()
    }

    /// All that some boxes make, `offers` being what other rooms offer and `setup` what any box in the room is set to.
    pub fn all(
        boxes: impl IntoIterator<Item = ItemId>,
        arrangement: &Arrangement,
        offers: &'a Offers,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Vec<Self> {
        let described = boxes.into_iter().flat_map(|id| {
            let own = setup(id).filter(|setup| setup.made().is_some());
            let (Some(own), Some(lies)) = (own, arrangement.floor_item(id)) else {
                return Vec::new();
            };
            let trimmings = Trimmings::beside(lies, arrangement, offers, &setup);
            Self::of(id, own, trimmings)
        });
        described.collect()
    }
}
