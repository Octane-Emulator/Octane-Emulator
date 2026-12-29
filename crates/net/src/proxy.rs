//! Where a client really is, when a proxy stands between it and the hotel.
//!
//! A proxy says in a header whom it is passing on. Anybody can send that header, so it counts only
//! from a proxy the hotel knows, and only as far as such proxies vouch for it: each one adds the
//! address it saw at the end of the list, so everything further left than the last address one of
//! ours added is whatever the client chose to send.
//!
//! The reference implementation also knows Cloudflare's addresses by heart when the header is
//! Cloudflare's own. Here they are listed like any other proxy's, because they change.

use std::net::{IpAddr, SocketAddr};

/// The proxies the hotel knows, and the header they use. The machine the hotel runs on is always
/// one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Proxies {
    header: Option<String>,
    trusted: Vec<Range>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Range {
    /// `10.0.0.0/8`, or one address, which is all of its bits.
    Bits { network: IpAddr, length: u32 },
    /// `10.0.` or `2001:db8:`: every address written with that in front.
    Prefix(String),
}

impl Proxies {
    /// Reads the name of the header, empty for none, and the proxies: addresses, `10.0.0.0/8`, or
    /// `10.0.`, separated by commas. An entry that is none of these is left out and given back, for
    /// whoever set it up to hear of.
    #[must_use]
    pub fn parse(header: &str, trusted: &str) -> (Self, Vec<String>) {
        let header = header.trim();
        let mut unread = Vec::new();
        let mut ranges = Vec::new();
        for entry in trusted.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            match Range::parse(entry) {
                Some(range) => ranges.push(range),
                None => unread.push(entry.to_owned()),
            }
        }
        let proxies = Self {
            header: (!header.is_empty()).then(|| header.to_owned()),
            trusted: ranges,
        };
        (proxies, unread)
    }

    /// The header to read, if the hotel is behind a proxy at all.
    #[must_use]
    pub fn header(&self) -> Option<&str> {
        self.header.as_deref()
    }

    /// Whether this address is one of the hotel's own proxies.
    #[must_use]
    pub fn trust(&self, address: IpAddr) -> bool {
        let address = address.to_canonical();
        address.is_loopback() || self.trusted.iter().any(|range| range.holds(address))
    }

    /// Whom `peer` is passing on, by the header it sent.
    ///
    /// `None` when `peer` is no proxy of ours, or when the header names nobody or cannot be read.
    #[must_use]
    pub fn passed_on_by(&self, peer: IpAddr, header: &str) -> Option<IpAddr> {
        self.trust(peer).then(|| self.passed_on(header)).flatten()
    }

    /// Whom a header names that did not come from one of the hotel's own proxies, whoever sent it.
    #[must_use]
    pub fn passed_on(&self, header: &str) -> Option<IpAddr> {
        for hop in header.rsplit(',') {
            let hop = hop.trim().trim_matches('"').trim();
            if hop.is_empty() {
                continue;
            }
            // One that is no address breaks the chain: nothing left of it is vouched for.
            let address = address_of(hop)?;
            if !self.trust(address) {
                return Some(address);
            }
        }
        None
    }
}

impl Range {
    fn parse(entry: &str) -> Option<Self> {
        if let Some((network, length)) = entry.split_once('/') {
            let network: IpAddr = network.parse().ok()?;
            let length = length.parse().ok()?;
            return (length <= bits(network).1).then_some(Self::Bits { network, length });
        }
        if entry.ends_with(['.', ':']) && entry.parse::<IpAddr>().is_err() {
            return Some(Self::Prefix(entry.to_ascii_lowercase()));
        }
        let network: IpAddr = entry.parse().ok()?;
        Some(Self::Bits {
            network,
            length: bits(network).1,
        })
    }

    fn holds(&self, address: IpAddr) -> bool {
        match self {
            Self::Prefix(prefix) => address.to_string().starts_with(prefix),
            Self::Bits { network, length } => {
                let (ours, size) = bits(*network);
                let (theirs, their_size) = bits(address);
                // Shifting by every bit there is would be an overflow; with none to compare, all of
                // that kind of address belong.
                size == their_size
                    && (ours ^ theirs)
                        .checked_shr(size - length)
                        .is_none_or(|differs| differs == 0)
            }
        }
    }
}

/// An address as a number, and how many bits it has.
fn bits(address: IpAddr) -> (u128, u32) {
    match address {
        IpAddr::V4(address) => (u128::from(address.to_bits()), 32),
        IpAddr::V6(address) => (address.to_bits(), 128),
    }
}

/// An address as proxies write one: `1.2.3.4`, `1.2.3.4:5678`, `::1`, `[::1]` or `[::1]:5678`.
fn address_of(hop: &str) -> Option<IpAddr> {
    let bare = hop
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    bare.unwrap_or(hop)
        .parse()
        .or_else(|_| hop.parse::<SocketAddr>().map(|address| address.ip()))
        .ok()
        .map(|address| address.to_canonical())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::net::IpAddr;

    use super::Proxies;

    fn ip(address: &str) -> IpAddr {
        address.parse().unwrap()
    }

    fn behind(trusted: &str) -> Proxies {
        let (proxies, unread) = Proxies::parse("X-Forwarded-For", trusted);
        assert!(unread.is_empty(), "{unread:?}");
        proxies
    }

    #[test]
    fn the_header_counts_only_from_a_proxy_of_ours() {
        let proxies = behind("10.0.0.1");
        let header = "203.0.113.9";
        assert_eq!(
            proxies.passed_on_by(ip("10.0.0.1"), header),
            Some(ip("203.0.113.9"))
        );
        assert_eq!(
            proxies.passed_on_by(ip("127.0.0.1"), header),
            Some(ip("203.0.113.9"))
        );
        assert_eq!(proxies.passed_on_by(ip("10.0.0.12"), header), None);
        assert_eq!(proxies.passed_on_by(ip("10.0.0.1"), ""), None);
    }

    #[test]
    fn what_the_client_put_in_front_is_not_believed() {
        let proxies = behind("10.0.0.0/8");
        let peer = ip("10.0.0.1");
        let header = "1.1.1.1, 203.0.113.9, 10.2.3.4";
        assert_eq!(proxies.passed_on_by(peer, header), Some(ip("203.0.113.9")));
        assert_eq!(
            proxies.passed_on_by(peer, "1.1.1.1, nonsense, 10.2.3.4"),
            None
        );
        assert_eq!(proxies.passed_on_by(peer, "10.2.3.4, 127.0.0.1"), None);
        assert_eq!(proxies.passed_on_by(peer, " , "), None);
    }

    #[test]
    fn an_address_is_read_however_a_proxy_writes_it() {
        let proxies = behind("");
        for (written, meant) in [
            ("203.0.113.9:4711", "203.0.113.9"),
            ("\"[2001:db8::9]:4711\"", "2001:db8::9"),
            ("[2001:db8::9]", "2001:db8::9"),
            ("2001:db8::9", "2001:db8::9"),
            ("::ffff:203.0.113.9", "203.0.113.9"),
        ] {
            let address = proxies.passed_on_by(ip("::1"), written);
            assert_eq!(address, Some(ip(meant)), "{written}");
        }
    }

    #[test]
    fn proxies_are_named_by_address_by_block_or_by_how_they_begin() {
        let proxies = behind("192.0.2.7, 10.0.0.0/8, 172.16., 2001:db8::/32, fd00:1:");
        for ours in [
            "192.0.2.7",
            "10.255.0.1",
            "172.16.9.9",
            "2001:db8:1::1",
            "fd00:1::5",
        ] {
            assert!(proxies.trust(ip(ours)), "{ours}");
        }
        for other in [
            "192.0.2.70",
            "11.0.0.1",
            "172.160.0.1",
            "2001:db9::1",
            "fd00:12::5",
        ] {
            assert!(!proxies.trust(ip(other)), "{other}");
        }
        assert!(
            proxies.trust(ip("::ffff:10.0.0.1")),
            "as a dual-stack socket says it"
        );
        assert!(behind("0.0.0.0/0").trust(ip("8.8.8.8")));
        assert!(!behind("0.0.0.0/0").trust(ip("2001:db8::1")));
    }

    #[test]
    fn an_entry_that_is_none_of_these_is_given_back() {
        let (_, unread) = Proxies::parse("", "10.0.0.0/33, proxy.local, 10.0.0.1");
        assert_eq!(unread, ["10.0.0.0/33", "proxy.local"]);
    }
}
