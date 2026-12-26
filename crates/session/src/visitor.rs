//! Who a connection counts as, for the purpose of a per-client limit.
//!
//! A limit counted per address is only as good as its idea of an address. An IPv4 client is one
//! address, but an IPv6 client is normally handed a whole /64 and can move through it for free, so
//! counting IPv6 per address would let any such client reset its counters at will. A /64 is
//! therefore one visitor.
//!
//! # Fidelity
//!
//! The policy is the reference implementation's `ClientAddressBucket`, with a better
//! representation: it buckets by parsing strings and falls back to the string itself when a parse
//! fails, which is a case this crate cannot have, because a [`Visitor`] is built from an
//! [`IpAddr`] that is valid by construction.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The key a per-address limit counts a client under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Visitor {
    /// One IPv4 address, counted on its own.
    Address(Ipv4Addr),
    /// The first 64 bits of an IPv6 address: the whole prefix counts as one client.
    Prefix([u8; 8]),
}

impl Visitor {
    /// The visitor an address counts as.
    ///
    /// An IPv4-mapped IPv6 address, as a dual-stack socket reports for an IPv4 client, is unwrapped
    /// to the IPv4 address it carries; otherwise a client would be counted differently depending on
    /// how the server happens to be listening.
    #[must_use]
    pub fn of(ip: IpAddr) -> Self {
        match ip {
            IpAddr::V4(address) => Self::Address(address),
            IpAddr::V6(address) => address
                .to_ipv4_mapped()
                .map_or_else(|| Self::prefix_of(address), Self::Address),
        }
    }

    /// Decides who to count a connection under, given what the socket says and what a trusted proxy
    /// claims.
    ///
    /// `None` means the connection cannot be attributed to anyone and so is not counted: the peer
    /// is a trusted proxy that forwarded no address. The reference implementation does the same.
    /// It is a gap, but a deliberate one — the alternative is counting every client behind that
    /// proxy as one, which would cut the hotel off from all of them at once.
    #[must_use]
    pub fn identify(
        forwarded: Option<IpAddr>,
        peer: IpAddr,
        peer_is_trusted_proxy: bool,
    ) -> Option<Self> {
        if let Some(forwarded) = forwarded {
            return Some(Self::of(forwarded));
        }
        if peer_is_trusted_proxy {
            return None;
        }
        Some(Self::of(peer))
    }

    fn prefix_of(address: Ipv6Addr) -> Self {
        let octets = address.octets();
        let mut prefix = [0_u8; 8];
        prefix.copy_from_slice(octets.split_at(8).0);
        Self::Prefix(prefix)
    }
}
