//! Waiting for a variable to change.

use super::{Holder, Variable};
use crate::furniture::ItemId;
use crate::furniture::wired::table::{TableNews, TableWatch};

/// What can become of a variable, any of which a trigger can wait for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moments(u8);

impl Moments {
    /// None of it.
    pub(crate) const NONE: Self = Self(0);
    /// Something gets it.
    pub const GOT: Self = Self(1);
    /// Its number is set, whatever it was.
    pub const SET: Self = Self(2);
    /// Something loses it.
    pub const LOST: Self = Self(4);
    /// Its number is greater than it was.
    pub const RAISED: Self = Self(8);
    /// Its number is less.
    pub const LOWERED: Self = Self(16);
    /// Its number is the same.
    pub const SAME: Self = Self(32);
    /// All of it.
    pub const ALL: Self = Self(63);

    /// What was said of each.
    #[must_use]
    pub fn of(said: &[(Self, bool)]) -> Self {
        let said = said.iter().filter(|(_, is_so)| *is_so);
        said.fold(Self(0), |all, (one, _)| Self(all.0 | one.0))
    }

    /// These and another.
    pub(crate) const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether this is among them.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Without some of them.
    #[must_use]
    const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Where something came from that changed a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Origins(Option<u8>);

impl Origins {
    /// Wherever it came from.
    pub const ANY: Self = Self(None);
    /// The boxes of this room.
    pub const WIRED: u8 = 1;
    /// Whoever has the key of a room, over the web.
    pub const WEB: u8 = 2;
    /// Somebody in the creator tools.
    pub const TOOLS: u8 = 4;
    /// Another room that goes by the same variable.
    pub const ROOMS: u8 = 8;

    /// Those with a number as they are stored.
    #[must_use]
    pub fn of(number: i32) -> Self {
        Self(u8::try_from(number & 15).ok().filter(|_| number >= 0))
    }

    /// Those the client knows by a number. Two of them are the other way round there.
    #[must_use]
    pub fn sent(number: i32) -> Self {
        Self(Self::of(number).0.map(turned))
    }

    /// The number they are stored by.
    #[must_use]
    pub fn number(self) -> i32 {
        self.0.map_or(-1, i32::from)
    }

    /// The number the client knows them by. It has none for nowhere.
    #[must_use]
    pub fn on_the_wire(self) -> i32 {
        let origins = self.0.filter(|&origins| origins != 0);
        origins.map_or(-1, |origins| turned(origins).into())
    }

    /// The number messages have for one of these, which is that of its name on the client's list.
    pub(crate) const fn named(origin: u8) -> i64 {
        match origin {
            Self::ROOMS => 1,
            Self::TOOLS => 2,
            Self::WEB => 3,
            _ => 0,
        }
    }

    /// Whether a change from there counts. If nowhere is said it is wherever it came from.
    #[must_use]
    pub const fn has(self, origin: u8) -> bool {
        match self.0 {
            None | Some(0) => true,
            Some(origins) => origins & origin != 0,
        }
    }
}

/// The origins with those from other rooms and from outside changed for each other.
const fn turned(origins: u8) -> u8 {
    (origins & 0b0101) | ((origins & 0b0010) << 2) | ((origins & 0b1000) >> 2)
}

/// What a trigger waits for that waits for a variable to change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariableWatch {
    /// The variable.
    pub variable: Option<Variable>,
    /// What has it.
    pub holder: Holder,
    /// What has to become of it.
    pub moments: Moments,
    /// Where that has to come from.
    pub origins: Origins,
    /// Whether it waits for the variables of the boxes that were picked, and not for that one.
    pub is_by_picks: bool,
    /// The boxes that were picked.
    pub items: Vec<ItemId>,
    /// What has to become of it if it is a whole table, if somebody has said so.
    pub table: Option<TableWatch>,
}

impl VariableWatch {
    /// The variables of furniture that are there by themselves, but only while it flies.
    const FLEETING: [&str; 4] = [
        "@projectile.animation.tiles_travelled",
        "@projectile.animation.user_collisions",
        "@projectile.animation.furni_collisions",
        "@projectile.animation.is_travelling",
    ];

    pub(in crate::furniture::wired) fn fresh() -> Self {
        Self {
            moments: Moments::ALL,
            ..Self::default()
        }
    }

    /// Whether this is a variable it waits for, or the one that stands for, if it is an [`Echo`](super::Echo).
    fn is_about(&self, variable: &Variable, holder: Holder, echoed: Option<ItemId>) -> bool {
        let is_echoed = |id| matches!(variable, Variable::Made(made) if *made == id);
        if self.is_by_picks {
            matches!(variable, Variable::Made(id) if self.items.contains(id))
        } else {
            self.holder == holder
                && (self.variable.as_ref() == Some(variable) || echoed.is_some_and(is_echoed))
        }
    }

    /// Whether it waits for what has become of a table because of what was done there.
    pub(crate) fn awaits_table(
        &self,
        variable: &Variable,
        holder: Holder,
        news: &TableNews,
        origin: u8,
    ) -> bool {
        let table = self.table.unwrap_or_default();
        self.is_about(variable, holder, None) && self.origins.has(origin) && table.awaits(news)
    }

    /// Whether it waits for what has become of a variable because of what was done there. If it waits for an echo it does so
    /// for what that has `echoed` as well.
    pub(crate) fn awaits(
        &self,
        variable: &Variable,
        holder: Holder,
        became: Moments,
        origin: u8,
        echoed: Option<ItemId>,
    ) -> bool {
        let has = |moment| became.has(moment) && self.moments.has(moment);
        let is_changed = || {
            let ways = [Moments::RAISED, Moments::LOWERED, Moments::SAME];
            self.moments.has(Moments::SET) && ways.into_iter().any(has)
        };
        self.is_about(variable, holder, echoed)
            && self.origins.has(origin)
            && (has(Moments::GOT) || has(Moments::LOST) || is_changed())
    }

    /// The same without what cannot become of the variable. The room always has its own, and so does
    /// everything what is there by itself.
    #[must_use]
    pub fn settled(mut self) -> Self {
        if !self.moments.has(Moments::SET) {
            let kinds = Moments(Moments::RAISED.0 | Moments::LOWERED.0 | Moments::SAME.0);
            self.moments = self.moments.without(kinds);
        }
        let is_always_there = match &self.variable {
            Some(Variable::BuiltIn(name)) => {
                self.holder != Holder::Furni || !Self::FLEETING.contains(&name.as_str())
            }
            _ => false,
        };
        if !self.is_by_picks && (self.holder == Holder::Room || is_always_there) {
            self.moments = self
                .moments
                .without(Moments(Moments::GOT.0 | Moments::LOST.0));
        }
        self
    }

    /// Whether it waits for anything at all.
    pub(in crate::furniture::wired) const fn waits(&self) -> bool {
        self.moments.0 & (Moments::GOT.0 | Moments::SET.0 | Moments::LOST.0) != 0
    }
}
