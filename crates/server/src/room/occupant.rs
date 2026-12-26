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
}

impl Occupant {
    pub(crate) const fn new(visit: VisitId, outbound: Outbound, hotel: Sender<Message>) -> Self {
        Self {
            visit,
            outbound,
            hotel,
            why: None,
        }
    }
}

impl Client for Occupant {
    fn send(&self, packet: &Packet) {
        // One that cannot be written to is closing, and the hotel hears of that by itself.
        let _ = self.outbound.send(packet);
    }

    fn left(mut self, why: Departure) {
        self.why = Some(why);
    }
}

impl Drop for Occupant {
    fn drop(&mut self) {
        // Nobody is left to hear it when the hotel has closed.
        drop(self.hotel.send(Message::VisitEnded {
            visit: self.visit,
            why: self.why,
        }));
    }
}
