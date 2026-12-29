//! A client, as the room it is in knows it.

use std::sync::mpsc::Sender;

use polaris_game::{Client, Departure, VisitId};
use polaris_net::Outbound;
use polaris_protocol::Packet;

use crate::hotel::Message;

/// Writes a room's packets to a client, and tells the hotel when the visit is over.
///
/// It does so when it is dropped, however that comes about: by being shown out, by the room never
/// having been there, or by the room failing. So every visit the hotel knows of ends, once.
#[derive(Debug)]
pub(crate) struct Occupant {
    visit: VisitId,
    outbound: Outbound,
    hotel: Sender<Message>,
    why: Option<Departure>,
    /// Whether it is only there to take the place of another, and has nothing to say of the visit.
    is_spare: bool,
}

impl Occupant {
    pub(crate) const fn new(visit: VisitId, outbound: Outbound, hotel: Sender<Message>) -> Self {
        Self {
            visit,
            outbound,
            hotel,
            why: None,
            is_spare: false,
        }
    }

    /// Another line to somebody who is in a room already.
    pub(crate) const fn spare(visit: VisitId, outbound: Outbound, hotel: Sender<Message>) -> Self {
        let mut spare = Self::new(visit, outbound, hotel);
        spare.is_spare = true;
        spare
    }
}

impl Client for Occupant {
    fn send(&self, packet: &Packet) {
        // One that cannot be written to is closing, and the hotel hears of that by itself.
        let _ = self.outbound.send(packet);
    }

    fn give_way(&mut self, to: Self) {
        self.outbound = to.outbound.clone();
    }

    fn left(mut self, why: Departure) {
        self.why = Some(why);
    }
}

impl Drop for Occupant {
    fn drop(&mut self) {
        if self.is_spare {
            return;
        }
        // Nobody is left to hear it when the hotel has closed.
        drop(self.hotel.send(Message::VisitEnded {
            visit: self.visit,
            why: self.why,
        }));
    }
}
