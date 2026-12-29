//! What somebody who changes the shop is told.

use jiff::Timestamp;
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Answer, Document, Fault, Group, OfferRecord, PageRecord, Saved};

const TOLD: Header = Header::new(10059);
const OFFER: Header = Header::new(10062);
const PAGE: Header = Header::new(10063);
const SESSION: Header = Header::new(10067);
const HISTORY: Header = Header::new(10071);
const UNDONE: Header = Header::new(10072);
const JUDGED: Header = Header::new(10073);
const DOCUMENT: Header = Header::new(10078);

/// The number of what a client that counts for itself is told in.
const EDITION: i32 = 1;

/// The most bytes in an answer. All pages of a shop, or all it is written down as, can be much, and the emulator
/// knows no end to it.
const LONGEST: usize = 16 * 1024 * 1024;

/// The number of the only shop there is.
const SHOP: i32 = 1;

/// A time as the emulator writes it: with thousandths of a second only when there are any.
#[must_use]
pub fn moment(at: i64) -> String {
    let time = Timestamp::from_millisecond(at).unwrap_or_default();
    let form = if at.rem_euclid(1000) == 0 {
        "%Y-%m-%dT%H:%M:%SZ"
    } else {
        "%Y-%m-%dT%H:%M:%S.%3fZ"
    };
    time.strftime(form).to_string()
}

fn count(many: usize) -> i32 {
    i32::try_from(many).unwrap_or(i32::MAX)
}

fn whole(number: i64) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

/// What somebody hears, unless that is nothing.
///
/// # Errors
///
/// [`WriteError`] when something is longer than fits in a packet.
pub fn answer(answer: &Answer) -> Result<Option<Packet>, WriteError> {
    let packet = match answer {
        Answer::Nothing => return Ok(None),
        Answer::Told(is_done, message, saved) => told(*is_done, message, saved.as_deref()),
        Answer::Page(page) => what_page(page),
        Answer::Offer(offer, sold) => what_offer(offer, *sold),
        Answer::Session {
            revision,
            at,
            faults,
            pages,
        } => session(*revision, *at, *faults, pages),
        Answer::History {
            revision,
            total,
            groups,
        } => history(*revision, *total, groups),
        Answer::Judged {
            operation,
            revision,
            faults,
        } => judged(operation, *revision, faults),
        Answer::Undone {
            operation,
            revision,
            entities,
        } => {
            let mut packet = PacketWriter::new(UNDONE);
            begin(
                &mut packet,
                operation,
                true,
                "CHANGE_UNDONE",
                "Change undone",
            )?;
            packet.write_i32(whole(*revision));
            packet.write_i32(count(entities.len()));
            for (sort, number) in entities {
                packet.write_string(sort.name())?;
                packet.write_i32(*number);
            }
            Packet::seal(packet)
        }
        Answer::Document(of) => document(of),
    };
    packet.map(Some)
}

fn begin(
    packet: &mut PacketWriter,
    operation: &str,
    is_good: bool,
    code: &str,
    message: &str,
) -> Result<(), WriteError> {
    packet.write_string(operation)?;
    packet.write_bool(is_good);
    packet.write_string(code)?;
    packet.write_string(message)
}

fn told(is_done: bool, message: &str, saved: Option<&Saved>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TOLD);
    packet.write_bool(is_done);
    packet.write_string(message)?;
    if let Some(saved) = saved {
        packet.write_i32(EDITION);
        packet.write_string(&saved.operation)?;
        packet.write_string(saved.action)?;
        packet.write_string(saved.code)?;
        packet.write_i32(saved.draft);
        packet.write_i32(whole(saved.revision));
        packet.write_string(saved.sort.name())?;
        packet.write_string(saved.side)?;
        packet.write_i32(saved.number);
        packet.write_string(&saved.entity)?;
        packet.write_string(&saved.history)?;
        packet.write_string(&saved.errors)?;
        // How long it took, which is never told.
        packet.write_i32(0);
    }
    Packet::seal(packet)
}

fn write_text(packet: &mut PacketWriter, text: Option<&String>) -> Result<(), WriteError> {
    packet.write_string(text.map(String::as_str).unwrap_or_default())
}

fn what_page(page: &PageRecord) -> Result<Packet, WriteError> {
    let draft = &page.draft;
    let mut packet = PacketWriter::new(PAGE);
    packet.write_i32(page.id);
    write_text(&mut packet, draft.caption.as_ref())?;
    write_text(&mut packet, draft.name.as_ref())?;
    packet.write_i32(draft.parent);
    write_text(&mut packet, draft.mode.as_ref())?;
    write_text(&mut packet, draft.layout.as_ref())?;
    packet.write_i32(draft.icon_color);
    packet.write_i32(draft.icon);
    packet.write_i32(draft.min_rank);
    packet.write_i32(draft.position);
    packet.write_bool(draft.is_visible);
    packet.write_bool(draft.is_enabled);
    packet.write_bool(draft.is_for_the_club);
    packet.write_bool(draft.is_for_vips);
    for text in [
        &draft.headline,
        &draft.teaser,
        &draft.special,
        &draft.first_text,
        &draft.second_text,
        &draft.details,
        &draft.teaser_text,
    ] {
        write_text(&mut packet, text.as_ref())?;
    }
    packet.write_i32(draft.room);
    write_text(&mut packet, draft.includes.as_ref())?;
    Packet::seal(packet)
}

fn what_offer(offer: &OfferRecord, sold: i32) -> Result<Packet, WriteError> {
    let draft = &offer.draft;
    let mut packet = PacketWriter::new(OFFER);
    packet.write_i32(offer.id);
    packet.write_i32(draft.page);
    write_text(&mut packet, draft.contents.as_ref())?;
    write_text(&mut packet, draft.name.as_ref())?;
    packet.write_i32(draft.credits);
    packet.write_i32(draft.points);
    packet.write_i32(draft.currency);
    packet.write_i32(draft.amount);
    packet.write_bool(draft.is_for_the_club);
    write_text(&mut packet, draft.details.as_ref())?;
    packet.write_bool(draft.is_cheaper_by_the_dozen);
    packet.write_i32(draft.finds);
    packet.write_i32(draft.edition);
    packet.write_i32(sold);
    packet.write_i32(draft.position);
    packet.write_i32(draft.song);
    packet.write_string(offer.side.name())?;
    Packet::seal(packet)
}

fn write_pieces(packet: &mut PacketWriter, pieces: &[String]) -> Result<(), WriteError> {
    packet.write_i32(count(pieces.len()));
    pieces
        .iter()
        .try_for_each(|piece| packet.write_string(piece))
}

fn session(revision: i64, at: i64, faults: usize, pages: &[String]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SESSION);
    packet.write_i32(SHOP);
    packet.write_i32(SHOP);
    packet.write_i32(whole(revision));
    packet.write_string(&moment(at))?;
    packet.write_string(&moment(at))?;
    // What waits to be published, and who else is there, neither of which there is any more.
    packet.write_i32(0);
    packet.write_i32(0);
    packet.write_bool(true);
    packet.write_i32(count(faults));
    // What was published before.
    packet.write_i32(0);
    packet.write_string("GZIP_BASE64_JSON")?;
    write_pieces(&mut packet, pages)?;
    Packet::seal_long(packet, LONGEST)
}

fn history(revision: i64, total: i32, groups: &[Group]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(HISTORY);
    packet.write_i32(SHOP);
    packet.write_i32(whole(revision));
    packet.write_i32(total);
    packet.write_i32(count(groups.len()));
    for group in groups {
        packet.write_i32(whole(group.id));
        packet.write_i32(whole(group.revision));
        packet.write_i32(group.actor);
        packet.write_string(&group.name)?;
        packet.write_string(&group.summary)?;
        packet.write_string(group.source.name())?;
        packet.write_string(&moment(group.at))?;
        packet.write_i32(count(group.changes.len()));
        for change in &group.changes {
            packet.write_string(change.sort.name())?;
            packet.write_i32(change.number);
            packet.write_string(change.deed.name())?;
        }
    }
    Packet::seal_long(packet, LONGEST)
}

fn judged(operation: &str, revision: i64, faults: &[Fault]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(JUDGED);
    let message = format!("{} live catalog issues found", faults.len());
    let (code, message) = if faults.is_empty() {
        ("VALID", "Live catalog is valid")
    } else {
        ("VALIDATION_FAILED", message.as_str())
    };
    begin(&mut packet, operation, faults.is_empty(), code, message)?;
    packet.write_i32(whole(revision));
    packet.write_bool(true);
    packet.write_i32(count(faults.len()));
    for fault in faults {
        packet.write_string(fault.code)?;
        packet.write_string(fault.sort.name())?;
        packet.write_i32(fault.number);
        packet.write_string(fault.field)?;
        packet.write_string(&fault.message)?;
    }
    Packet::seal_long(packet, LONGEST)
}

fn document(of: &Document) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DOCUMENT);
    begin(&mut packet, &of.operation, true, of.code, of.message)?;
    packet.write_i32(whole(of.revision));
    packet.write_string(&of.format)?;
    packet.write_string("GZIP_BASE64_UTF8")?;
    write_pieces(&mut packet, &of.pieces)?;
    packet.write_string(&of.fingerprint)?;
    packet.write_i32(count(of.count));
    packet.write_i32(count(of.changes.len()));
    for (change, fields) in &of.changes {
        packet.write_string(change.sort.name())?;
        packet.write_string(change.side.name())?;
        packet.write_i32(change.number);
        packet.write_string(change.deed.name())?;
        write_pieces(&mut packet, fields)?;
    }
    Packet::seal_long(packet, LONGEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousandths_are_only_told_when_there_are_any() {
        assert_eq!(moment(0), "1970-01-01T00:00:00Z");
        assert_eq!(moment(1_700_000_000_050), "2023-11-14T22:13:20.050Z");
    }
}
