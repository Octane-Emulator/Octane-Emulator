//! What the creator tools are told of the wired in a room.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Line, LogLevel, LogQuery, Monitor, Trouble};
use crate::room::wired::chests::TOO_MANY_ASKED;
use crate::room::wired::filming::{NOT_GUIDED, TOO_MANY};
use crate::room::wired::media::NO_PACK;

const TROUBLES: Header = Header::new(15);
const PAGE: Header = Header::new(918);
const STATS: Header = Header::new(1891);
const EVERYTHING: Header = Header::new(5101);

/// How many lines there are on a page at most.
const MOST_ON_A_PAGE: i32 = 200;

/// The numbers of what lines come from: the room itself, and its boxes.
const BY_THE_ROOM: u8 = 0;
const BY_A_BOX: u8 = 1;

/// Nothing has come up yet, where it is said how long ago that was.
const NEVER: i64 = -1;

/// The troubles clients have a list of, by the numbers they know them by. Two of them have the same.
const LISTED: [(i32, Trouble); 10] = [
    (0, Trouble::TooMuchWork),
    (1, Trouble::TooMuchWaits),
    (2, Trouble::TooSlow),
    (3, Trouble::Heavy),
    (4, Trouble::Stopped),
    (5, Trouble::TooDeep),
    (6, Trouble::TooManyVariables),
    (7, Trouble::DealFailed),
    (8, Trouble::NotPlaced),
    (8, Trouble::TooManyGauges),
];

/// What boxes run into that whoever has rights is told of, by number and name, and the key of what they are told.
const FAILURES: [(i32, &str, LogLevel, &str); 4] = [
    (
        9,
        "GROUP_INVITATION_LIMIT",
        LogLevel::Warning,
        TOO_MANY_ASKED,
    ),
    (10, "CAMERA_NOT_CONTROLLED", LogLevel::Warning, NOT_GUIDED),
    (11, "CINEMATIC_SPEECH_LIMIT", LogLevel::Warning, TOO_MANY),
    (12, "TRAX_PACK_NOT_IN_ROOM", LogLevel::Error, NO_PACK),
];

/// Those that are not on a list of theirs.
const OWN: [(i32, Trouble); 3] = [
    (100, Trouble::NothingThere),
    (101, Trouble::OutOfReach),
    (102, Trouble::Written),
];

/// How much there is of something, and how much there may be.
pub(in crate::room::wired) type OfAll = (usize, usize);

fn number(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn signed(number: u32) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn write_long(packet: &mut PacketWriter, number: i64) {
    packet.write_raw(&number.to_be_bytes());
}

/// Something that can come up, how often it has, and how long ago that was the last time.
fn write_trouble(
    packet: &mut PacketWriter,
    (id, name, level): (i32, &str, LogLevel),
    seen: Option<(u32, i64)>,
    now: i64,
) -> Result<(), WriteError> {
    let seen = seen.filter(|&(count, _)| count > 0);
    packet.write_i32(id);
    packet.write_string(name)?;
    packet.write_string(level.name())?;
    packet.write_i32(seen.map_or(0, |(count, _)| signed(count)));
    let ago = seen.map_or(NEVER, |(_, last)| now.saturating_sub(last).max(0));
    write_long(packet, ago);
    Ok(())
}

impl Monitor {
    /// How much wired does in the room, and how much there is of what it can only have so much of: the furniture on the
    /// floor and on the walls, and the variables that furniture, people and the room have for good.
    ///
    /// # Errors
    ///
    /// None that can happen: it is a few numbers.
    pub fn stats(&self, counts: [OfAll; 5]) -> Result<Packet, WriteError> {
        let mut packet = PacketWriter::with_capacity(STATS, 57);
        packet.write_f64(self.window.asked.into());
        packet.write_f64(self.rules.work.into());
        packet.write_bool(self.is_heavy);
        for (count, most) in counts {
            packet.write_i32(number(count));
            packet.write_i32(number(most));
        }
        Packet::seal(packet)
    }

    /// How often each thing has come up, and how long ago that was the last time.
    ///
    /// # Errors
    ///
    /// None that can happen: the names are short.
    pub fn troubles(&self, now: i64) -> Result<Packet, WriteError> {
        let mut packet = PacketWriter::with_capacity(TROUBLES, 640);
        packet.write_i32(number(LISTED.len() + FAILURES.len() + OWN.len()));
        let tally = |trouble: Trouble| self.tally(trouble).map(|tally| (tally.count, tally.last));
        for (id, trouble) in LISTED {
            // It is a warning, but not on this list.
            let (name, level) = match trouble {
                Trouble::NotPlaced => ("PLACEMENT_FAILURE", LogLevel::Error),
                other => (other.name(), other.level()),
            };
            write_trouble(&mut packet, (id, name, level), tally(trouble), now)?;
        }
        for (id, name, level, key) in FAILURES {
            let failures = self.failures.get(key).copied();
            write_trouble(&mut packet, (id, name, level), failures, now)?;
        }
        for (id, trouble) in OWN {
            let row = (id, trouble.name(), trouble.level());
            write_trouble(&mut packet, row, tally(trouble), now)?;
        }
        Packet::seal(packet)
    }

    /// Everything there is to know of it, for the clients that ask for more than others do.
    ///
    /// # Errors
    ///
    /// [`WriteError`] if it is too long to send, which it is not, as no more is kept than fits.
    pub fn everything(&self, now: i64) -> Result<Packet, WriteError> {
        let rules = &self.rules;
        let mut packet = PacketWriter::with_capacity(EVERYTHING, 640 + self.lines.len() * 96);
        packet.write_i32(signed(self.window.asked));
        packet.write_i32(signed(rules.work));
        packet.write_bool(self.is_heavy);
        // A room answers between two things, so it is in the middle of none.
        let in_the_middle_of = 0;
        let stopped_for = self.stopped_until.saturating_sub(now).max(0);
        let stopped_for = stopped_for.unsigned_abs().div_ceil(1_000);
        for shown in [
            self.waiting,
            rules.waiting,
            self.window.average,
            self.window.peak,
            in_the_middle_of,
            rules.depth,
            u32::try_from(stopped_for).unwrap_or(u32::MAX),
            rules.window,
            rules.average,
            rules.peak,
            rules.busy_percent,
            rules.busy_windows,
            rules.slow_windows,
            rules.waiting_percent,
        ] {
            packet.write_i32(signed(shown));
        }
        packet.write_i32(number(self.tallies.len()));
        for (trouble, tally) in Trouble::ALL.iter().zip(&self.tallies) {
            packet.write_string(trouble.name())?;
            packet.write_string(&tally.why)?;
            packet.write_string(&tally.about.name)?;
            packet.write_i32(tally.about.item);
        }
        packet.write_i32(number(self.lines.len()));
        for line in &self.lines {
            packet.write_string(line.trouble.name())?;
            packet.write_string(line.level.name())?;
            let at = line.at.div_euclid(1_000);
            packet.write_i32(i32::try_from(at).unwrap_or(i32::MAX));
            packet.write_string(&line.why)?;
            packet.write_string(&line.about.name)?;
            packet.write_i32(line.about.item);
        }
        Packet::seal(packet)
    }

    /// One page of what has come up, the last first, with the times by the clocks of the hotel.
    ///
    /// # Errors
    ///
    /// [`WriteError`] if it is too long to send, which it is not: no more is kept than fits, and what was looked for has been
    /// received.
    pub fn page(&self, query: &LogQuery, zone: &TimeZone) -> Result<Packet, WriteError> {
        let text = query.text.trim_matches(|letter: char| letter <= ' ');
        let wanted = text.to_lowercase();
        let is_wanted = |&(line, ref read): &(&Line, String)| {
            let is_it = |asked: i32, is: u8| asked < 0 || asked == i32::from(is);
            is_it(query.level, line.level.number())
                && is_it(query.source, line.source())
                && (wanted.is_empty() || read.to_lowercase().contains(&wanted))
        };
        let lines = self.lines.iter().map(|line| (line, line.text()));
        let found: Vec<(&Line, String)> = lines.filter(is_wanted).collect();

        let on_a_page = query.size.clamp(1, MOST_ON_A_PAGE);
        let page = query.page.max(1);
        let before = i64::from(page - 1) * i64::from(on_a_page);
        let before = usize::try_from(before).unwrap_or(usize::MAX);
        let on_a_page = usize::try_from(on_a_page).unwrap_or(1);
        let shown = found.iter().enumerate().skip(before).take(on_a_page);

        let mut packet = PacketWriter::with_capacity(PAGE, 64 + shown.len() * 96);
        packet.write_i32(number(found.len()));
        packet.write_i32(page);
        // Clients drop a page of another size than they asked for.
        packet.write_i32(query.size);
        packet.write_i32(number(shown.len()));
        for (index, (line, read)) in shown {
            write_long(&mut packet, i64::try_from(index + 1).unwrap_or(i64::MAX));
            packet.write_u8(line.level.number());
            packet.write_u8(line.source());
            packet.write_string(read)?;
            write_long(&mut packet, line.at);
            packet.write_string(&date(line.at, zone))?;
        }
        for asked in [query.level, query.source] {
            packet.write_bool(asked >= 0);
            if asked >= 0 {
                let [.., last] = asked.to_be_bytes();
                packet.write_u8(last);
            }
        }
        packet.write_bool(!text.is_empty());
        if !text.is_empty() {
            packet.write_string(text)?;
        }
        Packet::seal(packet)
    }
}

impl Line {
    /// The number of what it comes from.
    const fn source(&self) -> u8 {
        match self.trouble {
            Trouble::Written => BY_A_BOX,
            _ => BY_THE_ROOM,
        }
    }
}

/// A time, in thousandths of a second since 1970, by some clocks.
/// A time in thousandths of a second since 1970 as people read it, or nothing if that is before there were any.
pub(in crate::room::wired) fn date(at: i64, zone: &TimeZone) -> String {
    // Before that is no time there is.
    if at <= 0 {
        return String::new();
    }
    let at = Timestamp::from_millisecond(at).unwrap_or_default();
    at.to_zoned_datetime(zone.clone())
        .strftime("%d/%m/%Y %H:%M:%S")
        .to_string()
}
