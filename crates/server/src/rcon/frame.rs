//! Where what somebody sends begins and ends: with the brackets around it.

/// How far something is that is being received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Progress {
    /// There is more to come.
    Partial,
    /// It is whole, and ends before this byte.
    Whole(usize),
    /// It does not begin as it should.
    Garbled,
}

/// Finds the end of what is received. It looks at each byte once.
#[derive(Debug, Default)]
pub(super) struct Framer {
    /// How many bytes it has looked at.
    seen: usize,
    /// How many brackets are open.
    depth: usize,
    is_in_text: bool,
    is_escaped: bool,
}

impl Framer {
    /// Looks at what has been received since, given all there is.
    pub(super) fn look(&mut self, received: &[u8]) -> Progress {
        for &byte in received.iter().skip(self.seen) {
            self.seen = self.seen.saturating_add(1);
            if self.is_in_text {
                match byte {
                    _ if self.is_escaped => self.is_escaped = false,
                    b'\\' => self.is_escaped = true,
                    b'"' => self.is_in_text = false,
                    _ => {}
                }
                continue;
            }
            match byte {
                b'{' | b'[' => self.depth = self.depth.saturating_add(1),
                _ if self.depth == 0 => {
                    // A tab up to a carriage return, or one of the marks between records.
                    if !matches!(byte, b' ' | 9..=13 | 28..=31) {
                        return Progress::Garbled;
                    }
                }
                b'}' | b']' => {
                    self.depth = self.depth.saturating_sub(1);
                    if self.depth == 0 {
                        return Progress::Whole(self.seen);
                    }
                }
                b'"' => self.is_in_text = true,
                _ => {}
            }
        }
        Progress::Partial
    }
}

#[cfg(test)]
mod tests {
    use super::{Framer, Progress};

    #[test]
    fn it_ends_with_the_last_bracket_however_it_comes_in() {
        let sent = br#" {"a":"}\"]","b":[{}]} {"#;
        assert_eq!(Framer::default().look(sent), Progress::Whole(22));
        let mut framer = Framer::default();
        for end in 0..22 {
            let part = sent.get(..end).unwrap_or_default();
            assert_eq!(framer.look(part), Progress::Partial, "{end}");
        }
        assert_eq!(framer.look(sent), Progress::Whole(22));
    }

    #[test]
    fn it_begins_with_a_bracket() {
        assert_eq!(Framer::default().look(b"GET / HTTP"), Progress::Garbled);
        assert_eq!(Framer::default().look(b"\r\n"), Progress::Partial);
    }
}
