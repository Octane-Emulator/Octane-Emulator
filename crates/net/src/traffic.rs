//! Counting what goes over the connections.

use std::sync::atomic::{AtomicU64, Ordering};

/// How long the length and the header number of a packet are.
pub(crate) const FRAME: usize = 6;

/// What has gone over the connections since the hotel opened. What the rate limits kept out is not in it.
#[derive(Debug, Default)]
pub struct Traffic {
    packets_in: AtomicU64,
    packets_out: AtomicU64,
    bytes_in: AtomicU64,
    bytes_out: AtomicU64,
}

/// How much that was at some moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Carried {
    /// How many packets clients have sent.
    pub packets_in: u64,
    /// How many they were sent.
    pub packets_out: u64,
    /// How many bytes those of clients were.
    pub bytes_in: u64,
    /// How many bytes those to clients were.
    pub bytes_out: u64,
}

impl Traffic {
    /// How much it is so far.
    #[must_use]
    pub fn carried(&self) -> Carried {
        Carried {
            packets_in: self.packets_in.load(Ordering::Relaxed),
            packets_out: self.packets_out.load(Ordering::Relaxed),
            bytes_in: self.bytes_in.load(Ordering::Relaxed),
            bytes_out: self.bytes_out.load(Ordering::Relaxed),
        }
    }

    /// A packet has come whose body is this long.
    pub(crate) fn came(&self, body: usize) {
        count(&self.packets_in, &self.bytes_in, body.saturating_add(FRAME));
    }

    /// A packet has gone that is this long as a whole.
    pub(crate) fn went(&self, bytes: usize) {
        count(&self.packets_out, &self.bytes_out, bytes);
    }
}

fn count(packets: &AtomicU64, total: &AtomicU64, bytes: usize) {
    packets.fetch_add(1, Ordering::Relaxed);
    total.fetch_add(u64::try_from(bytes).unwrap_or(0), Ordering::Relaxed);
}
