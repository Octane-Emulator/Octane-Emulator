//! One client and whoever is behind it: what it asks for, and where it has got to.

pub mod packet;

mod request;

use std::net::IpAddr;
use std::time::Instant;

use polaris_game::VisitId;
use polaris_net::Outbound;
use polaris_protocol::{Packet, WriteError};
use polaris_session::Visitor;

pub use request::{ENTRY_BURST, PONG, Request};

use crate::account::Account;
use crate::room::{RoomRecord, Standing};
use crate::store::Caller;

/// A connection, from when it opened until it has closed.
#[derive(Debug)]
pub(crate) struct Session {
    /// Who it counts as, or `None` when nobody can say.
    pub(crate) visitor: Option<Visitor>,
    /// Whether it was counted, and has to be uncounted.
    pub(crate) is_counted: bool,
    /// The release it says it is.
    pub(crate) release: String,
    /// Where it calls from.
    pub(crate) caller: Caller,
    /// How far it has got.
    pub(crate) stage: Stage,
    /// How to write to it, until the hotel is done with it.
    outbound: Option<Outbound>,
}

/// How far a session has got.
#[derive(Debug)]
pub(crate) enum Stage {
    /// Nobody has logged in.
    Greeting,
    /// Its ticket is being looked at.
    Checking,
    /// Somebody is in.
    In(Box<Guest>),
    /// It is over, and only has to close.
    Over,
}

/// Somebody who is in the hotel.
#[derive(Debug)]
pub(crate) struct Guest {
    /// Who.
    pub(crate) account: Account,
    /// Where.
    pub(crate) place: Place,
    /// The room they last asked for, and when.
    pub(crate) last_asked: Option<(i32, Instant)>,
}

/// Where in the hotel somebody is.
#[derive(Debug)]
pub(crate) enum Place {
    /// In front of it.
    Front,
    /// On their way to a room that is being looked up.
    OnTheWay {
        /// Which lookup, so that an answer to an earlier one is not taken for this.
        lookup: u64,
    },
    /// At the door of a room, which their client is putting up.
    AtDoor(Box<(RoomRecord, Standing)>),
    /// In a room.
    Inside {
        /// Which room.
        room: i32,
        /// As what the room knows them.
        visit: VisitId,
    },
}

impl Session {
    pub(crate) const fn new(visitor: Option<Visitor>, address: IpAddr, outbound: Outbound) -> Self {
        Self {
            visitor,
            is_counted: true,
            release: String::new(),
            caller: Caller {
                address,
                machine: String::new(),
            },
            stage: Stage::Greeting,
            outbound: Some(outbound),
        }
    }

    /// How to write to it, unless the hotel is done with it.
    pub(crate) const fn outbound(&self) -> Option<&Outbound> {
        self.outbound.as_ref()
    }

    /// Sends it something, if it is still there. A packet that could not be written is a fault of
    /// ours, and is reported; the session goes on without it.
    pub(crate) fn send(&self, packet: Result<Packet, WriteError>) {
        match packet {
            Ok(packet) => {
                if let Some(outbound) = &self.outbound {
                    // One that cannot be written to is closing, and says so by itself.
                    let _ = outbound.send(&packet);
                }
            }
            Err(error) => tracing::error!(%error, "a packet could not be written"),
        }
    }

    /// Ends it, telling the client to stay away. What it was sent before still reaches it.
    pub(crate) fn dismiss(&mut self) {
        self.stage = Stage::Over;
        if let Some(outbound) = self.outbound.take() {
            outbound.close();
        }
    }

    /// Ends it, leaving the client to try again.
    pub(crate) fn drop_line(&mut self) {
        self.stage = Stage::Over;
        self.outbound = None;
    }

    /// Whoever is in, if somebody is.
    pub(crate) fn guest(&mut self) -> Option<&mut Guest> {
        match &mut self.stage {
            Stage::In(guest) => Some(guest),
            _ => None,
        }
    }
}
