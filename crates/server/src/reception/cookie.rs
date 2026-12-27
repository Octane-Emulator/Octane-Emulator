//! Where a page keeps who it is, so that no script on it can read that.

use jiff::Timestamp;

/// The only pages of the hotel that are sent it.
const PATH: &str = "/api/auth";

/// How that is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieCare {
    /// What it is called.
    pub name: String,
    /// Which other websites may have it sent: `Strict`, `Lax` or `None`.
    pub same_site: &'static str,
    /// Whether it is only sent where nobody can listen in.
    pub is_secure: bool,
}

impl CookieCare {
    /// Reads it from what the settings say.
    #[must_use]
    pub fn new(name: &str, same_site: &str, is_secure: bool) -> Self {
        let name = match name.trim() {
            "" => "octane_remember",
            name => name,
        };
        let same_site = match same_site.trim().to_ascii_lowercase().as_str() {
            "lax" => "Lax",
            "none" => "None",
            _ => "Strict",
        };
        Self {
            name: name.to_owned(),
            same_site,
            // A browser takes one for every website only when it is secure.
            is_secure: is_secure || same_site == "None",
        }
    }

    /// Finds it among everything a page has sent.
    #[must_use]
    pub fn find<'a>(&self, sent: &'a str) -> &'a str {
        sent.split(';')
            .filter_map(|cookie| cookie.trim().split_once('='))
            .find(|(name, _)| *name == self.name)
            .map_or("", |(_, value)| value.trim().trim_matches('"'))
    }

    /// Has a page keep this until then, or forget it with nothing and `now`.
    #[must_use]
    pub fn keep(&self, value: &str, until: i64, now: i64) -> String {
        let seconds = until.saturating_sub(now).max(0);
        let until = now.saturating_add(seconds);
        let date = Timestamp::from_second(until).unwrap_or_default();
        let date = date.strftime("%a, %d %b %Y %H:%M:%S");
        let Self {
            name, same_site, ..
        } = self;
        let secure = if self.is_secure { "Secure; " } else { "" };
        format!(
            "{name}={value}; Max-Age={seconds}; Expires={date} GMT; Path={PATH}; \
             {secure}HTTPOnly; SameSite={same_site}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::CookieCare;

    const NOW: i64 = 1_798_374_816;

    #[test]
    fn a_cookie_is_written_as_the_emulator_does() {
        let usual = CookieCare::new(" ", "", true);
        assert_eq!(
            usual.keep("a.b-c_d", NOW + 100, NOW),
            "octane_remember=a.b-c_d; Max-Age=100; Expires=Sun, 27 Dec 2026 12:35:16 GMT; \
             Path=/api/auth; Secure; HTTPOnly; SameSite=Strict"
        );
        assert_eq!(
            CookieCare::new("other", "none", false).keep("a.b", NOW + 100, NOW),
            "other=a.b; Max-Age=100; Expires=Sun, 27 Dec 2026 12:35:16 GMT; \
             Path=/api/auth; Secure; HTTPOnly; SameSite=None"
        );
        assert_eq!(
            CookieCare::new("other", "Lax", false).keep("a.b", NOW - 5, NOW),
            "other=a.b; Max-Age=0; Expires=Sun, 27 Dec 2026 12:33:36 GMT; \
             Path=/api/auth; HTTPOnly; SameSite=Lax"
        );
    }

    #[test]
    fn a_cookie_is_found_by_its_whole_name() {
        let care = CookieCare::new("me", "", true);
        assert_eq!(care.find("some=1; me=two.three; me=4"), "two.three");
        assert_eq!(care.find("you=1; meme=2"), "");
        assert_eq!(care.find(""), "");
    }
}
