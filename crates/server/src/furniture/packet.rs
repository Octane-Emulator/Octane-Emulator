//! What a client is told about the furniture somebody has.

use octane_game::furniture::{Gift, Mount, packet as furniture};
use octane_game::{Item, ItemId};
use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Article, Catalogue, Category};
use crate::purse::Currency;

const MYSTERY_COLOURS: Header = Header::new(2833);
const MYSTERY_PRIZE: Header = Header::new(3712);
const UNWRAPPED: Header = Header::new(56);
const ITEM_CHANGED: Header = Header::new(104);
const ITEM_REMOVED: Header = Header::new(159);
const ITEMS: Header = Header::new(994);
const NEW_THINGS: Header = Header::new(2103);
const OUT_OF_DATE: Header = Header::new(3151);

/// How many items one packet holds.
const ITEMS_PER_PACKET: usize = 1000;

/// The most bytes in one packet of them. A thousand pieces that all have much written on them are more than other packets
/// may hold, and without theirs somebody would seem to have nothing at all.
const LONGEST_PART: usize = 8 * 1024 * 1024;

/// The number of a kind of new thing, of which furniture is the first.
pub const FURNITURE: i32 = 1;
/// The client's number for pets among what is new.
pub const PET: i32 = 3;
/// The client's number for badges among what is new.
pub const BADGE: i32 = 4;
/// The client's number for bots among what is new.
pub const BOT: i32 = 5;

/// Everything somebody has. Copies of what is not in the catalogue are left out.
///
/// # Errors
///
/// [`WriteError`] when a copy's state is too long to send.
pub fn inventory(items: &[&Item], catalogue: &Catalogue) -> Result<Vec<Packet>, WriteError> {
    let items: Vec<(&Item, &Article)> = items
        .iter()
        .filter_map(|item| Some((*item, catalogue.article(item.definition.id)?)))
        .collect();
    if items.is_empty() {
        let mut packet = PacketWriter::new(ITEMS);
        packet.write_i32(1);
        packet.write_i32(-1);
        packet.write_i32(0);
        return Ok(vec![Packet::seal(packet)?]);
    }

    let parts = items.chunks(ITEMS_PER_PACKET);
    let count = length(parts.len());
    (0..)
        .zip(parts)
        .map(|(number, part)| {
            let mut packet = PacketWriter::new(ITEMS);
            packet.write_i32(count);
            packet.write_i32(number);
            packet.write_i32(length(part.len()));
            for (item, article) in part {
                // Whether it is rented is asked of a list in vain: the answer is always yes, and the
                // client goes by the time that is left.
                write_item(&mut packet, item, article, true)?;
            }
            Packet::seal_long(packet, LONGEST_PART)
        })
        .collect()
}

/// Something somebody has is not as it was, or is new.
///
/// # Errors
///
/// [`WriteError`] when its state is too long to send.
pub fn item_changed(item: &Item, article: &Article) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ITEM_CHANGED);
    write_item(&mut packet, item, article, item.rented_for >= 0)?;
    // How much of its use is left, in percent.
    packet.write_i32(100);
    Packet::seal(packet)
}

/// Something somebody had is gone, by the number their client knows it by.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn item_removed(shown_id: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ITEM_REMOVED);
    packet.write_i32(shown_id);
    Packet::seal(packet)
}

/// Somebody has opened a gift, and this was in it; or a box of the recycler on which this is written.
///
/// # Errors
///
/// [`WriteError`] when it is called more than fits in a packet.
pub fn unwrapped(item: &Item, recycled: Option<&str>) -> Result<Packet, WriteError> {
    let definition = &item.definition;
    let mount = match definition.mount {
        Mount::Floor => "s",
        Mount::Wall => "i",
    };
    let mut packet = PacketWriter::new(UNWRAPPED);
    packet.write_string(mount)?;
    packet.write_i32(definition.sprite);
    packet.write_string(&definition.name)?;
    packet.write_i32(item.id.get());
    packet.write_string(mount)?;
    // Whether it comes from the recycler.
    packet.write_bool(recycled.is_some());
    packet.write_string(recycled.unwrap_or(""))?;
    Packet::seal(packet)
}

/// Somebody has opened a gift with nothing but money in it.
///
/// # Errors
///
/// Never.
pub fn money_unwrapped(currency: Currency, amount: i32) -> Result<Packet, WriteError> {
    let name = if currency == Currency::CREDITS {
        "Credits".to_owned()
    } else if currency == Currency::DUCKETS {
        "Duckets".to_owned()
    } else {
        format!("ActivityPoints_{}", currency.get())
    };
    let mut packet = PacketWriter::new(UNWRAPPED);
    packet.write_string("c")?;
    packet.write_i32(currency.get());
    packet.write_string(&name)?;
    packet.write_i32(0);
    packet.write_string("")?;
    packet.write_bool(false);
    packet.write_string("")?;
    packet.write_i32(amount);
    Packet::seal(packet)
}

/// Somebody has something new, which the client points out.
///
/// # Errors
///
/// [`WriteError`] when it is more than fits in a packet, which is more than fits in a room.
pub fn items_are_new(items: impl ExactSizeIterator<Item = ItemId>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NEW_THINGS);
    packet.write_i32(1);
    packet.write_i32(FURNITURE);
    packet.write_i32(length(items.len()));
    for id in items {
        packet.write_i32(id.get());
    }
    Packet::seal(packet)
}

/// Somebody has new things of several kinds, each by the client's number for it.
///
/// # Errors
///
/// [`WriteError`] when they are more than fit in a packet.
pub fn things_are_new(things: &[(i32, Vec<i32>)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NEW_THINGS);
    packet.write_i32(length(things.len()));
    for (kind, ids) in things {
        packet.write_i32(*kind);
        packet.write_i32(length(ids.len()));
        for &id in ids {
            packet.write_i32(id);
        }
    }
    Packet::seal(packet)
}

/// What the client knows of somebody's furniture is out of date. It asks again when it needs to know.
///
/// # Errors
///
/// None that can happen: the packet has no body.
pub fn out_of_date() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(OUT_OF_DATE, 0))
}

fn write_item(
    packet: &mut PacketWriter,
    item: &Item,
    article: &Article,
    is_rented: bool,
) -> Result<(), WriteError> {
    let definition = &item.definition;
    packet.write_i32(item.shown_id());
    packet.write_string(match definition.mount {
        Mount::Floor => "S",
        Mount::Wall => "I",
    })?;
    packet.write_i32(item.id.get());
    packet.write_i32(definition.sprite);
    packet.write_i32(article.category.number());
    write_state(packet, item, article.category)?;

    packet.write_bool(article.is_recyclable && article.is_tradable);
    packet.write_bool(article.is_tradable);
    packet.write_bool(article.is_stackable && item.limited.is_none());
    packet.write_bool(article.goes_to_market());

    packet.write_i32(item.rented_for);
    packet.write_bool(is_rented);
    // The room it is in, which is none.
    packet.write_i32(-1);
    if definition.mount == Mount::Floor {
        packet.write_string("")?;
        packet.write_i32(extra(item, article));
    }
    Ok(())
}

/// Something that is offered in a trade.
pub(crate) fn write_offered(
    packet: &mut PacketWriter,
    item: &Item,
    article: &Article,
) -> Result<(), WriteError> {
    let is_on_floor = item.definition.mount == Mount::Floor;
    packet.write_i32(item.id.get());
    packet.write_string(if is_on_floor { "S" } else { "I" })?;
    packet.write_i32(item.id.get());
    packet.write_i32(item.definition.sprite);
    packet.write_i32(article.category.number());
    packet.write_bool(article.is_stackable && item.limited.is_none());
    write_state(packet, item, article.category)?;
    // When it was made: day, month and year.
    for _ in 0..3 {
        packet.write_i32(0);
    }
    if is_on_floor {
        packet.write_i32(extra(item, article));
    }
    Ok(())
}

/// What there is to know about something for the floor besides its state.
fn extra(item: &Item, article: &Article) -> i32 {
    match article.category {
        Category::Song => song(&item.state),
        Category::Present => Gift::read(&item.state).look(),
        _ => 1,
    }
}

/// The state of a piece, which an inventory shows of some that a room does not.
fn write_state(
    packet: &mut PacketWriter,
    item: &Item,
    category: Category,
) -> Result<(), WriteError> {
    let text = match category {
        Category::Wallpaper
        | Category::FloorPaper
        | Category::Landscape
        | Category::Poster
        | Category::Song => item.state.as_str(),
        // How many notes there are on it.
        Category::Note => "1",
        _ => return furniture::state(packet, item),
    };
    packet.write_i32(0);
    packet.write_string(text)
}

/// The number of the song on a disc, which is the last line of what is written on it.
fn song(state: &str) -> i32 {
    state
        .rsplit('\n')
        .next()
        .and_then(|line| line.trim().parse().ok())
        .unwrap_or(0)
}

/// A count as the wire has it. One too large for it is a packet too large to send in any case.
fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// The colours of the box and the key that a client shows somebody to look for.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn mystery_colours(colours: [Option<&str>; 2]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MYSTERY_COLOURS);
    for colour in colours {
        packet.write_string(colour.unwrap_or_default())?;
    }
    Packet::seal(packet)
}

/// What was in a box that two people have opened: whether it hangs on a wall, and the client's number for it. Zero is
/// nothing.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn mystery_prize(hangs: bool, sprite: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MYSTERY_PRIZE);
    packet.write_string(if hangs { "i" } else { "s" })?;
    packet.write_i32(sprite);
    Packet::seal(packet)
}
