//! What somebody has filled in.

use serde_json::{Map, Value};

use crate::navigator::trim;

/// The fields of a form, by their names.
#[derive(Debug)]
pub(super) struct Form(Map<String, Value>);

impl Form {
    /// Reads one. An empty one is one with no fields.
    pub(super) fn read(body: &[u8]) -> Option<Self> {
        if body.is_empty() {
            return Some(Self(Map::new()));
        }
        match serde_json::from_slice(body) {
            Ok(Value::Object(fields)) => Some(Self(fields)),
            _ => None,
        }
    }

    /// What a field says, or nothing.
    pub(super) fn text(&self, name: &str) -> String {
        match self.0.get(name) {
            Some(Value::String(text)) => text.clone(),
            Some(value @ (Value::Number(_) | Value::Bool(_))) => value.to_string(),
            _ => String::new(),
        }
    }

    /// What a field says, without what is around it.
    pub(super) fn trimmed(&self, name: &str) -> String {
        trim(&self.text(name)).to_owned()
    }

    pub(super) fn number(&self, name: &str) -> i32 {
        self.text(name).parse().unwrap_or(0)
    }

    pub(super) fn flag(&self, name: &str) -> bool {
        let text = self.text(name);
        text == "1" || text.eq_ignore_ascii_case("true")
    }
}

/// Whether somebody may be called this.
pub(super) fn is_name(name: &str) -> bool {
    (3..=25).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Whether this looks like an address for mail.
pub(super) fn is_mail(mail: &str) -> bool {
    let is_blank = |c: char| c.is_ascii_whitespace() || c == '\u{b}';
    let Some((name, host)) = mail.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && !mail.contains(is_blank)
        && !host.contains('@')
        && host
            .char_indices()
            .any(|(at, c)| c == '.' && at > 0 && at < host.len().saturating_sub(1))
}

/// Whether somebody can look like this.
pub(super) fn is_look(look: &str) -> bool {
    (1..=200).contains(&look.len())
        && look
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
}

/// How long a text is as a browser counts it.
pub(super) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::{Form, is_mail, is_name};

    #[test]
    #[expect(clippy::unwrap_used, reason = "a test may")]
    fn fields_are_read_as_far_as_they_make_sense() {
        let form = Form::read(br#"{"a":" x ","b":5,"c":true,"d":null,"e":[],"f":"1"}"#).unwrap();
        assert_eq!([form.text("a"), form.trimmed("a")], [" x ", "x"]);
        assert_eq!(
            [form.text("b"), form.text("d"), form.text("e")],
            ["5", "", ""]
        );
        assert_eq!([form.number("b"), form.number("a")], [5, 0]);
        assert!(form.flag("c") && form.flag("f") && !form.flag("b") && !form.flag("z"));
        assert!(Form::read(b"").is_some());
        assert!(Form::read(b"[]").is_none() && Form::read(b"{").is_none());
    }

    #[test]
    fn names_and_addresses_are_of_a_kind() {
        for (name, may) in [
            ("Duck.ie_-1", true),
            ("ab", false),
            ("a b c", false),
            ("séb", false),
        ] {
            assert_eq!(is_name(name), may, "{name}");
        }
        assert!(is_name(&"a".repeat(25)) && !is_name(&"a".repeat(26)));
        for (mail, may) in [
            ("a@b.c", true),
            ("a@b..c", true),
            ("a@b", false),
            ("a@.b", false),
            ("a@b.", false),
            ("a@@b.c", false),
            ("a b@c.d", false),
            ("@b.c", false),
        ] {
            assert_eq!(is_mail(mail), may, "{mail}");
        }
    }
}
