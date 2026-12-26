//! Which web pages may open a connection to the hotel.
//!
//! A browser says which page a WebSocket is opened from. Without this check any page a player visits
//! could open one to the hotel from their browser.

/// The pages that may, by the host they are on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origins {
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    /// `*`: any page, and also a client that names none, which only a program does.
    Any,
    /// `hotel.com`: that host.
    Host(String),
    /// `*.hotel.com`: that host and every one under it.
    Under(String),
}

impl Origins {
    /// Reads a list separated by commas. An entry that says nothing is left out, and an empty list
    /// lets nobody in.
    #[must_use]
    pub fn parse(list: &str) -> Self {
        let entries = list
            .split(',')
            .map(|entry| entry.trim().to_ascii_lowercase())
            .filter_map(|entry| {
                if entry == "*" {
                    return Some(Entry::Any);
                }
                let (host, under) = entry
                    .strip_prefix('*')
                    .map_or((entry.as_str(), false), |rest| {
                        (rest.strip_prefix('.').unwrap_or(rest), true)
                    });
                match (host.is_empty(), under) {
                    (true, _) => None,
                    (false, true) => Some(Entry::Under(host.to_owned())),
                    (false, false) => Some(Entry::Host(host.to_owned())),
                }
            })
            .collect();
        Self { entries }
    }

    /// Whether a connection opened from this page may go on. `None` is one that named no page.
    #[must_use]
    pub fn allow(&self, origin: Option<&str>) -> bool {
        let host = origin.and_then(host_of);
        self.entries.iter().any(|entry| match (entry, &host) {
            (Entry::Any, _) => true,
            (_, None) => false,
            (Entry::Host(allowed), Some(host)) => host == allowed,
            (Entry::Under(allowed), Some(host)) => {
                host == allowed
                    || host
                        .strip_suffix(allowed.as_str())
                        .is_some_and(|rest| rest.ends_with('.'))
            }
        })
    }
}

/// The reference implementation's default: the machine the hotel runs on.
impl Default for Origins {
    fn default() -> Self {
        Self {
            entries: vec![Entry::Host("localhost".to_owned())],
        }
    }
}

/// The host in `https://www.hotel.com:8443`, in lower case and without the `www.`.
fn host_of(origin: &str) -> Option<String> {
    let (_, rest) = origin.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => authority,
    };
    // A page's origin never has a user in it; something that does is trying to look like another.
    if host.is_empty() || host.contains('@') {
        return None;
    }
    let host = host.to_ascii_lowercase();
    Some(
        host.strip_prefix("www.")
            .map_or_else(|| host.clone(), str::to_owned),
    )
}

#[cfg(test)]
mod tests {
    use super::Origins;

    #[test]
    fn a_host_is_let_in_from_any_port_and_with_or_without_www() {
        let origins = Origins::parse("hotel.com, localhost");
        for page in [
            "https://hotel.com",
            "https://www.hotel.com",
            "http://HOTEL.com:8443",
            "http://localhost:5173",
        ] {
            assert!(origins.allow(Some(page)), "{page}");
        }
    }

    #[test]
    fn a_host_that_only_looks_like_one_is_not() {
        let origins = Origins::parse("hotel.com,*.club.com");
        for page in [
            "https://evilhotel.com",
            "https://hotel.com.evil.com",
            "https://play.hotel.com",
            "https://evilclub.com",
            "https://hotel.com@evil.com",
            "https://hotel.com:80@evil.com",
            "hotel.com",
            "null",
            "",
        ] {
            assert!(!origins.allow(Some(page)), "{page}");
        }
    }

    #[test]
    fn a_star_takes_the_host_and_everything_under_it() {
        let origins = Origins::parse("*.hotel.com");
        assert!(origins.allow(Some("https://hotel.com")));
        assert!(origins.allow(Some("https://play.hotel.com")));
        assert!(origins.allow(Some("https://a.b.hotel.com")));
    }

    #[test]
    fn a_client_that_names_no_page_needs_the_star_alone() {
        assert!(Origins::parse("*").allow(None));
        assert!(!Origins::parse("*.hotel.com").allow(None));
        assert!(!Origins::default().allow(None));
    }

    #[test]
    fn a_list_that_says_nothing_lets_nobody_in() {
        for list in ["", " , ,", "*."] {
            assert!(
                !Origins::parse(list).allow(Some("https://hotel.com")),
                "{list:?}"
            );
        }
    }
}
