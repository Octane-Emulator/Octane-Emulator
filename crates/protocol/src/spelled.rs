//! Showing what is in a packet to somebody who looks for a fault.

use std::fmt::{self, Write};

/// How much of it is shown, in bytes.
const MOST: usize = 2_000;

/// The body of a packet with its letters as they are, and every other byte as its number in brackets: nobody knows from the
/// bytes alone which of them belong together.
///
/// A new line is such a number as well, so that nobody can make up a line of a log.
#[derive(Debug, Clone, Copy)]
pub struct Spelled<'a>(pub &'a [u8]);

impl fmt::Display for Spelled<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (shown, rest) = self.0.split_at(self.0.len().min(MOST));
        for chunk in shown.utf8_chunks() {
            for letter in chunk.valid().chars() {
                if letter.is_control() || matches!(letter, '[' | ']') {
                    write!(f, "[{}]", u32::from(letter))?;
                } else {
                    f.write_char(letter)?;
                }
            }
            for byte in chunk.invalid() {
                write!(f, "[{byte}]")?;
            }
        }
        if !rest.is_empty() {
            write!(f, " and {} bytes more", rest.len())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Spelled;

    #[test]
    fn letters_are_shown_and_the_rest_is_counted_out() {
        let spelled = |body: &[u8]| Spelled(body).to_string();
        assert_eq!(spelled(b"\0\0\0\x07\0\x02Hi"), "[0][0][0][7][0][2]Hi");
        assert_eq!(spelled("é[\n\u{1b}\u{ff}".as_bytes()), "é[91][10][27]ÿ");
        assert_eq!(spelled(b"a\xffb"), "a[255]b");
        assert_eq!(spelled(&[b'a'; 2_010]).len(), 2_000 + 18);
        assert_eq!(spelled(b""), "");
    }
}
