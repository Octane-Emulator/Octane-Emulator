//! Whether something is an address a sound can be at, by the rules the emulator's `java.net.URI` has for one. They are those
//! of RFC 2396, but that most of what is not ASCII may be there as it is.

use std::net::Ipv6Addr;

use super::trim;

/// How long an address may be.
const LONGEST: usize = 255;

/// Signs that may be anywhere.
const PLAIN: &str = "-_.!~*'()";
/// Those that mean something in some places.
const QUERY: &str = ";/?:@&=+$,[]";
const PATH: &str = ";/:@&=+$,";
const AUTHORITY: &str = "$,;:@&=+";
const USER: &str = ";:&=+$,";

/// Whether a sound can be at this address: at one of the web, or at one that is somewhere in the hotel's own pages.
#[must_use]
pub fn is_address(text: &str) -> bool {
    let text = trim(text);
    if text.is_empty() || text.encode_utf16().count() > LONGEST {
        return false;
    }
    let (text, fragment) = split(text, '#');
    if !fragment.is_none_or(|fragment| consists_of(fragment, QUERY)) {
        return false;
    }
    let scheme = text.split_once(':');
    match scheme.filter(|(scheme, _)| !scheme.contains(['/', '?'])) {
        None => is_place(text, fragment.is_some()),
        Some((scheme, rest)) => {
            let is_web = ["http", "https"]
                .iter()
                .any(|web| scheme.eq_ignore_ascii_case(web));
            let is_right = if rest.starts_with('/') {
                is_place(rest, fragment.is_some())
            } else {
                !rest.is_empty() && consists_of(rest, QUERY)
            };
            is_web && is_right
        }
    }
}

fn split(text: &str, at: char) -> (&str, Option<&str>) {
    text.split_once(at)
        .map_or((text, None), |(one, other)| (one, Some(other)))
}

/// Whether there is nothing in a text but letters, digits, signs that are allowed and others by their numbers.
fn consists_of(text: &str, signs: &str) -> bool {
    let mut rest = text.chars();
    while let Some(sign) = rest.next() {
        let is_right = match sign {
            '%' => {
                let is_hex = |sign: Option<char>| sign.is_some_and(|sign| sign.is_ascii_hexdigit());
                is_hex(rest.next()) && is_hex(rest.next())
            }
            _ if sign.is_ascii() => {
                sign.is_ascii_alphanumeric() || PLAIN.contains(sign) || signs.contains(sign)
            }
            _ => !sign.is_whitespace() && !sign.is_control(),
        };
        if !is_right {
            return false;
        }
    }
    true
}

/// Whether this is a path, with whose machine it is on before it or without, and what is asked there. Something
/// may go on after it.
fn is_place(text: &str, goes_on: bool) -> bool {
    let (text, query) = split(text, '?');
    if !query.is_none_or(|query| consists_of(query, QUERY)) {
        return false;
    }
    let Some(rest) = text.strip_prefix("//") else {
        return consists_of(text, PATH);
    };
    let (machine, path) = match rest.find('/') {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    // Nothing may stand for this machine, but not at the very end.
    let has_machine = if machine.is_empty() {
        goes_on || !path.is_empty() || query.is_some()
    } else {
        is_machine(machine)
    };
    has_machine && consists_of(path, PATH)
}

/// Whether this can be the name of a machine. Hardly anything cannot, but brackets are for addresses of the new kind only.
fn is_machine(text: &str) -> bool {
    if consists_of(text, AUTHORITY) {
        return true;
    }
    let machine = match text.split_once('@') {
        Some((user, machine)) if consists_of(user, USER) => machine,
        Some(_) => return false,
        None => text,
    };
    let inside = machine
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'));
    let Some((address, port)) = inside else {
        return false;
    };
    let (address, scope) = split(address, '%');
    let is_scope = |sign: char| sign.is_ascii_alphanumeric() || sign == '_' || sign == '.';
    let has_scope = scope.is_none_or(|scope| !scope.is_empty() && scope.chars().all(is_scope));
    let has_port = port.is_empty()
        || port.strip_prefix(':').is_some_and(|port| {
            port.bytes().all(|digit| digit.is_ascii_digit())
                && (port.is_empty() || port.parse::<i32>().is_ok())
        });
    has_scope && has_port && address.parse::<Ipv6Addr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::is_address;

    #[test]
    fn sounds_are_on_the_web_or_in_the_hotels_own_pages() {
        for right in [
            "https://a.b/c.mp3",
            "HTTP://a.b:80/c%20d.mp3?x=[1]#y",
            "/sounds/bell.mp3",
            "bell.mp3",
            "//a.b/c",
            "http:bell",
            "http:///bell",
            "//#x",
            "http://ä_b/ö",
            "http://[::1%eth0]:80/x",
        ] {
            assert!(is_address(right), "{right}");
        }
        for wrong in [
            "",
            " ",
            "ftp://a.b/c",
            "javascript:x()",
            "data:audio/mp3;base64,AAAA",
            "https://a.b/c d.mp3",
            "https://a.b/50%",
            "http://",
            "http:",
            ":x",
            "http://[a]/",
            "/a[1].mp3",
            "/a\u{a0}b",
            "/a#b#c",
        ] {
            assert!(!is_address(wrong), "{wrong}");
        }
        assert!(is_address(&"x".repeat(255)));
        assert!(!is_address(&"x".repeat(256)));
    }
}
