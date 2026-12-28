//! Getting pictures from elsewhere for a photo.
//!
//! What a client says is on a photo can be an address, and whoever writes their own client can say anything there. So this
//! asks nobody inside the hotel's own network. A name is looked up once, what it stands for is looked at, and that is
//! what is asked, whatever the name stands for a moment later.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};

use polaris_photo::Fetch;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

/// How pictures from elsewhere are got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchCare {
    /// How many there may be on a photo.
    pub most: u32,
    /// How long all of them may take.
    pub patience: Duration,
    /// How long it may take to reach somebody.
    pub patience_to_connect: Duration,
    /// How long somebody may take to answer.
    pub patience_to_read: Duration,
    /// How long one may be, in bytes.
    pub longest: u64,
    /// How many points one may have.
    pub largest: u64,
    /// Who may be asked wherever they are: names, or `*.` and what they end in.
    pub trusted: Vec<String>,
}

/// Gets pictures.
#[derive(Debug)]
pub struct Fetcher {
    agent: ureq::Agent,
    longest: u64,
}

impl Fetcher {
    /// One that does it this way.
    #[must_use]
    pub fn new(care: &FetchCare) -> Self {
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_idle_connections(0)
            .user_agent("Polaris-Camera")
            .accept("image/*")
            .timeout_connect(Some(care.patience_to_connect))
            .timeout_recv_response(Some(care.patience_to_read))
            .build();
        let guide = Guide {
            trusted: care.trusted.clone(),
            guide: DefaultResolver::default(),
        };
        Self {
            agent: ureq::Agent::with_parts(config, DefaultConnector::default(), guide),
            longest: care.longest,
        }
    }

    fn get(&self, address: &str, left: Duration) -> Result<Option<Vec<u8>>, ureq::Error> {
        let Ok(uri) = address.parse::<Uri>() else {
            return Ok(None);
        };
        let is_web = uri
            .scheme_str()
            .is_some_and(|scheme| ["http", "https"].contains(&scheme));
        let is_plain = uri
            .authority()
            .is_some_and(|authority| !authority.as_str().contains('@'));
        if !is_web || !is_plain {
            return Ok(None);
        }
        let asked = self.agent.get(uri).config();
        let mut said = asked.timeout_global(Some(left)).build().call()?;
        if said.status() != 200 {
            return Ok(None);
        }
        let file = said.body_mut().with_config().limit(self.longest);
        file.read_to_vec().map(Some)
    }
}

impl Fetch for Fetcher {
    fn fetch(&self, address: &str, until: Instant) -> Option<Vec<u8>> {
        let left = until.checked_duration_since(Instant::now())?;
        self.get(address, left).unwrap_or_else(|error| {
            tracing::debug!(address, %error, "a picture for a photo is not to be had");
            None
        })
    }
}

/// Finds out where somebody is, and says nothing when that is within the hotel's own network.
#[derive(Debug)]
struct Guide {
    trusted: Vec<String>,
    guide: DefaultResolver,
}

impl Resolver for Guide {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.guide.resolve(uri, config, timeout)?;
        let is_trusted = uri
            .host()
            .is_some_and(|host| is_trusted(host, &self.trusted));
        let is_fine = is_trusted || !found.iter().any(|address| is_internal(address.ip()));
        let Some(&first) = found.first().filter(|_| is_fine) else {
            return Err(ureq::Error::HostNotFound);
        };
        let mut one = self.guide.empty();
        one.push(first);
        Ok(one)
    }
}

fn is_trusted(host: &str, trusted: &[String]) -> bool {
    let host = host.trim_matches(['[', ']']).to_lowercase();
    trusted.iter().any(|name| match name.strip_prefix("*.") {
        Some("") => false,
        Some(end) => {
            let before = host.strip_suffix(end);
            before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
        }
        None => *name == host,
    })
}

/// Networks that are nobody's on the internet, each with how many bits of it count.
const INTERNAL: [(Ipv4Addr, u32); 15] = [
    (Ipv4Addr::UNSPECIFIED, 8),
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(100, 64, 0, 0), 10),
    (Ipv4Addr::new(127, 0, 0, 0), 8),
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 0, 0, 0), 24),
    (Ipv4Addr::new(192, 0, 2, 0), 24),
    (Ipv4Addr::new(192, 88, 99, 0), 24),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(198, 18, 0, 0), 15),
    (Ipv4Addr::new(198, 51, 100, 0), 24),
    (Ipv4Addr::new(203, 0, 113, 0), 24),
    (Ipv4Addr::new(224, 0, 0, 0), 4),
    (Ipv4Addr::new(240, 0, 0, 0), 4),
];

/// The same of longer addresses.
const INTERNAL_V6: [(Ipv6Addr, u32); 12] = [
    (Ipv6Addr::UNSPECIFIED, 128),
    (Ipv6Addr::LOCALHOST, 128),
    (Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0, 0), 96),
    (Ipv6Addr::new(0x64, 0xff9b, 1, 0, 0, 0, 0, 0), 48),
    (Ipv6Addr::new(0x100, 0, 0, 0, 0, 0, 0, 0), 64),
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 23),
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x2002, 0, 0, 0, 0, 0, 0, 0), 16),
    (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),
    (Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10),
    (Ipv6Addr::new(0xfec0, 0, 0, 0, 0, 0, 0, 0), 10),
    (Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0), 8),
];

fn is_internal(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            let differs = |other: Ipv4Addr| (address.to_bits() ^ other.to_bits()).leading_zeros();
            INTERNAL
                .iter()
                .any(|&(network, bits)| differs(network) >= bits)
        }
        IpAddr::V6(address) => {
            let differs = |other: Ipv6Addr| (address.to_bits() ^ other.to_bits()).leading_zeros();
            INTERNAL_V6
                .iter()
                .any(|&(network, bits)| differs(network) >= bits)
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test may fail that way")]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::thread;
    use std::time::{Duration, Instant};

    use polaris_photo::Fetch as _;

    use super::{FetchCare, Fetcher, is_internal, is_trusted};

    fn care(trusted: &[&str]) -> FetchCare {
        let second = Duration::from_secs(1);
        FetchCare {
            most: 1,
            patience: second,
            patience_to_connect: second,
            patience_to_read: second,
            longest: 10,
            largest: 100,
            trusted: trusted.iter().map(|&name| name.to_owned()).collect(),
        }
    }

    /// Asks for something that is answered like this, from somebody who is trusted.
    fn ask(answer: &'static str) -> Option<Vec<u8>> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/a.png?b=1", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut caller, _) = listener.accept().unwrap();
            let mut asked = [0; 1024];
            let length = caller.read(&mut asked).unwrap();
            caller.write_all(answer.as_bytes()).unwrap();
            String::from_utf8_lossy(asked.get(..length).unwrap()).into_owned()
        });
        let until = Instant::now() + Duration::from_secs(5);
        let file = Fetcher::new(&care(&["127.0.0.1"])).fetch(&address, until);
        assert!(server.join().unwrap().starts_with("GET /a.png?b=1 "));
        file
    }

    #[test]
    fn a_picture_is_fetched_from_somebody_who_is_trusted() {
        let answer = "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc";
        assert_eq!(ask(answer).unwrap(), b"abc");
    }

    #[test]
    fn nothing_comes_of_a_long_one_or_of_being_sent_elsewhere() {
        assert_eq!(ask("HTTP/1.1 200 OK\r\n\r\nabcdefghijkl"), None);
        let moved = "HTTP/1.1 302 Found\r\nLocation: http://x/\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(ask(moved), None);
        assert_eq!(ask("HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n"), None);
    }

    #[test]
    fn nobody_within_the_own_network_is_asked() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let fetcher = Fetcher::new(&care(&[]));
        let until = Instant::now() + Duration::from_secs(5);
        for address in [
            format!("http://127.0.0.1:{port}/"),
            format!("http://localhost:{port}/"),
            format!("http://[::ffff:127.0.0.1]:{port}/"),
            format!("http://a@127.0.0.1:{port}/"),
            format!("ftp://127.0.0.1:{port}/"),
            "http://".to_owned(),
        ] {
            assert_eq!(fetcher.fetch(&address, until), None, "{address}");
        }
        assert!(listener.accept().is_err(), "nobody has called");
    }

    #[test]
    fn a_network_is_known_by_its_first_bits() {
        for address in [
            "10.1.2.3",
            "100.127.0.1",
            "172.31.0.1",
            "192.168.1.1",
            "255.255.255.255",
            "::1",
            "fd00::1",
            "fe80::1",
            "64:ff9b::a00:1",
            "2001:1ff::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(is_internal(address.parse().unwrap()), "{address}");
        }
        for address in [
            "1.1.1.1",
            "100.128.0.1",
            "172.32.0.1",
            "2001:200::1",
            "2606:4700::1",
        ] {
            assert!(!is_internal(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn a_name_is_trusted_with_all_below_it() {
        let trusted = care(&["one.test", "*.two.test", "*.", "*"]).trusted;
        for host in ["ONE.test", "two.test", "a.two.test"] {
            assert!(is_trusted(host, &trusted), "{host}");
        }
        for host in ["a.one.test", "atwo.test", "x.test"] {
            assert!(!is_trusted(host, &trusted), "{host}");
        }
    }
}
