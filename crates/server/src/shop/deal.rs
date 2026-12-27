//! An offer the hotel holds out to everybody in a window of its own, so many times each.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::purse::{Booked, Currency};

use super::packet::count;
use super::{Receipt, Refusal};

const DEAL: Header = Header::new(119);
const NO_DEAL: Header = Header::new(1237);

/// Something that is sold for a price of its own until some time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deal {
    /// Its number.
    pub id: i32,
    /// What the client knows it by.
    pub code: String,
    /// What it is called.
    pub title: String,
    /// What is said of it.
    pub description: String,
    /// The picture in the window.
    pub image: String,
    /// The picture beside the room.
    pub icon: String,
    /// When it ends, in seconds since 1970.
    pub ends: i64,
    /// What it costs in credits.
    pub credits: i32,
    /// What it costs besides.
    pub points: i32,
    /// What the points are of.
    pub currency: i32,
    /// How often anybody may have it.
    pub most: i32,
    /// The offer of the shop that is sold.
    pub offer: i32,
    /// Words for the client, with a `;` between each and the next.
    pub words: String,
}

/// What somebody has done with a deal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dealings {
    /// How their client left the window. Only the client knows what it means.
    pub state: i32,
    /// How often they have had it.
    pub had: i32,
}

/// Somebody has a deal so many times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bargain {
    /// Which.
    pub deal: i32,
    /// How many times.
    pub times: i32,
    /// How often anybody may have it in all.
    pub most: i32,
    /// What it costs once, in credits.
    pub credits: i32,
    /// What it costs once besides.
    pub points: i32,
    /// What the points are of.
    pub currency: Currency,
}

/// What came of a bargain.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Struck {
    /// What they got, once for every time.
    pub receipts: Vec<Receipt>,
    /// What they paid for that.
    pub paid: Vec<(Currency, i32, Booked)>,
    /// Why it was not more, if it was not.
    pub refusal: Option<Refusal>,
}

impl Deal {
    /// Whether it is over.
    #[must_use]
    pub const fn is_over(&self, now: i64) -> bool {
        self.ends <= now
    }

    /// How often somebody may have it who asks for so many and has had some.
    #[must_use]
    pub fn left_for(&self, wanted: i32, had: i32) -> i32 {
        let left = self.most.max(0).saturating_sub(had.max(0));
        wanted.min(left).max(0)
    }
}

/// The window with a deal, for somebody who has done this with it.
///
/// # Errors
///
/// [`WriteError`] when it says more than fits in a packet.
pub fn deal(deal: &Deal, dealings: Dealings, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(DEAL, 256);
    packet.write_i32(dealings.state);
    packet.write_i32(deal.id);
    packet.write_string(&deal.code)?;
    packet.write_string(&deal.code)?;
    packet.write_i32(deal.credits);
    packet.write_i32(deal.points);
    packet.write_i32(deal.currency);
    packet.write_i32(deal.most.saturating_sub(dealings.had).max(0));
    let left = deal.ends.saturating_sub(now).max(0);
    packet.write_i32(i32::try_from(left).unwrap_or(i32::MAX));
    for text in [&deal.title, &deal.description, &deal.image, &deal.icon] {
        packet.write_string(text)?;
    }
    packet.write_i32(0);
    let words = words(&deal.words);
    packet.write_i32(count(words.len()));
    for word in words {
        packet.write_string(word)?;
    }
    Packet::seal(packet)
}

/// There is no such deal, or no longer.
///
/// # Errors
///
/// Never.
pub fn no_deal() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::new(NO_DEAL))
}

/// Takes the words apart. Empty ones at the end do not count, but no words at all are one empty one.
fn words(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return vec![""];
    }
    let mut words: Vec<&str> = text.split(';').collect();
    while words.last().is_some_and(|word| word.is_empty()) {
        words.pop();
    }
    words
}

#[cfg(test)]
mod tests {
    use super::{Deal, words};

    #[test]
    fn nobody_has_more_of_a_deal_than_there_is_for_them() {
        let deal = Deal {
            most: 5,
            ..Deal::default()
        };
        assert_eq!(deal.left_for(3, 0), 3);
        assert_eq!(deal.left_for(3, 4), 1);
        assert_eq!(deal.left_for(3, 9), 0);
        assert_eq!(deal.left_for(9, -3), 5);
        assert_eq!(Deal::default().left_for(1, 0), 0);
    }

    #[test]
    fn empty_words_at_the_end_do_not_count() {
        assert_eq!(words(""), [""]);
        assert_eq!(words("a;;b;;"), ["a", "", "b"]);
        assert_eq!(words(";"), [""; 0]);
    }
}
