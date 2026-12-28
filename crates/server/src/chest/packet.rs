//! What a client is told of putting something in a chest, of what becomes of one somebody owns, and of what was done with
//! those of a room.

use polaris_game::ItemId;
use polaris_game::furniture::chest::{Refusal, write_dealt, write_terms};
use polaris_game::furniture::wired::contract::{Layout, Proposal, Repeats};
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Notice;
use super::counter::{Aim, Counter, Mistake, TIME};
use super::ledger::{Details, Goods, Overview, Summary};
use crate::date::DateFormat;
use crate::furniture::Catalogue;
use crate::furniture::packet::write_offered;

const LOG: Header = Header::new(9328);
const DETAILS: Header = Header::new(9330);
const OPENED: Header = Header::new(9331);
const COUNTER: Header = Header::new(9332);
const CLOSED: Header = Header::new(9333);
const DONE: Header = Header::new(9334);
const NOTICE: Header = Header::new(9336);
const MISTAKE: Header = Header::new(9347);

/// What can go on a counter, by the client's numbers.
const COINS_ONLY: i32 = 0;
const FURNITURE_ONLY: i32 = 1;
const ANYTHING: i32 = 2;
const WHAT_IT_SAYS: i32 = 4;

/// Somebody may put something in a chest. This says as well whether they were about to put something in another.
///
/// # Errors
///
/// Never.
pub fn opened(counter: &Counter, replaces_another: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OPENED);
    let (is_deal, seconds) = match &counter.aim {
        Aim::Fill(..) => {
            packet.write_i32(if counter.is_for_coins() {
                COINS_ONLY
            } else {
                FURNITURE_ONLY
            });
            // What they get for it, and how that is laid out.
            packet.write_string("")?;
            packet.write_string(Layout::Generic.name())?;
            (false, i32::try_from(TIME.as_secs()).unwrap_or(i32::MAX))
        }
        Aim::Deal(_, proposal) => {
            write_proposal(&mut packet, proposal)?;
            let seconds = proposal.seconds.unwrap_or_default();
            (true, i32::try_from(seconds).unwrap_or(i32::MAX))
        }
    };
    // Whether they are shown at once what it is that they have to give.
    packet.write_bool(is_deal);
    packet.write_bool(replaces_another);
    packet.write_i32(seconds);
    Packet::seal(packet)
}

fn write_proposal(packet: &mut PacketWriter, proposal: &Proposal) -> Result<(), WriteError> {
    let bargain = proposal.bargain.as_ref();
    packet.write_i32(bargain.map_or(ANYTHING, |_| WHAT_IT_SAYS));
    packet.write_string(&proposal.text)?;
    packet.write_string(proposal.layout.name())?;
    let Some(bargain) = bargain else {
        return Ok(());
    };
    packet.write_bool(!bargain.prices.is_empty());
    if !bargain.prices.is_empty() {
        packet.write_i32(length(bargain.prices.len()));
        for price in &bargain.prices {
            write_terms(packet, price)?;
        }
    }
    packet.write_bool(!bargain.returns.is_empty());
    if !bargain.returns.is_empty() {
        write_terms(packet, &bargain.returns)?;
    }
    let repeats = proposal.times.repeats();
    packet.write_i32(repeats.number());
    if repeats != Repeats::Once {
        packet.write_i32(proposal.times.most());
    }
    Ok(())
}

/// What they have put on the counter, and what they get for it. What is not in the catalogue any more is left out.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn counter(counter: &Counter, catalogue: &Catalogue) -> Result<Packet, WriteError> {
    let offers = counter.offers.iter().filter_map(|offer| {
        let article = catalogue.article(offer.item.definition.id)?;
        Some((&offer.item, article))
    });
    let offers: Vec<_> = offers.collect();
    let count = length(offers.len());
    let mut packet = PacketWriter::new(COUNTER);
    packet.write_i32(counter.user);
    packet.write_i32(count);
    for (item, article) in &offers {
        write_offered(&mut packet, item, article)?;
    }
    packet.write_i32(count);
    packet.write_i32(counter.coins());
    // The other side are the chests, which are nobody.
    packet.write_i32(0);
    let due = counter.due();
    let shown = counter
        .deal()
        .map(|(_, proposal)| due.preview(&proposal.chests))
        .unwrap_or_default();
    let many = length(shown.len());
    packet.write_i32(many);
    for stowed in &shown {
        write_dealt(&mut packet, stowed)?;
    }
    packet.write_i32(many);
    packet.write_i32(due.coins());
    let is_enough = counter.is_enough() && counter.is_covered();
    packet.write_bool(is_enough);
    packet.write_i32(counter.times_shown(is_enough));
    Packet::seal(packet)
}

/// Something that they wanted to put on it is not there.
///
/// # Errors
///
/// Never.
pub fn mistake(what: Mistake) -> Result<Packet, WriteError> {
    number(MISTAKE, what.number())
}

/// Nothing goes into the chest after all.
///
/// # Errors
///
/// Never.
pub fn closed(why: Refusal) -> Result<Packet, WriteError> {
    number(CLOSED, why.number())
}

/// It is in there.
///
/// # Errors
///
/// Never.
pub fn done() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(DONE, 0))
}

fn number(header: Header, number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(header, 4);
    packet.write_i32(number);
    Packet::seal(packet)
}

/// Something has become of a chest that somebody owns.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn notice(notice: &Notice) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOTICE);
    packet.write_i32(notice.chest.get());
    packet.write_i32(notice.reason);
    packet.write_string(&notice.name)?;
    packet.write_string(&notice.by)?;
    packet.write_i32(notice.amount);
    packet.write_i32(notice.room);
    Packet::seal(packet)
}

/// A page of what was done with one chest, or, if this is zero, with all of a room.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn log(
    room: i32,
    chest: ItemId,
    page: &Overview,
    timezone: &str,
) -> Result<Packet, WriteError> {
    let is_about_one = chest.get() > 0;
    let mut packet = PacketWriter::new(LOG);
    packet.write_i32(i32::from(!is_about_one));
    packet.write_i32(if is_about_one { chest.get() } else { room });
    packet.write_i32(page.total);
    packet.write_i32(page.number);
    packet.write_i32(page.size);
    packet.write_i32(length(page.deeds.len()));
    for deed in &page.deeds {
        write_summary(&mut packet, deed, timezone)?;
    }
    Packet::seal(packet)
}

/// Everything about one of those things.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet.
pub fn details(details: &Details, timezone: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DETAILS);
    write_summary(&mut packet, &details.summary, timezone)?;
    packet.write_i32(length(details.chests.len()));
    for chest in &details.chests {
        packet.write_i32(chest.get());
    }
    for goods in [&details.out, &details.into] {
        write_goods(&mut packet, goods)?;
    }
    packet.write_bool(details.is_cut);
    Packet::seal(packet)
}

fn write_summary(
    packet: &mut PacketWriter,
    deed: &Summary,
    timezone: &str,
) -> Result<(), WriteError> {
    for number in [deed.id, deed.room, deed.method] {
        packet.write_i32(number);
    }
    packet.write_string(&deed.about)?;
    packet.write_i32(deed.user);
    packet.write_string(&deed.name)?;
    packet.write_i32(i32::try_from(deed.at).unwrap_or(i32::MAX));
    packet.write_string(&readable(deed.at, timezone))?;
    packet.write_i32(deed.chests);
    for (out, into) in [deed.furniture, deed.coins] {
        packet.write_i32(out);
        packet.write_i32(into);
    }
    Ok(())
}

fn write_goods(packet: &mut PacketWriter, goods: &[Goods]) -> Result<(), WriteError> {
    packet.write_i32(length(goods.len()));
    for goods in goods {
        packet.write_bool(goods.is_wall);
        packet.write_i32(goods.sprite);
        packet.write_string(&goods.poster)?;
        packet.write_i32(goods.count);
    }
    Ok(())
}

/// When that was, by the clocks of the hotel.
fn readable(at: i64, timezone: &str) -> String {
    DateFormat::new("yyyy-MM-dd HH:mm:ss").write(at, timezone)
}

/// A count as the wire has it. One too large for it is a packet too large to send in any case.
fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
