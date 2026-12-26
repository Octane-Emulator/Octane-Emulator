//! What the rooms write down.
//!
//! What stands in a room is the room's own. It says what has become of it by its [`Ledger`], which
//! is where the hotel hears of anything that the database is to know.

use std::sync::mpsc::Sender;

use polaris_game::room::bot::BotEntry;
use polaris_game::{Entry, Ledger};

use super::{Hotel, Message};
use crate::store::Desk;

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
    pub(super) fn entered(&mut self, room: i32, entry: Entry) {
        write_down(&self.desk, room, &entry);
        match entry {
            Entry::Bot(entry) => self.bot_entered(room, entry),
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
        Entry::Refused(..)
        | Entry::Bot(BotEntry::Refused(..) | BotEntry::Kept(_) | BotEntry::OwnerIsHere(_)) => {}
    }
}
