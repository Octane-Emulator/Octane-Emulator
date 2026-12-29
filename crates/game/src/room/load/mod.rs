//! What a room is filled with to see how much it, and the clients, can carry.
//!
//! There are two ways to do so. Somebody of the staff has a [crowd] walk in and talk, all of them looking different, to
//! see how a client holds up. And a program has a room [filled](stress) with bots, furniture, rollers and wired for a
//! while, and is told how the room does.
//!
//! None of it is the hotel's. Bots and furniture have numbers that nothing in the database has, the
//! [ledger](super::Ledger) never hears of them, and they are gone once the room closes.

mod crowd;
mod figures;
mod shuffle;
mod stress;
mod tally;

pub use stress::{Fitting, Piece, Scenario, Stress};
pub use tally::{Figures, Phase, Tally};

pub(super) use crowd::Crowd;
pub(super) use stress::{Run, stop_clock};

use super::Room;
use super::bot::BotId;
use super::visitor::{Client, VisitId};
use crate::furniture::Owner;

/// What a room can be filled with.
#[derive(Debug)]
pub enum LoadCommand {
    /// So many bots of this user's walk in.
    Gather(Owner, usize),
    /// They are gone. Whoever has asked for that is told this, with how many it was in place of `%amount%`.
    Disperse(VisitId, String),
    /// It is filled by a program.
    Fill(Box<Stress>),
    /// What a program has filled it with is gone.
    Clear,
}

/// Something that is to be done at some moment.
#[derive(Debug)]
pub(super) enum Beat {
    /// Some more walk in.
    Arrive(crowd::Group),
    /// One of them says something.
    Chatter(BotId),
    /// What a program has filled the room with does something, if it is still the same time.
    Stress(stress::Beat, u64),
}

impl<C: Client> Room<C> {
    pub(super) fn load_up(&mut self, command: LoadCommand) {
        match command {
            LoadCommand::Gather(owner, count) => self.gather_crowd(&owner, count),
            LoadCommand::Disperse(visit, text) => self.disperse_crowd(visit, &text),
            LoadCommand::Fill(stress) => self.fill_up(&stress),
            LoadCommand::Clear => self.clear_load(),
        }
    }

    pub(super) fn keep_beat(&mut self, beat: Beat) {
        match beat {
            Beat::Arrive(group) => self.let_group_in(group),
            Beat::Chatter(bot) => self.have_chatter(bot),
            Beat::Stress(beat, serial) => self.go_on_with_load(beat, serial),
        }
    }
}
