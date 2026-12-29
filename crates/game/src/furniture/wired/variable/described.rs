//! All that is known of the variables the boxes of a room make.

use std::borrow::Cow;

use super::part::Trimmings;
use super::{Captions, Echo, Holder, Maker, Naming, Variable};
use crate::furniture::wired::pursuit::{Aim, Pursuit};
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
    /// A box that has it stand for whichever is called for while a stack goes off.
    Pointed,
    /// The hotel, which knows how far people are with what a box is about.
    Pursued,
}

/// What a variable that an echo stands for is like.
#[derive(Debug, Clone, Copy)]
struct Echoed {
    has_number: bool,
    is_fixed: bool,
    /// How long it lasts, by the client's number, if anybody says so.
    availability: Option<i32>,
}

impl Echoed {
    /// What is known of one that is not there any more: it is taken for a number.
    const MISSING: Self = Self {
        has_number: true,
        is_fixed: true,
        availability: None,
    };

    /// One that is there by itself, if it can be asked for.
    fn built_in(holder: Holder, name: &str) -> Option<Self> {
        let is_set = matches!(holder, Holder::User | Holder::Furni) && holder.can_set(name);
        holder.can_be_asked_for(name).then_some(Self {
            is_fixed: !is_set,
            ..Self::MISSING
        })
    }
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
    /// Whether it is another by one more name.
    pub(super) is_echo: bool,
    /// What its numbers are called.
    pub(super) naming: Naming<'a>,
    /// How it is laid out, if it is a table, and all that say what its numbers are called.
    table: Option<&'a Layout>,
    captions: Vec<&'a Captions>,
}

impl<'a> Described<'a> {
    /// Whether it is this one, and whatever is of this sort has it.
    pub(crate) fn is(&self, id: ItemId, of: Holder) -> bool {
        self.id == id && self.of == of
    }

    /// The box that makes it.
    pub(crate) const fn id(&self) -> ItemId {
        self.id
    }

    /// What it is called.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// What has it.
    pub(crate) const fn holder(&self) -> Holder {
        self.of
    }

    /// How it is laid out, if it is a table.
    pub(crate) const fn table(&self) -> Option<&'a Layout> {
        self.table
    }

    /// Whether it is remembered for good.
    pub(crate) const fn is_kept(&self) -> bool {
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

    /// Whether it stands for others while a stack goes off, and for nothing otherwise.
    pub(crate) const fn is_pointer(&self) -> bool {
        matches!(self.origin, Origin::Pointed)
    }

    /// Whether nothing can be done with it but read it.
    pub(crate) const fn is_fixed(&self) -> bool {
        match self.origin {
            Origin::Written | Origin::Pointed | Origin::Pursued => false,
            Origin::Read => true,
            Origin::WorkedOut => !self.is_set,
        }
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
            is_echo: false,
            naming: Naming::NONE,
            table: None,
            captions: Vec::new(),
        }
    }

    /// Whether it is a number.
    pub(crate) const fn has_number(&self) -> bool {
        self.has_number
    }

    /// Whether it is neither worked out of another nor another by one more name.
    pub(in crate::furniture::wired) const fn is_its_own(&self) -> bool {
        !self.is_worked_out() && !self.is_pointer() && !self.is_echo
    }

    /// Whether it is taken for one whose numbers are called nothing, though names for them lie beside it.
    pub(super) const fn is_unnamed(&self) -> bool {
        matches!(self.origin, Origin::Pointed | Origin::Pursued)
    }

    /// Whether it is worked out of another.
    pub(crate) const fn is_worked_out(&self) -> bool {
        matches!(self.origin, Origin::WorkedOut)
    }

    /// Whether any box says what its numbers are called, be there nothing on it.
    pub(crate) const fn is_named_by_boxes(&self) -> bool {
        !self.is_pointer() && self.naming.is_there()
    }

    /// How long it lasts, by the client's number.
    pub(crate) const fn availability(&self) -> i32 {
        self.availability
    }

    /// Whether it is another by one more name.
    pub(crate) const fn is_echo(&self) -> bool {
        self.is_echo
    }

    /// Has some be in the order of their names, whichever letters are capitals, and of their numbers.
    pub(crate) fn sort(variables: &mut [Self]) {
        variables.sort_by_cached_key(|known| (known.name.to_lowercase(), known.id));
    }

    /// Whether its numbers are called something.
    pub(in crate::furniture::wired) const fn has_names(&self) -> bool {
        self.has_number && !self.is_unnamed() && self.naming.is_there()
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
            is_echo: false,
            naming,
            table: maker.table.as_deref(),
            captions: Vec::new(),
        }
    }

    /// How far people are with a quest, a row of quests or a task of the day. How many of a row are completed only changes
    /// when one is.
    fn pursued(id: ItemId, pursuit: &'a Pursuit, naming: Naming<'a>) -> Self {
        Self {
            id,
            name: Cow::Borrowed(&pursuit.name),
            of: Holder::User,
            availability: 0,
            has_number: true,
            is_set: pursuit.of != Aim::Chain,
            origin: Origin::Pursued,
            is_echo: false,
            naming,
            table: None,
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
        if matches!(setup, Setup::Pointer(_)) {
            return vec![Self {
                origin: Origin::Pointed,
                availability: 0,
                ..Self::made(id, maker, trimmings.naming)
            }];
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
            is_echo: false,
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

    /// An echo of something. Nothing is worked out of it.
    fn echo((id, echo, naming): (ItemId, &'a Echo, Naming<'a>), there: Echoed) -> Self {
        Self {
            has_number: there.has_number,
            is_set: there.has_number && !there.is_fixed,
            origin: if there.is_fixed {
                Origin::Read
            } else {
                Origin::Written
            },
            is_echo: true,
            availability: there
                .availability
                .unwrap_or_else(|| echo.made.availability()),
            ..Self::made(id, &echo.made, naming)
        }
    }

    /// The variable an echo stands for, if it is known by now.
    fn echoed(echo: &Echo, all: &[Self]) -> Option<Echoed> {
        let holder = echo.made.of;
        let id = match echo.of.as_ref()? {
            Variable::BuiltIn(name) => return Echoed::built_in(holder, name),
            Variable::Made(id) => *id,
        };
        let there = all.iter().find(|known| known.is(id, holder))?;
        Some(Echoed {
            has_number: there.has_number,
            is_fixed: there.is_fixed(),
            availability: Some(there.availability),
        })
    }

    /// All that some boxes make, `offers` being what other rooms offer and `setup` what any box in the room is set to.
    pub fn all(
        boxes: impl IntoIterator<Item = ItemId>,
        arrangement: &Arrangement,
        offers: &'a Offers,
        setup: impl Fn(ItemId) -> Option<&'a Setup>,
    ) -> Vec<Self> {
        let (mut all, mut echoes) = (Vec::new(), Vec::new());
        for id in boxes {
            let own = setup(id).filter(|setup| match setup {
                Setup::Pursuit(pursuit) => pursuit.is_linked(),
                setup => setup.made().is_some(),
            });
            let (Some(own), Some(lies)) = (own, arrangement.floor_item(id)) else {
                continue;
            };
            let trimmings = Trimmings::beside(lies, arrangement, offers, &setup);
            match own {
                Setup::Echo(echo) if echo.made.is_named() => {
                    echoes.push((id, echo, trimmings.naming));
                }
                Setup::Pursuit(pursuit) => {
                    all.push(Self::pursued(id, pursuit, trimmings.naming));
                }
                _ => all.extend(Self::of(id, own, trimmings)),
            }
        }
        // An echo may stand for another that comes after it.
        loop {
            let before = echoes.len();
            let (mut found, mut others) = (Vec::new(), Vec::new());
            for echo in echoes {
                match Self::echoed(echo.1, &all) {
                    Some(there) => found.push(Self::echo(echo, there)),
                    None => others.push(echo),
                }
            }
            all.extend(found);
            echoes = others;
            if echoes.len() == before {
                break;
            }
        }
        let lost = echoes.into_iter();
        all.extend(lost.map(|echo| Self::echo(echo, Echoed::MISSING)));
        all
    }
}
