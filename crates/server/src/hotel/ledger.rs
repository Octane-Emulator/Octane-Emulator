//! What the rooms write down.
//!
//! What stands in a room is the room's own. It says what has become of it by its [`Ledger`], which
//! is where the hotel hears of anything that the database is to know.

use std::sync::mpsc::Sender;

use polaris_game::room::bot::BotEntry;
use polaris_game::room::pet::PetEntry;
use polaris_game::{Entry, Ledger};

use super::{Hotel, Message, Moment};
use crate::store::Desk;
use crate::wired::stored;

/// The key at the desk for everything that goes from hand to hand and from room to room. It is one
/// for all of it: whoever looks something up next has to find it where it was last put.
pub(super) const MOVABLES: u64 = u64::MAX;

/// Passes on to the hotel what a room writes down.
#[derive(Debug)]
pub(super) struct Books {
    room: i32,
    hotel: Sender<Message>,
}

impl Books {
    pub(super) const fn new(room: i32, hotel: Sender<Message>) -> Self {
        Self { room, hotel }
    }
}

impl Ledger for Books {
    fn enter(&self, entry: Entry) {
        let room = self.room;
        // The hotel closes after its rooms, and hears them out.
        drop(self.hotel.send(Message::Entered { room, entry }));
    }
}

impl Hotel {
    /// A room has written something down.
    pub(super) fn entered(&mut self, room: i32, entry: Entry, now: Moment) {
        // Everything in a room that is deleted is about to go back to its owners, or has done so.
        if self.deleted.contains(&room) && !self.is_open(room) {
            return;
        }
        write_down(&self.desk, room, &entry);
        match entry {
            Entry::Bot(entry) => self.bot_entered(room, entry),
            Entry::Pet(entry) => self.pet_entered(room, entry),
            Entry::Rights(user, has_rights) => self.rights_entered(room, user, has_rights),
            Entry::Sent(shipment) => self.deliver(room, &shipment),
            Entry::Wished(visit, link, wish, standing) => {
                self.link_wished(room, visit, link, wish, standing);
            }
            Entry::Declared(offer, needs) => self.declared(room, &offer, &needs, now),
            Entry::Shared(news) => self.share(room, news),
            Entry::Consulted(visit, item, form) => self.consult(room, (visit, item, form), now),
            entry => self.furniture_entered(entry),
        }
    }
}

/// Has the database take down what a room has written.
pub(super) fn write_down(desk: &Desk, room: i32, entry: &Entry) {
    match entry {
        Entry::Placed(_, record) | Entry::Changed(record) => {
            let record = record.clone();
            desk.note(MOVABLES, "where furniture is", move |store| {
                store.put(room, &record)
            });
        }
        Entry::PickedUp(_, item) => {
            let item = item.clone();
            desk.note(MOVABLES, "whose furniture is", move |store| {
                store.put_away(&item)
            });
        }
        Entry::Wired(item, setup) => {
            let (item, setup) = (*item, stored::write(setup));
            desk.note(MOVABLES, "what a box is set to", move |store| {
                store.wire(item, &setup)
            });
        }
        Entry::Variable(entry) => {
            let entry = *entry;
            desk.note(MOVABLES, "what a variable is", move |store| {
                store.note_variable(room, entry)
            });
        }
        Entry::Shared(news) => {
            if let Some(entry) = news.entry() {
                let room = news.of.room;
                desk.note(MOVABLES, "what a variable is", move |store| {
                    store.note_variable(room, entry)
                });
            }
        }
        Entry::Cleared(items) => {
            let items = items.clone();
            desk.note(MOVABLES, "whose furniture is", move |store| {
                items.iter().try_for_each(|item| store.put_away(item))
            });
        }
        Entry::Bot(BotEntry::MovedIn(_, lodger) | BotEntry::Changed(lodger)) => {
            let lodger = lodger.clone();
            desk.note(MOVABLES, "where a bot is", move |store| {
                store.put_bot(room, &lodger)
            });
        }
        Entry::Bot(BotEntry::MovedOut(bot)) => {
            let bot = bot.clone();
            desk.note(MOVABLES, "whose a bot is", move |store| {
                store.put_bot_away(&bot)
            });
        }
        Entry::Pet(
            PetEntry::MovedIn(_, lodging) | PetEntry::Changed(lodging) | PetEntry::Grew(lodging),
        ) => {
            let lodging = lodging.clone();
            desk.note(MOVABLES, "where a pet is", move |store| {
                store.put_pet(room, &lodging)
            });
        }
        Entry::Pet(PetEntry::MovedOut(pet)) => {
            let pet = pet.clone();
            desk.note(MOVABLES, "whose a pet is", move |store| {
                store.put_pet_away(&pet)
            });
        }
        // Who may do what in a room is for the hotel to see to, and where something goes.
        Entry::Rights(..)
        | Entry::Sent(_)
        | Entry::Wished(..)
        | Entry::Declared(..)
        | Entry::Consulted(..)
        | Entry::Refused(..)
        | Entry::Bot(BotEntry::Refused(..) | BotEntry::Kept(_) | BotEntry::OwnerIsHere(_))
        | Entry::Pet(PetEntry::Refused(..) | PetEntry::Kept(_) | PetEntry::Reached(..)) => {}
    }
}
