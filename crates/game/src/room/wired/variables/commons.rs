//! Variables and texts that several rooms go by.
//!
//! Rooms do not look into one another. Each [declares](Room::declare) what it offers and which rooms it goes by, and has a
//! copy of what those have. Whatever it writes to a variable that others go by it writes to its own copy and tells the
//! hotel, which has the others hear of it.
//!
//! # Whose number counts
//!
//! Two rooms may write to one variable at the same time, before either has heard of the other. The one the hotel
//! hears of last counts, as in the database. So that both come to the same, whoever has written something hears of that as
//! well, and until then does not go by what others have written: they were before it. Nor does a room write to a variable
//! while it is still being looked up what that is.
//!
//! # Nobody hears anything twice
//!
//! What the triggers of a room do at once because of something in another is not told to others again, or two rooms would
//! answer each other for ever. What they do later is, as in the reference implementation.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::tables::MOST_CELLS;
use super::{Held, Keeper, Place, TableEntry, VariableEntry, Varied};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Holder, Layout, Moments, Offer, Offers, Origins, Reference, Setup, SharedId, StoredRows, Table,
    Variable,
};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;
use crate::room::wired::event::{Cause, Event};

/// What becomes of a variable that several rooms go by.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedNews {
    /// The variable.
    pub of: SharedId,
    /// What it is about.
    pub what: Told,
}

/// What a room says of such a variable, or hears.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// Something has it, and this is what it is.
    Kept(Keeper, Held),
    /// It has it no more.
    Lost(Keeper),
    /// It is a table, and this is what is in that of something now.
    Tabled(Keeper, Arc<Table>, i32),
    /// Something has its table no more.
    Untabled(Keeper),
    /// Nothing of this sort has it any more.
    Gone(Holder),
    /// All there is of it is about to be told, and whatever anybody knew of it is not so any more.
    Anew(Holder),
    /// Triggers can go off for what has become of it, which has been said already.
    Became {
        /// What has it.
        keeper: Keeper,
        /// What that is.
        moments: Moments,
        /// Its number before, and now.
        numbers: (i32, i32),
    },
}

impl SharedNews {
    /// What the database is to know of it, if anything. If it is a table that was told of `before`, only the rows are written
    /// that are others now.
    ///
    /// Two rooms may have changed different rows of one, and what is told of last counts for all of it.
    #[must_use]
    pub fn entry(&self, before: Option<&Table>) -> Option<VariableEntry> {
        let item = self.of.item;
        match &self.what {
            Told::Kept(keeper, held) => Some(VariableEntry::Kept(*keeper, item, *held)),
            Told::Lost(keeper) => Some(VariableEntry::Lost(*keeper, item)),
            Told::Tabled(keeper, table, at) => {
                let before = before.filter(|before| before.layout() == table.layout());
                let entry = TableEntry {
                    table: Arc::clone(table),
                    touched: before.map(|before| table.places_unlike(before)),
                    at: *at,
                };
                Some(VariableEntry::Tabled(*keeper, item, entry))
            }
            Told::Untabled(keeper) => Some(VariableEntry::Untabled(*keeper, item)),
            Told::Gone(holder) => Some(VariableEntry::Gone(item, *holder)),
            Told::Anew(_) | Told::Became { .. } => None,
        }
    }

    /// Whether it says what something has now, which whoever says it waits to hear back.
    #[must_use]
    pub const fn is_state(&self) -> bool {
        !matches!(
            self.what,
            Told::Gone(_) | Told::Anew(_) | Told::Became { .. }
        )
    }
}

/// What a room goes by that others have.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Needs {
    /// The other rooms.
    pub rooms: BTreeSet<i32>,
    /// Their variables.
    pub variables: BTreeSet<SharedId>,
}

impl Needs {
    /// What the boxes of a room go by, by what they are set to.
    #[must_use]
    pub fn of<'a>(room: i32, setups: impl IntoIterator<Item = &'a Setup>) -> Self {
        let mut needs = Self::default();
        for setup in setups {
            let Some(other) = setup.goes_by().filter(|&other| other != room) else {
                continue;
            };
            needs.rooms.insert(other);
            if let Setup::Reference(reference) = setup {
                needs.variables.insert(reference.of);
            }
        }
        needs
    }

    /// Whether it is nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    /// What of it is not among other needs. The rooms of variables that are left are too.
    #[must_use]
    pub fn without(&self, others: &Self) -> Self {
        let variables = self.variables.difference(&others.variables).copied();
        let variables: BTreeSet<SharedId> = variables.collect();
        let rooms = self.rooms.difference(&others.rooms).copied();
        Self {
            rooms: rooms.chain(variables.iter().map(|of| of.room)).collect(),
            variables,
        }
    }

    /// What is both here and among other needs.
    #[must_use]
    pub fn both(&self, others: &Self) -> Self {
        let variables = self.variables.intersection(&others.variables);
        Self {
            rooms: self.rooms.intersection(&others.rooms).copied().collect(),
            variables: variables.copied().collect(),
        }
    }
}

/// What a room is to know of others that it goes by. Of those that are not in it nothing changes.
#[derive(Debug, Clone, Default)]
pub struct Loan {
    /// What they offer.
    pub offers: Vec<Arc<Offer>>,
    /// The variables that have been looked up, whether anything has them or not.
    pub variables: BTreeSet<SharedId>,
    /// What has their variables, and what those are.
    pub held: Vec<(SharedId, Keeper, Held)>,
    /// The same of variables that are tables.
    pub tables: Vec<(SharedId, Keeper, StoredRows)>,
}

impl Loan {
    /// The same with nothing in it but what is needed.
    #[must_use]
    pub fn only(mut self, needs: &Needs) -> Self {
        self.offers
            .retain(|offer| needs.rooms.contains(&offer.room));
        self.variables.retain(|of| needs.variables.contains(of));
        self.held.retain(|(of, ..)| needs.variables.contains(of));
        self.tables.retain(|(of, ..)| needs.variables.contains(of));
        self
    }
}

/// What something has of a variable, as far as a room is told by others.
#[derive(Debug)]
enum Known {
    Number(Held),
    Table(Arc<Table>),
    /// So many rows of one that nobody can make out.
    Unread(usize),
}

impl Known {
    fn read(layout: Arc<Layout>, rows: StoredRows) -> Self {
        let count = rows.rows.len().max(1);
        let table = Table::stored(layout, rows, MOST_CELLS);
        table.map_or(Self::Unread(count), |table| Self::Table(Arc::new(table)))
    }
}

/// What a room shares with others.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Commons {
    /// What the others offer that it goes by.
    pub(in crate::room::wired) offers: Offers,
    /// What it has said last of what it offers itself, and of whom it goes by.
    declared: Option<(Arc<Offer>, Needs)>,
    /// Which arrangement of the furniture that was of, which settings of the boxes, and whose the room was.
    declared_at: (u64, u64, i32),
    /// The boxes that have a variable of another room be one of this, by which that is.
    references: BTreeMap<(SharedId, Holder), BTreeSet<ItemId>>,
    /// How often it has told of something that has not come back yet.
    underway: BTreeMap<Place, u32>,
    /// The boxes that have a variable be one of this room of which it is not known yet what it is for anybody. Whatever
    /// the room wrote would take the place of that.
    unknown: BTreeSet<ItemId>,
    /// Whether something is done because of what has become of a variable in another room.
    is_hearsay: bool,
}

impl Commons {
    /// A box is gone, or has another variable now.
    pub(super) fn let_go(&mut self, id: ItemId) {
        self.underway.retain(|&(_, variable), _| variable != id);
        self.unknown.remove(&id);
    }

    fn is_underway(&self, place: Place) -> bool {
        self.underway.contains_key(&place)
    }

    /// Something the room has told of has come back. Says whether it was waiting for anything to.
    fn has_arrived(&mut self, place: Place) -> bool {
        let Some(count) = self.underway.get_mut(&place) else {
            return false;
        };
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.underway.remove(&place);
        }
        true
    }
}

impl Commons {
    /// The variables of other rooms that something of this sort has, each with the boxes that have it be one of this.
    pub(in crate::room::wired) fn referring_to(
        &self,
        holder: Holder,
    ) -> impl Iterator<Item = (SharedId, ItemId)> {
        let references = self.references.iter();
        let references = references.filter(move |((_, of), _)| *of == holder);
        references.flat_map(|((id, _), boxes)| boxes.iter().map(move |&item| (*id, item)))
    }

    /// The box that has a variable of another room be one of this, whatever has it.
    pub(in crate::room::wired) fn reference_to(&self, room: i32, item: ItemId) -> Option<ItemId> {
        let id = SharedId { room, item };
        let first = (id, Holder::User)..=(id, Holder::Room);
        let boxes = self.references.range(first).flat_map(|(_, boxes)| boxes);
        boxes.min().copied()
    }

    /// A box has a variable of another room be one of this.
    pub(in crate::room::wired) fn refer(&mut self, id: ItemId, reference: &Reference) {
        let of = (reference.of, reference.made.of);
        self.references.entry(of).or_default().insert(id);
    }

    /// A box does so no more.
    pub(in crate::room::wired) fn refer_no_more(&mut self, id: ItemId, reference: &Reference) {
        let of = (reference.of, reference.made.of);
        if let Some(boxes) = self.references.get_mut(&of) {
            boxes.remove(&id);
            if boxes.is_empty() {
                self.references.remove(&of);
            }
        }
    }
}

impl<C: Client> Room<C> {
    /// The room with what it has to know of the others that it goes by. The boxes have to be
    /// [in it](Self::with_wired).
    #[must_use]
    pub fn with_loan(mut self, loan: Loan) -> Self {
        let commons = &mut self.wired.commons;
        commons.unknown = commons.references.values().flatten().copied().collect();
        self.borrow(loan);
        self
    }

    /// Which variable one of this room is for all others.
    pub(super) const fn own_id(&self, item: ItemId) -> SharedId {
        SharedId {
            room: self.id.get(),
            item,
        }
    }

    /// The same if any others go by it, or if it is another room's.
    fn shared_id(&self, id: ItemId) -> Option<SharedId> {
        match &**self.wired.setup(id)? {
            Setup::Reference(reference) => Some(reference.of),
            Setup::Maker(maker) if maker.is_shared() => Some(self.own_id(id)),
            _ => None,
        }
    }

    /// The boxes of this room that make a variable, or have it be one of this.
    fn boxes_of(&self, id: SharedId, holder: Holder) -> Vec<ItemId> {
        if id.room == self.id.get() {
            let made = self.wired.setup(id.item).and_then(|setup| setup.made());
            let is_there = made.is_some_and(|made| made.of == holder && made.lasts.is_kept());
            return is_there.then_some(id.item).into_iter().collect();
        }
        let references = self.wired.commons.references.get(&(id, holder));
        references.into_iter().flatten().copied().collect()
    }

    /// Whether the room may write to a variable. One of another room can be there only to read, or not be offered any more,
    /// or still be looked up, and pets and bots have none.
    pub(super) fn may_write(&self, (keeper, variable): Place) -> bool {
        let Some(Setup::Reference(reference)) = self.wired.setup(variable).map(|setup| &**setup)
        else {
            return true;
        };
        let offers = &self.wired.commons.offers;
        let is_there = if reference.made.table.is_some() {
            offers.has_as_it_was(reference)
        } else {
            offers.has(reference.of, keeper.holder())
        };
        is_there
            && !reference.is_read_only
            && !self.wired.commons.unknown.contains(&variable)
            && !matches!(keeper, Keeper::Somebody(..=0))
    }

    /// Has it written down what has become of a variable that is for good. Several boxes can have the same variable of
    /// another room be one of this, and it is the same for all of them.
    pub(super) fn note(&mut self, entry: VariableEntry) {
        let (id, keeper) = match entry {
            VariableEntry::Kept(keeper, id, _)
            | VariableEntry::Tabled(keeper, id, _)
            | VariableEntry::Lost(keeper, id)
            | VariableEntry::Untabled(keeper, id) => (id, Some(keeper)),
            VariableEntry::Gone(id, _) => (id, None),
        };
        match self.shared_id(id) {
            Some(of) => {
                let boxes = keeper.map(|keeper| (keeper, self.boxes_of(of, keeper.holder())));
                for (keeper, id) in boxes
                    .into_iter()
                    .flat_map(|(keeper, ids)| ids.into_iter().map(move |id| (keeper, id)))
                {
                    let place = (keeper, id);
                    let count = self.wired.commons.underway.entry(place).or_default();
                    *count = count.saturating_add(1);
                    let values = &mut self.wired.values;
                    match &entry {
                        VariableEntry::Kept(.., held) => values.put(place, *held),
                        VariableEntry::Tabled(.., entry) => {
                            values.put_table(place, Arc::clone(&entry.table));
                        }
                        VariableEntry::Untabled(..) => {
                            values.take_table(place);
                        }
                        _ => {
                            values.take(place);
                        }
                    }
                }
                self.note_shared(of, entry);
            }
            None => self.ledger.enter(Entry::Variable(entry)),
        }
    }

    /// The same of one that several rooms go by.
    pub(super) fn note_shared(&self, of: SharedId, entry: VariableEntry) {
        let what = match entry {
            VariableEntry::Kept(keeper, _, held) => Told::Kept(keeper, held),
            VariableEntry::Lost(keeper, _) => Told::Lost(keeper),
            VariableEntry::Tabled(keeper, _, entry) => Told::Tabled(keeper, entry.table, entry.at),
            VariableEntry::Untabled(keeper, _) => Told::Untabled(keeper),
            VariableEntry::Gone(_, holder) => Told::Gone(holder),
        };
        self.ledger.enter(Entry::Shared(SharedNews { of, what }));
    }

    /// Has the triggers of other rooms go off for what has become of a variable.
    pub(super) fn tell_other_rooms(
        &self,
        (keeper, variable): Place,
        moments: Moments,
        (before, after): (Option<i32>, Option<i32>),
    ) {
        let is_somebody = !matches!(keeper, Keeper::Somebody(..=0));
        if self.wired.commons.is_hearsay || !is_somebody {
            return;
        }
        if let Some(of) = self.shared_id(variable) {
            let what = Told::Became {
                keeper,
                moments,
                numbers: (before.unwrap_or_default(), after.unwrap_or_default()),
            };
            self.ledger.enter(Entry::Shared(SharedNews { of, what }));
        }
    }

    /// A box has been set that has a variable of another room be one of this, or no longer does. What it is for anybody is
    /// not known until the hotel says so, if it is another now.
    pub(super) fn settle_reference(&mut self, id: ItemId, before: &Setup) {
        let of = |setup: &Setup| match setup {
            Setup::Reference(reference) => Some((reference.of, reference.made.of)),
            _ => None,
        };
        let now = self.wired.setup(id).and_then(|setup| of(setup));
        if of(before) != now {
            self.wired.values.retain(|_, variable| variable != id);
            self.wired.commons.let_go(id);
            if now.is_some() {
                self.wired.commons.unknown.insert(id);
            }
        }
    }

    /// Tells the hotel what the room offers others, and which it goes by itself, if any of that has changed.
    pub(in crate::room) fn declare(&mut self) {
        let owner = self.settings.owner.id;
        let at = (
            self.ground.arrangement.changes(),
            self.wired.settings,
            owner,
        );
        if self.wired.commons.declared_at == at {
            return;
        }
        self.wired.commons.declared_at = at;
        let room = self.id.get();
        let setups = self.wired.boxes.values().map(|placed| &placed.setup);
        let needs = Needs::of(room, setups.map(|setup| &**setup));
        let offer = Offer::of(
            (room, owner),
            self.wired.boxes.keys().copied(),
            &self.ground.arrangement,
            |id| self.wired.setup(id).map(|setup| &**setup),
        );

        let is_news = match &self.wired.commons.declared {
            Some((before, others)) => **before != offer || *others != needs,
            None => !offer.is_empty() || !needs.is_empty(),
        };
        if is_news {
            let offer = Arc::new(offer);
            self.wired.commons.offers.keep(&needs.rooms);
            self.wired.commons.declared = Some((Arc::clone(&offer), needs.clone()));
            self.ledger.enter(Entry::Declared(offer, needs));
        }
    }

    /// Only what is in the rooms of whoever has this one now counts for it.
    pub(in crate::room) const fn settle_with_owner(&mut self) {
        let owner = self.settings.owner.id;
        self.wired.commons.offers.belong_to(owner);
    }

    /// This is what others have that the room goes by.
    pub(in crate::room) fn borrow(&mut self, loan: Loan) {
        self.settle_with_owner();
        let commons = &mut self.wired.commons;
        for offer in loan.offers {
            commons.offers.note(offer);
        }
        let references = commons.references.iter();
        let references = references.filter(|((of, _), _)| loan.variables.contains(of));
        let boxes: BTreeSet<ItemId> = references.flat_map(|(_, boxes)| boxes).copied().collect();
        commons.unknown.retain(|id| !boxes.contains(id));
        self.wired.values.retain(|keeper, variable| {
            !boxes.contains(&variable) || commons.is_underway((keeper, variable))
        });
        for (of, keeper, held) in loan.held {
            self.take_note_of((of, keeper), Some(&Known::Number(held)));
        }
        for (of, keeper, rows) in loan.tables {
            // They are as the other room lays them out by now, whatever the boxes here still say.
            let layout = self.wired.commons.offers.table(of, keeper.holder());
            let Some(layout) = layout.map(Arc::clone) else {
                continue;
            };
            let known = Known::read(layout, rows);
            self.take_note_of((of, keeper), Some(&known));
        }
    }

    /// Another room offers this from now on.
    pub(in crate::room) fn note_offer(&mut self, offer: Arc<Offer>) {
        self.wired.commons.offers.note(offer);
        // What goes along with their variables may be something else now.
        self.wired.values.have_changed();
    }

    /// Something has become of a variable that the room goes by, `is_own` being whether the room has said so itself.
    pub(in crate::room) fn hear_of(&mut self, news: SharedNews, is_own: bool) {
        let of = news.of;
        match news.what {
            Told::Kept(keeper, held) => {
                self.hear_what((of, keeper), Some(&Known::Number(held)), is_own);
            }
            Told::Tabled(keeper, table, _) => {
                self.hear_what((of, keeper), Some(&Known::Table(table)), is_own);
            }
            Told::Lost(keeper) | Told::Untabled(keeper) => {
                self.hear_what((of, keeper), None, is_own);
            }
            Told::Gone(holder) | Told::Anew(holder) if !is_own => {
                let ids = self.boxes_of(of, holder);
                self.wired
                    .values
                    .retain(|_, variable| !ids.contains(&variable));
            }
            Told::Became {
                keeper,
                moments,
                numbers,
            } if !is_own => self.heard_of((of, keeper), moments, numbers),
            Told::Gone(_) | Told::Anew(_) | Told::Became { .. } => {}
        }
    }

    /// What a variable is for something from now on. If the room waits for nothing of that to come back, it was this room
    /// as it was open before that has said it, and it is news to this one.
    fn hear_what(&mut self, (of, keeper): (SharedId, Keeper), held: Option<&Known>, is_own: bool) {
        let is_awaited = if !is_own {
            false
        } else if of.room == self.id.get() {
            self.wired.commons.has_arrived((keeper, of.item))
        } else {
            let mut is_awaited = false;
            for id in self.boxes_of(of, keeper.holder()) {
                is_awaited |= self.wired.commons.has_arrived((keeper, id));
            }
            is_awaited
        };
        if !is_awaited {
            self.take_note_of((of, keeper), held);
            if of.room == self.id.get() {
                self.lay_out_as_said((keeper, of.item));
            }
        }
    }

    /// What a variable is for something, as others say. Pets and bots have none of other rooms.
    fn take_note_of(&mut self, (of, keeper): (SharedId, Keeper), held: Option<&Known>) {
        if of.room != self.id.get() && matches!(keeper, Keeper::Somebody(..=0)) {
            return;
        }
        for id in self.boxes_of(of, keeper.holder()) {
            let place = (keeper, id);
            if self.wired.commons.is_underway(place) {
                continue;
            }
            let values = &mut self.wired.values;
            match held {
                Some(Known::Number(held)) => values.put(place, *held),
                Some(Known::Table(table)) => values.put_table(place, Arc::clone(table)),
                Some(Known::Unread(rows)) => values.leave_unread(place, *rows),
                None => {
                    values.take(place);
                    values.take_table(place);
                }
            }
        }
    }

    /// Has the triggers go off that wait for what has become of a variable in another room. If it is somebody's, they have
    /// to be here.
    fn heard_of(
        &mut self,
        (of, keeper): (SharedId, Keeper),
        moments: Moments,
        numbers: (i32, i32),
    ) {
        if !self.wired.waits_for(Cause::Varied) {
            return;
        }
        let who = self.who_is(keeper);
        if keeper != Keeper::Room && who.is_none() {
            return;
        }
        for id in self.boxes_of(of, keeper.holder()) {
            let varied = Varied {
                variable: Variable::Made(id),
                holder: keeper.holder(),
                became: moments,
                numbers,
                origin: Origins::ROOMS,
                table: None,
            };
            self.wired.commons.is_hearsay = true;
            self.happen(Event {
                varied: Some(varied),
                ..Event::new(Cause::Varied, who)
            });
            self.wired.commons.is_hearsay = false;
        }
    }
}
