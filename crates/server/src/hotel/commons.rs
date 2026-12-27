//! Rooms that go by what is in others: who does, and who hears of what.
//!
//! A room is told of the others it goes by once it opens, or once a box of it goes by one it did not. While that is being
//! looked up, whatever becomes of them is kept back, and told after it: what was looked up may be from before.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::wired::{Family, Form, Holder, Neighbour, Offer, SharedId, Table};
use polaris_game::{
    ItemId, Keeper, Loan, Needs, SharedNews, Told, VariableEntry, VisitId, WiredCommand,
};

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::commons;
use crate::store::StoreError;

/// How long a room may go on doing things after everybody has left it, and a good while more.
const LINGERS: Duration = Duration::from_secs(120);

/// Something a room is to hear of another.
#[derive(Debug, Clone)]
enum Word {
    /// It offers this from now on.
    Offer(Arc<Offer>),
    /// Something has become of a variable of it, and whether the room has said so itself.
    News(SharedNews, bool),
    /// It is gone for good.
    Gone(i32),
}

/// A room that goes by others, or that may, for it is just opening.
#[derive(Debug, Default)]
struct Party {
    needs: Needs,
    /// What of that it knows, or will in a moment.
    known: Needs,
    /// What has become of the others while what they have is being looked up, if it is.
    missed: Option<Vec<Word>>,
    /// Whether it is not open yet. Whatever was looked up for it as it was before is no concern of this one.
    is_opening: bool,
    /// When everybody left it, if they have.
    left: Option<Moment>,
}

/// Somebody who opens a box, or sets it to this.
type Question = (VisitId, ItemId, Option<(Family, Box<Form>)>);

/// Those who wait in a room for what the others of its owner offer.
#[derive(Debug, Default)]
struct Inquiry {
    /// Who had asked when that began to be looked up.
    asked: Vec<Question>,
    /// Who has asked since. It is looked up once more for all of them.
    since: Vec<Question>,
}

/// What the hotel knows of rooms that go by one another.
#[derive(Debug, Default)]
pub(super) struct Commons {
    parties: HashMap<i32, Party>,
    /// Those that are opening, of which nobody can say yet what they go by.
    opening: BTreeSet<i32>,
    /// Which go by a room, and which by a variable.
    by_room: HashMap<i32, BTreeSet<i32>>,
    by_variable: HashMap<SharedId, BTreeSet<i32>>,
    /// The rooms in which somebody waits for what the others of the owner offer.
    inquiries: HashMap<i32, Inquiry>,
    /// What there is in the database of variables that are tables.
    pub(super) written: Written,
}

/// The tables that rooms share, as they were told of last. By that only those rows are written down that are others now.
///
/// Whoever is asked for one that is not here has all of it written, so that nothing is lost by forgetting any.
#[derive(Debug, Default)]
pub(super) struct Written(HashMap<(SharedId, Keeper), Arc<Table>>);

impl Written {
    /// What the database is to know of something that was told, if anything.
    pub(super) fn entry(&mut self, news: &SharedNews) -> Option<VariableEntry> {
        let of = news.of;
        match &news.what {
            Told::Tabled(keeper, table, _) => {
                let before = self.0.insert((of, *keeper), Arc::clone(table));
                news.entry(before.as_deref())
            }
            what => {
                self.0.retain(|(other, keeper), _| {
                    let is_over = match what {
                        Told::Untabled(gone) => keeper == gone,
                        Told::Gone(holder) | Told::Anew(holder) => keeper.holder() == *holder,
                        _ => false,
                    };
                    *other != of || !is_over
                });
                news.entry(None)
            }
        }
    }
}

impl Word {
    /// Whether a room is to hear it that goes by these.
    fn is_for(&self, room: i32, needs: &Needs) -> bool {
        match self {
            Self::Offer(offer) => needs.rooms.contains(&offer.room),
            Self::News(news, _) => news.of.room == room || needs.variables.contains(&news.of),
            Self::Gone(other) => needs.rooms.contains(other),
        }
    }
}

/// Takes a room from those that go by something, or adds it.
fn put<K: std::hash::Hash + Eq>(
    index: &mut HashMap<K, BTreeSet<i32>>,
    key: K,
    room: i32,
    goes_by_it: bool,
) {
    match index.entry(key) {
        Entry::Occupied(mut rooms) => {
            if goes_by_it {
                rooms.get_mut().insert(room);
            } else {
                rooms.get_mut().remove(&room);
                if rooms.get().is_empty() {
                    rooms.remove();
                }
            }
        }
        Entry::Vacant(rooms) => {
            if goes_by_it {
                rooms.insert(BTreeSet::from([room]));
            }
        }
    }
}

impl Commons {
    /// Something is looked up for a room that is about to open. Nobody knows yet which others it goes by.
    pub(super) fn expect(&mut self, room: i32) {
        self.give_up(room);
        let party = Party {
            missed: Some(Vec::new()),
            is_opening: true,
            ..Party::default()
        };
        self.parties.insert(room, party);
        self.opening.insert(room);
    }

    /// The room has not opened, or there is no need any more to tell it anything.
    pub(super) fn give_up(&mut self, room: i32) {
        self.opening.remove(&room);
        if let Some(party) = self.parties.remove(&room) {
            self.index(room, &party.needs, false);
        }
    }

    /// Everybody has left a room. It may still do something for a while.
    pub(super) fn empty(&mut self, room: i32, now: Moment) {
        if let Some(party) = self.parties.get_mut(&room) {
            party.left = Some(now);
        }
        let is_over = |left: Moment| now.instant.saturating_duration_since(left.instant) > LINGERS;
        let parties = self.parties.iter();
        let gone = parties.filter(|(_, party)| party.left.is_some_and(is_over));
        let gone: Vec<i32> = gone.map(|(&room, _)| room).collect();
        for room in gone {
            self.give_up(room);
        }
    }

    /// Lets go of the tables that no open room goes by any more.
    pub(super) fn forget_tables(&mut self, is_open: impl Fn(i32) -> bool) {
        let by_variable = &self.by_variable;
        let Written(tables) = &mut self.written;
        tables.retain(|(of, _), _| is_open(of.room) || by_variable.contains_key(of));
    }

    fn index(&mut self, room: i32, needs: &Needs, goes_by_them: bool) {
        for &other in &needs.rooms {
            put(&mut self.by_room, other, room, goes_by_them);
        }
        for &variable in &needs.variables {
            put(&mut self.by_variable, variable, room, goes_by_them);
        }
    }

    /// A room goes by these from now on. Whatever else it knew it hears no more of.
    fn set_needs(&mut self, room: i32, needs: &Needs) {
        let party = self.parties.entry(room).or_default();
        party.known = party.known.both(needs);
        let before = std::mem::replace(&mut party.needs, needs.clone());
        self.index(room, &before, false);
        self.index(room, needs, true);
    }

    /// The rooms that go by another, or may.
    fn those_by_room(&self, other: i32) -> Vec<i32> {
        self.with_opening(self.by_room.get(&other), other)
    }

    /// The rooms but for one that go by a variable, or may, and the one it is of.
    fn those_by_variable(&self, of: SharedId, but: i32) -> Vec<i32> {
        let mut rooms = self.with_opening(self.by_variable.get(&of), but);
        if of.room != but && !rooms.contains(&of.room) {
            rooms.push(of.room);
        }
        rooms
    }

    fn with_opening(&self, rooms: Option<&BTreeSet<i32>>, but: i32) -> Vec<i32> {
        let rooms = rooms.into_iter().flatten().chain(&self.opening);
        rooms.copied().filter(|&room| room != but).collect()
    }
}

impl Hotel {
    /// Tells a room something of another, or keeps it back until the room knows what was so before.
    fn pass_on(&mut self, room: i32, word: Word) {
        let party = self.commons.parties.get_mut(&room);
        if let Some(missed) = party.and_then(|party| party.missed.as_mut()) {
            missed.push(word);
            return;
        }
        match word {
            Word::Offer(offer) => self.tell_room(room, WiredCommand::NoteOffer(offer).into()),
            Word::News(news, is_own) => {
                self.tell_room(room, WiredCommand::HearOf(news, is_own).into());
            }
            Word::Gone(other) => {
                let party = self.commons.parties.get(&room);
                let variables = party.into_iter().flat_map(|party| &party.needs.variables);
                let gone: Vec<SharedId> =
                    variables.copied().filter(|of| of.room == other).collect();
                for of in gone {
                    for holder in [Holder::User, Holder::Room] {
                        let what = Told::Gone(holder);
                        let news = SharedNews { of, what };
                        self.tell_room(room, WiredCommand::HearOf(news, false).into());
                    }
                }
                let nothing = Offer {
                    room: other,
                    ..Offer::default()
                };
                self.tell_room(room, WiredCommand::NoteOffer(Arc::new(nothing)).into());
            }
        }
    }

    /// A room that has just opened knows all it goes by, and hears what has become of that since it was looked up.
    pub(super) fn has_opened_knowing(&mut self, room: i32, needs: &Needs) {
        self.commons.opening.remove(&room);
        self.commons.set_needs(room, needs);
        if let Some(party) = self.commons.parties.get_mut(&room) {
            party.known = party.needs.clone();
            party.is_opening = false;
        }
        self.catch_up(room);
    }

    /// Tells a room what was kept back for it. If it goes by no others nothing more is kept for it.
    fn catch_up(&mut self, room: i32) {
        let Some(party) = self.commons.parties.get_mut(&room) else {
            return;
        };
        let mut missed = party.missed.take().unwrap_or_default();
        missed.retain(|word| word.is_for(room, &party.needs));
        for word in missed {
            self.pass_on(room, word);
        }
        let party = self.commons.parties.get(&room);
        if party.is_some_and(|party| party.needs.is_empty()) {
            self.commons.give_up(room);
        }
    }

    /// A room offers something else, or goes by others than before.
    pub(super) fn declared(&mut self, room: i32, offer: &Arc<Offer>, needs: &Needs, now: Moment) {
        for other in self.commons.those_by_room(room) {
            self.pass_on(other, Word::Offer(Arc::clone(offer)));
        }
        let party = self.commons.parties.get(&room);
        let is_opening = party.is_some_and(|party| party.is_opening);
        // It may be one that everybody has left, and of which nothing is known any more.
        if is_opening || (party.is_none() && !self.open.contains_key(&room)) {
            return;
        }
        self.commons.set_needs(room, needs);
        self.look_around(room, now);
    }

    /// Has it looked up what the others have that a room goes by and does not know, one thing after the other.
    fn look_around(&mut self, room: i32, now: Moment) {
        let Some(party) = self.commons.parties.get_mut(&room) else {
            return;
        };
        if party.missed.is_some() {
            return;
        }
        if party.needs.is_empty() {
            self.commons.give_up(room);
            return;
        }
        let new = party.needs.without(&party.known);
        if new.is_empty() {
            return;
        }
        party.missed = Some(Vec::new());
        party.known = party.needs.clone();
        let catalogue = Arc::clone(&self.catalogue);
        let asked = new.clone();
        self.desk.ask(
            MOVABLES,
            move |store| commons::loan(store, &catalogue, &new, now.seconds()),
            move |loan| Message::LoanFound { room, asked, loan },
        );
    }

    /// What the others have has been looked up.
    pub(super) fn loan_found(
        &mut self,
        room: i32,
        asked: &Needs,
        loan: Result<Loan, StoreError>,
        now: Moment,
    ) {
        let party = self.commons.parties.get_mut(&room);
        let Some(party) = party.filter(|party| !party.is_opening) else {
            return;
        };
        match loan {
            Ok(loan) => {
                // The room may have gone by something else for a while, and heard nothing of the rest meanwhile.
                let loan = loan.only(&party.known);
                self.tell_room(room, WiredCommand::Borrow(Box::new(loan)).into());
                self.catch_up(room);
                self.look_around(room, now);
            }
            Err(error) => {
                tracing::error!(room, %error, "what it goes by is not known");
                // It is looked up again once the room goes by anything else.
                party.known = party.known.without(asked);
                self.catch_up(room);
            }
        }
    }

    /// Something has become of a variable that several rooms go by. All of them hear of it, and so does the one it is of.
    /// The room that has said so hears that the hotel has.
    pub(super) fn share(&mut self, room: i32, news: SharedNews) {
        for other in self.commons.those_by_variable(news.of, room) {
            self.pass_on(other, Word::News(news.clone(), false));
        }
        if news.is_state() {
            self.pass_on(room, Word::News(news, true));
        }
    }

    /// A room is somebody else's now. If it is open it says so itself, and otherwise it is looked up again by those that
    /// go by it.
    pub(super) fn has_changed_hands(&mut self, room: i32, now: Moment) {
        if self.is_open(room) {
            return;
        }
        for other in self.commons.those_by_room(room) {
            if let Some(party) = self.commons.parties.get_mut(&other) {
                party.known.rooms.remove(&room);
                party.known.variables.retain(|of| of.room != room);
            }
            self.look_around(other, now);
        }
    }

    /// A room is gone for good, and all it has offered.
    pub(super) fn withdraw_offer(&mut self, room: i32) {
        self.commons.written.0.retain(|(of, _), _| of.room != room);
        self.commons.give_up(room);
        for other in self.commons.those_by_room(room) {
            self.pass_on(other, Word::Gone(room));
        }
    }

    /// Somebody opens a box, or sets it, that has something on its form which the other rooms of the owner offer. However
    /// many do so, it is looked up once at a time for a room.
    pub(super) fn consult(&mut self, room: i32, question: Question, now: Moment) {
        match self.commons.inquiries.entry(room) {
            Entry::Occupied(mut inquiry) => inquiry.get_mut().since.push(question),
            Entry::Vacant(inquiry) => {
                inquiry.insert(Inquiry {
                    asked: vec![question],
                    since: Vec::new(),
                });
                self.inquire(room, now);
            }
        }
    }

    /// Has it looked up what the other rooms offer of whoever owns one.
    fn inquire(&mut self, room: i32, now: Moment) {
        let Some(owner) = self.open.get(&room).map(|open| open.record.owner_id) else {
            self.commons.inquiries.remove(&room);
            return;
        };
        let catalogue = Arc::clone(&self.catalogue);
        self.desk.ask(
            MOVABLES,
            move |store| commons::neighbours(store, &catalogue, (owner, room), now.seconds()),
            move |neighbours| Message::NeighboursFound { room, neighbours },
        );
    }

    /// What the others offer has been looked up. If nobody can say they offer nothing.
    pub(super) fn neighbours_found(
        &mut self,
        room: i32,
        neighbours: Result<Vec<Neighbour>, StoreError>,
        now: Moment,
    ) {
        let neighbours = neighbours.unwrap_or_else(|error| {
            tracing::error!(room, %error, "what others offer is not known");
            Vec::new()
        });
        let neighbours: Arc<[Neighbour]> = neighbours.into();
        let Some(Inquiry { asked, since }) = self.commons.inquiries.remove(&room) else {
            return;
        };
        for (visit, item, form) in asked {
            let neighbours = Arc::clone(&neighbours);
            self.tell_room(
                room,
                WiredCommand::Consult(visit, item, form, neighbours).into(),
            );
        }
        if !since.is_empty() {
            let next = Inquiry {
                asked: since,
                since: Vec::new(),
            };
            self.commons.inquiries.insert(room, next);
            self.inquire(room, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use polaris_game::furniture::wired::{
        Description, Holder, Layout, SharedId, StoredRows, Table,
    };
    use polaris_game::{ItemId, Keeper, Needs, SharedNews, Told, VariableEntry};

    use super::super::Moment;
    use super::{Commons, Party};

    const fn variable(room: i32, item: i32) -> SharedId {
        SharedId {
            room,
            item: ItemId::new(item),
        }
    }

    fn needs(variables: &[SharedId]) -> Needs {
        Needs {
            rooms: variables.iter().map(|of| of.room).collect(),
            variables: variables.iter().copied().collect(),
        }
    }

    #[test]
    fn those_who_go_by_something_hear_of_it_and_so_do_those_that_are_opening() {
        let mut commons = Commons::default();
        let (till, safe) = (variable(7, 70), variable(7, 71));
        commons.set_needs(1, &needs(&[till]));
        commons.set_needs(2, &needs(&[safe]));
        assert_eq!(commons.those_by_room(7), [1, 2]);
        assert_eq!(commons.those_by_variable(till, 7), [1]);
        assert_eq!(commons.those_by_variable(till, 1), [7], "it is theirs");
        assert_eq!(commons.those_by_variable(safe, 9), [2, 7]);

        commons.expect(3);
        assert_eq!(commons.those_by_variable(till, 7), [1, 3]);
        commons.give_up(3);
        commons.set_needs(1, &Needs::default());
        assert_eq!(commons.those_by_room(7), [2]);
        commons.give_up(2);
        assert!(commons.by_room.is_empty() && commons.by_variable.is_empty());
    }

    #[test]
    fn what_a_room_did_without_for_a_while_it_does_not_know_any_more() {
        let mut commons = Commons::default();
        let (till, safe) = (variable(7, 70), variable(7, 71));
        let party = Party {
            needs: needs(&[till]),
            known: needs(&[till]),
            ..Party::default()
        };
        commons.parties.insert(1, party);
        let unknown = |commons: &Commons| {
            let party = commons.parties.get(&1);
            party.map(|party| party.needs.without(&party.known))
        };
        assert_eq!(unknown(&commons), Some(Needs::default()));
        commons.set_needs(1, &needs(&[safe]));
        commons.set_needs(1, &needs(&[till]));
        assert_eq!(unknown(&commons), Some(needs(&[till])));
    }

    /// Which rows of a list are written down when a room says that it is this now. If it is nothing all are.
    type Rows = Option<Vec<u16>>;

    fn written(commons: &mut Commons, of: SharedId, numbers: &[i64]) -> Option<Rows> {
        let text =
            r#"{"valueShape":"array","arrayFormat":"simple","arrayMode":"list","maxEntries":9}"#;
        let description: Description = serde_json::from_str(text).ok()?;
        let layout = Layout::described(&description, 9).ok()??;
        let rows = (0..).zip(numbers);
        let rows = rows.map(|(place, &number)| (place, vec![(1, number)]));
        let rows = StoredRows {
            length: numbers.len().try_into().ok()?,
            rows: rows.collect(),
        };
        let table = Table::stored(Arc::new(layout), rows, 9)?;
        let what = Told::Tabled(Keeper::Room, Arc::new(table), 0);
        match commons.written.entry(&SharedNews { of, what })? {
            VariableEntry::Tabled(_, _, entry) => Some(entry.touched),
            _ => None,
        }
    }

    #[test]
    fn of_a_table_only_the_rows_are_written_that_are_others_now() {
        const ALL: Option<Rows> = Some(None);
        let these = |rows: &[u16]| Some(Some(rows.to_vec()));
        let mut commons = Commons::default();
        let (list, other) = (variable(7, 70), variable(8, 70));
        assert_eq!(written(&mut commons, list, &[1, 2]), ALL);
        assert_eq!(written(&mut commons, list, &[1, 3, 4]), these(&[1, 2]));
        assert_eq!(written(&mut commons, other, &[1]), ALL);

        // It may have changed since without anybody hearing of it.
        let what = Told::Anew(Holder::Room);
        assert_eq!(commons.written.entry(&SharedNews { of: list, what }), None);
        assert_eq!(written(&mut commons, list, &[1, 3, 4]), ALL);
        commons.set_needs(1, &needs(&[list]));
        commons.forget_tables(|_| false);
        assert_eq!(written(&mut commons, list, &[1, 3]), these(&[2]));
        assert_eq!(written(&mut commons, other, &[1]), ALL, "nobody goes by it");
    }

    #[test]
    fn a_room_that_was_left_a_while_ago_hears_nothing_more() {
        let mut commons = Commons::default();
        let now = Moment::now();
        let after = |seconds| Moment {
            instant: now.instant + Duration::from_secs(seconds),
            ..now
        };
        for room in [1, 2, 3] {
            commons.set_needs(room, &needs(&[variable(7, 70)]));
        }
        commons.empty(1, now);
        commons.empty(2, after(100));
        assert_eq!(
            commons.those_by_room(7),
            [1, 2, 3],
            "it may still do something"
        );
        commons.empty(9, after(121));
        assert_eq!(commons.those_by_room(7), [2, 3]);
    }
}
