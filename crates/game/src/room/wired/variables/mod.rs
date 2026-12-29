//! The variables of a running room: who has which, and what it is for them.
//!
//! A [box](crate::furniture::wired::Maker) makes a variable, and as long as it is in the room, people,
//! furniture and the room itself can have it. Effects [change](changes) what they have, and all that does
//! with a variable what depends on another [reads](reading) it here. Some are [worked out](known) of others. What goes with an occasion is had by the
//! [stacks](scopes) that go off then, and is gone when they are done.
//!
//! # At once
//!
//! A trigger that waits for a variable has its stack go off in the middle of what changes it, and not when
//! that is done, as with anything else that comes of an effect. What a stack does to the same number more than
//! once is [put together](folds) first.
//!
//! # For good
//!
//! What a box makes for good is entered in the room's ledger whenever it changes, and handed back to the room
//! when it opens again.

mod aliases;
pub(super) mod changes;
mod choosing;
pub(super) mod commons;
pub(super) mod endings;
mod facts;
pub(super) mod folds;
mod known;
mod listing;
mod news;
mod pursuits;
pub(super) mod reading;
pub(super) mod scopes;
mod tables;
mod tools;
mod wording;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use commons::{SharedNews, Told};
pub(super) use facts::setting::Strides;
pub use tables::TableEntry;
pub use tools::{
    ByHand, CellQuery, Change, Face, HolderQuery, PieceWish, SetNumber, ToolWish, Upkeep, WebCall,
    WebRoom, WebSort, WebVariable,
};
pub(super) use tools::{Faces, Overviews};

use super::event::Who;
use super::{Wired, clock};
use crate::furniture::ItemId;
pub use crate::furniture::wired::Held;
use crate::furniture::wired::{Holder, Maker, Moments, Origins, Setup, Table, TableNews, Variable};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;

/// How many variables one of them can have, in a hotel that does not say.
pub(super) const USUALLY_HELD: usize = 200;

/// Something that can have a variable for longer than an occasion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Keeper {
    /// Somebody, by the number people, pets and bots are told apart by: people have their own, pets twice
    /// theirs below zero, and bots one less than that.
    Somebody(i32),
    /// Some furniture.
    Piece(ItemId),
    /// The room.
    Room,
}

impl Keeper {
    /// What sort of thing it is.
    #[must_use]
    pub const fn holder(self) -> Holder {
        match self {
            Self::Somebody(_) => Holder::User,
            Self::Piece(_) => Holder::Furni,
            Self::Room => Holder::Room,
        }
    }

    /// What sort of thing it is, as the creator tools have it, and the number people know it by.
    pub(super) const fn sort(self) -> (&'static str, i32) {
        match self {
            Self::Somebody(number) if number > 0 => ("user", number),
            Self::Somebody(number) => {
                let own = number.saturating_neg().div_euclid(2);
                (if number % 2 == 0 { "pet" } else { "bot" }, own)
            }
            Self::Piece(id) => ("furni", id.get()),
            Self::Room => ("room", 0),
        }
    }

    /// A pet, if it has a number that fits.
    fn pet(id: i32) -> Option<Self> {
        let number = id.checked_mul(-2).filter(|_| id > 0)?;
        Some(Self::Somebody(number))
    }

    /// A bot, if it has a number that fits.
    fn bot(id: i32) -> Option<Self> {
        let number = id.checked_mul(-2).filter(|_| id > 0)?;
        Some(Self::Somebody(number.checked_sub(1)?))
    }
}

/// What has to be remembered of the variables of a room for when it is closed.
#[derive(Debug, Clone, PartialEq)]
pub enum VariableEntry {
    /// Something has a variable, by the box that makes it, and this is what it is.
    Kept(Keeper, ItemId, Held),
    /// It has it no more.
    Lost(Keeper, ItemId),
    /// Something has one that is a table, and this is what is in it.
    Tabled(Keeper, ItemId, TableEntry),
    /// It has that no more.
    Untabled(Keeper, ItemId),
    /// Nothing has it any more, be it a table or not.
    Gone(ItemId, Holder),
}

/// What has become of a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Varied {
    pub(super) variable: Variable,
    pub(super) holder: Holder,
    pub(super) became: Moments,
    /// Its number before, and now.
    pub(super) numbers: (i32, i32),
    /// Where that came from: one of [`Origins`].
    pub(super) origin: u8,
    /// What has become of it if it is a table. All else is nothing then.
    pub(super) table: Option<TableNews>,
}

impl Varied {
    /// Whether something has it that did not, or counts as having got it.
    const fn is_new(&self) -> bool {
        self.became.has(Moments::GOT)
    }

    /// Whether something has it no more.
    const fn is_lost(&self) -> bool {
        self.became.has(Moments::LOST)
    }
}

/// Something, and a variable that it may have.
pub(super) type Place = (Keeper, ItemId);

/// What has which variables.
#[derive(Debug, Default)]
pub(super) struct Values {
    held: BTreeMap<Keeper, BTreeMap<ItemId, Held>>,
    /// The same of variables that are tables.
    tables: BTreeMap<Place, Arc<Table>>,
    /// What there is of others in the database that nobody can make out, and how many rows. Nothing takes their place.
    unread: BTreeMap<Place, usize>,
    /// When the room opened, in thousandths of a second since 1970.
    opened_at: i64,
    /// How often any of it has changed.
    changes: u64,
    /// Whether a variable is just being given to something, and what comes of that done.
    is_giving: bool,
    /// Who changes them just now, if it is not a box of the room: one of [`Origins`].
    origin: Option<u8>,
    /// The furniture that wired has been told lets others through. Nothing goes by that yet but boxes that ask.
    moving_freely: BTreeSet<ItemId>,
}

impl Values {
    pub(super) fn get(&self, (keeper, variable): Place) -> Option<&Held> {
        self.held.get(&keeper)?.get(&variable)
    }

    /// Whether something has any variable.
    pub(super) fn has_any(&self, keeper: Keeper) -> bool {
        self.held.contains_key(&keeper)
    }

    /// The number that is another whenever any of it has changed.
    pub(super) const fn changes(&self) -> u64 {
        self.changes
    }

    /// Who changes them just now.
    pub(super) fn origin(&self) -> u8 {
        self.origin.unwrap_or(Origins::WIRED)
    }

    /// Somebody else changes them from now on, or the boxes of the room if it is nobody. Says who did before.
    pub(super) const fn change_by(&mut self, origin: Option<u8>) -> Option<u8> {
        std::mem::replace(&mut self.origin, origin)
    }

    const fn have_changed(&mut self) {
        self.changes = self.changes.wrapping_add(1);
    }

    /// How many variables something has that `whether` is true of.
    fn count(&self, keeper: Keeper, whether: impl Fn(ItemId) -> bool) -> usize {
        let held = self.held.get(&keeper).into_iter().flat_map(BTreeMap::keys);
        held.filter(|&&variable| whether(variable)).count()
    }

    fn put(&mut self, (keeper, variable): Place, held: Held) {
        self.have_changed();
        self.held.entry(keeper).or_default().insert(variable, held);
    }

    fn take(&mut self, (keeper, variable): Place) -> Option<Held> {
        let held = self.held.get_mut(&keeper)?;
        let taken = held.remove(&variable);
        self.changes = self.changes.wrapping_add(1);
        if held.is_empty() {
            self.held.remove(&keeper);
        }
        taken
    }

    fn moves_freely(&self, id: ItemId) -> bool {
        self.moving_freely.contains(&id)
    }

    fn let_move_freely(&mut self, id: ItemId, is_free: bool) {
        if is_free {
            self.moving_freely.insert(id);
        } else {
            self.moving_freely.remove(&id);
        }
    }

    /// Lets go of whatever `whether` is not true of.
    fn retain(&mut self, mut whether: impl FnMut(Keeper, ItemId) -> bool) {
        self.have_changed();
        self.held.retain(|&keeper, held| {
            held.retain(|&variable, _| whether(keeper, variable));
            !held.is_empty()
        });
        self.tables
            .retain(|&(keeper, variable), _| whether(keeper, variable));
        self.unread
            .retain(|&(keeper, variable), _| whether(keeper, variable));
    }

    /// What has a variable, and what it is for them, in the order of their numbers.
    pub(in crate::room::wired) fn of(
        &self,
        variable: ItemId,
    ) -> impl Iterator<Item = (Keeper, Held)> {
        let held = self.held.iter();
        held.filter_map(move |(&keeper, held)| Some((keeper, *held.get(&variable)?)))
    }
}

impl Wired {
    /// Whether a box has something remembered for good, which is lost with it.
    pub(in crate::room) fn keeps_values(&self, id: ItemId) -> bool {
        let made = self.setup_of(id).and_then(Setup::made);
        made.is_some_and(|made| made.lasts.is_kept())
    }

    /// Whether what a box makes for some sort of thing is remembered for good.
    fn is_kept(&self, id: ItemId, holder: Holder) -> bool {
        let maker = self.maker(id, holder);
        maker.is_some_and(|maker| maker.lasts.is_kept())
    }

    /// What time it is, in thousandths of a second since 1970, as far as the room can tell.
    pub(super) fn time(&self) -> i64 {
        let gone_by = i64::try_from(clock::thousandths(self.clock.now()));
        let opened_at = self.values.opened_at;
        opened_at.saturating_add(gone_by.unwrap_or(i64::MAX))
    }

    /// The same in seconds.
    pub(in crate::room) fn seconds(&self) -> i32 {
        seconds(self.time())
    }

    /// What time it is, in seconds since 1970, so many thousandths of a second after the room was opened.
    pub(in crate::room) fn seconds_after(&self, thousandths: u64) -> i32 {
        let gone_by = i64::try_from(thousandths).unwrap_or(i64::MAX);
        seconds(self.values.opened_at.saturating_add(gone_by))
    }
}

/// Thousandths of a second as whole seconds.
fn seconds(thousandths: i64) -> i32 {
    i32::try_from(thousandths.div_euclid(1_000)).unwrap_or(i32::MAX)
}

impl<C: Client> Room<C> {
    /// The room with the variables that were remembered when it closed, `now` being the time in thousandths of
    /// a second since 1970. The boxes have to be [in it](Self::with_wired).
    ///
    /// Those whose box is gone, or does not make them for good any more, are forgotten, and so are those of
    /// furniture that is gone.
    #[must_use]
    pub fn with_variables(
        mut self,
        kept: impl IntoIterator<Item = (Keeper, ItemId, Held)>,
        now: i64,
    ) -> Self {
        self.wired.values.opened_at = now;
        self.wired.day = crate::room::syllabus::day(now.div_euclid(1_000));
        for (keeper, variable, held) in kept {
            let is_there = match keeper {
                Keeper::Piece(id) => self.ground.arrangement.item(id).is_some(),
                Keeper::Somebody(_) | Keeper::Room => true,
            };
            // What something has of another room is written down there.
            let is_own = self.wired.reference(variable).is_none();
            if is_there && is_own && self.wired.is_kept(variable, keeper.holder()) {
                self.wired.values.put((keeper, variable), held);
            } else if !(is_there && self.is_unset(variable)) {
                let entry = VariableEntry::Lost(keeper, variable);
                self.ledger.enter(Entry::Variable(entry));
            }
        }
        self
    }

    /// Whether a box is in the room, but nobody has set it as far as the room could tell.
    fn is_unset(&self, id: ItemId) -> bool {
        let placed = self.wired.boxes.get(&id);
        placed.is_some_and(|placed| placed.is_fresh)
    }

    /// What somebody keeps their variables under.
    pub(in crate::room) fn keeper_of(&self, who: Who) -> Option<Keeper> {
        match who {
            Who::Visitor(visit) => {
                let id = self.visitor(visit)?.profile.id;
                (id > 0).then_some(Keeper::Somebody(id))
            }
            Who::Bot(bot) => Keeper::bot(bot.get()),
            Who::Pet(pet) => Keeper::pet(pet.get()),
        }
    }

    /// Whoever keeps theirs under this, if they are in the room.
    pub(super) fn who_is(&self, keeper: Keeper) -> Option<Who> {
        let people = self.visitors.iter().map(|v| Who::Visitor(v.visit));
        let bots = self.residents.iter().map(|r| Who::Bot(r.bot.id));
        let pets = self.companions.iter().map(|c| Who::Pet(c.pet.id));
        let mut all = people.chain(bots).chain(pets);
        all.find(|&who| self.keeper_of(who) == Some(keeper))
    }

    /// Somebody has left. The room remembers what they have for good, for when they come back.
    pub(in crate::room) fn leave_variables(&mut self, keeper: Option<Keeper>) {
        let Some(keeper) = keeper else {
            return;
        };
        let mut values = std::mem::take(&mut self.wired.values);
        values.retain(|other, variable| {
            other != keeper || self.wired.is_kept(variable, Holder::User)
        });
        self.wired.values = values;
    }

    /// Some furniture is about to be taken out of the room. What it has goes, and if it makes a variable,
    /// nothing has that any more. No trigger hears of it.
    pub(in crate::room) fn drop_variables(&mut self, id: ItemId) {
        let mut values = std::mem::take(&mut self.wired.values);
        values.retain(|keeper, variable| {
            let is_its_own = keeper == Keeper::Piece(id);
            if is_its_own && self.wired.is_kept(variable, Holder::Furni) {
                let entry = if self.is_table(variable) {
                    VariableEntry::Untabled(keeper, variable)
                } else {
                    VariableEntry::Lost(keeper, variable)
                };
                self.ledger.enter(Entry::Variable(entry));
            }
            !is_its_own && variable != id
        });
        values.let_move_freely(id, false);
        self.wired.values = values;
        if let Some(Setup::Maker(maker)) = self.wired.setup(id).map(|setup| &**setup)
            && maker.lasts.is_kept()
        {
            self.note(VariableEntry::Gone(id, maker.of));
        }
        self.wired.commons.let_go(id);
    }

    /// A box that makes a variable has been set, and was set to something else `before`. What has it keeps it, for good or
    /// not as the box says now.
    pub(super) fn settle_variable(&mut self, id: ItemId, before: &Setup) {
        self.settle_reference(id, before);
        self.settle_tables(id);
        let Some(Setup::Maker(maker)) = self.wired.setup(id).map(|setup| &**setup) else {
            return;
        };
        let holder = maker.of;
        if maker.lasts.is_kept() {
            // Those that were for good are written down already, and other rooms have heard of those they could go by.
            let was_so = |before: &Maker| {
                before.of == holder
                    && before.lasts.is_kept()
                    && (before.is_shared() || !maker.is_shared())
            };
            if before.made().is_some_and(was_so) {
                return;
            }
            if maker.is_shared() {
                // Others may still have what they had when it was shared before.
                let of = self.own_id(id);
                let what = Told::Anew(holder);
                self.ledger.enter(Entry::Shared(SharedNews { of, what }));
            }
            let held: Vec<_> = self.wired.values.of(id).collect();
            for (keeper, held) in held {
                self.note(VariableEntry::Kept(keeper, id, held));
            }
            self.note_tables(id);
            return;
        }
        let gone = VariableEntry::Gone(id, holder);
        if before.made().is_some_and(Maker::is_shared) {
            self.note_shared(self.own_id(id), gone);
        } else {
            self.note(gone);
        }
        let mut values = std::mem::take(&mut self.wired.values);
        values.retain(|keeper, variable| {
            variable != id || holder != Holder::User || self.who_is(keeper).is_some()
        });
        self.wired.values = values;
    }

    /// What has a variable, by number, and what it is for them.
    pub(super) fn holders_of(&self, id: ItemId) -> Vec<(i32, Option<i32>)> {
        let holders = self.wired.values.of(id);
        let present = holders.filter(|&(keeper, _)| match keeper {
            Keeper::Somebody(_) => self.who_is(keeper).is_some(),
            Keeper::Piece(_) | Keeper::Room => true,
        });
        let numbered = present.map(|(keeper, held)| {
            let number = match keeper {
                Keeper::Somebody(number) => number,
                Keeper::Piece(piece) => piece.get(),
                Keeper::Room => 0,
            };
            let today = self.kept_today((keeper, id));
            (number, today.unwrap_or(held).number)
        });
        numbered.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Keeper;

    #[test]
    fn people_pets_and_bots_are_told_apart() {
        assert_eq!(Keeper::pet(3), Some(Keeper::Somebody(-6)));
        assert_eq!(Keeper::bot(3), Some(Keeper::Somebody(-7)));
        assert_eq!(Keeper::pet(0), None);
        assert_eq!(Keeper::bot(-1), None);
        assert_eq!(Keeper::pet(i32::MAX), None);
    }
}
