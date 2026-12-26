//! Reading what a bot is to say.

use polaris_game::room::bot::Patter;

use crate::chat::{settle, shorten};

/// What a client puts between one part of it and the next.
const BETWEEN_PARTS: &str = ";#;";

/// How much a client may send for it, in its way of counting: as much as the database holds.
const MAX_SENT: usize = 5112;

/// How long a bot waits between two lines when its owner has not said so in numbers, in seconds.
const EVERY: u32 = 7;

/// How much a bot may say, and how often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatterLimits {
    /// How long all its lines may be together, in the client's way of counting. What is over is cut
    /// off.
    pub length: usize,
    /// How many seconds it waits at least before each.
    pub least_wait: u32,
    /// How many it waits at most.
    pub longest_wait: u32,
}

impl PatterLimits {
    /// The wait that comes nearest to this many seconds.
    fn wait(&self, seconds: i32) -> u32 {
        u32::try_from(seconds)
            .unwrap_or(0)
            .min(self.longest_wait)
            .max(self.least_wait)
    }
}

/// Reads what a client sends to have a bot say something: the lines, whether it says them of its own
/// accord, how many seconds apart, and whether in any order. `censor` has the last word on each line.
///
/// `None` is nothing to go by, or lines in which there is no end to the markup. The bot keeps what it
/// has then.
pub fn read_patter(
    sent: &str,
    limits: &PatterLimits,
    censor: impl Fn(&str) -> String,
) -> Option<Patter> {
    if sent.encode_utf16().count() > MAX_SENT {
        return None;
    }
    let mut parts: Vec<&str> = sent.split(BETWEEN_PARTS).collect();
    // As the reference implementation splits it.
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    let [texts @ .., is_spoken, every, is_shuffled] = parts.as_slice() else {
        return None;
    };

    let mut lines = Vec::new();
    let mut left = limits.length;
    for text in texts.iter().flat_map(|text| text.split('\r')) {
        let line = censor(&settle(text)?);
        let line = shorten(&line, left);
        if !line.is_empty() {
            left = left.saturating_sub(line.encode_utf16().count());
            lines.push(line.to_owned());
        }
    }
    let is_true = |part: &str| part.eq_ignore_ascii_case("true");
    Some(Patter {
        lines,
        is_spoken: is_true(is_spoken),
        is_shuffled: is_true(is_shuffled),
        every: every.parse().map_or(EVERY, |seconds| limits.wait(seconds)),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{PatterLimits, read_patter};

    const LIMITS: PatterLimits = PatterLimits {
        length: 10,
        least_wait: 5,
        longest_wait: 60,
    };

    fn lines(sent: &str) -> Option<Vec<String>> {
        let sent = format!("{sent};#;true;#;7;#;false");
        read_patter(&sent, &LIMITS, |line| line.replace("damn", "")).map(|patter| patter.lines)
    }

    #[test]
    fn all_lines_together_are_as_long_as_they_may_be() {
        assert_eq!(lines("one\rtwo;#;three").unwrap(), ["one", "two", "thre"]);
        assert_eq!(
            lines("one\rtwo\rfour\rfive").unwrap(),
            ["one", "two", "four"]
        );
        assert_eq!(lines("12345678😀😀").unwrap(), ["12345678😀"]);
    }

    #[test]
    fn a_line_with_nothing_left_in_it_is_none() {
        assert_eq!(lines("damn\r\r<i>\rone").unwrap(), ["one"]);
    }

    #[test]
    fn nobody_sends_more_than_there_is_room_for() {
        let of_length = |length: usize| read_patter(&"x".repeat(length), &LIMITS, str::to_owned);
        assert_eq!(of_length(5113), None);
        let sent = format!("{};#;true;#;7;#;false", "x".repeat(5094));
        assert_eq!(sent.len(), 5113);
        assert_eq!(read_patter(&sent, &LIMITS, str::to_owned), None);
        assert!(read_patter(&sent[1..], &LIMITS, str::to_owned).is_some());
    }

    #[test]
    fn the_least_wait_counts_in_a_hotel_that_has_the_two_the_wrong_way_round() {
        let limits = PatterLimits {
            least_wait: 90,
            ..LIMITS
        };
        assert_eq!(limits.wait(70), 90);
    }
}
