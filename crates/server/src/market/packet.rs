//! What clients are told about the marketplace.

use octane_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{
    CollectibleUpshot, HISTORY, Lot, MarketCare, Offer, PrivateOffer, State, Stats, Ware,
    with_commission,
};

const CAN_SELL: Header = Header::new(54);
const CLEARED: Header = Header::new(175);
const EMERALDS: Header = Header::new(652);
const OFFERS: Header = Header::new(680);
const STATS: Header = Header::new(725);
const POSTED: Header = Header::new(1359);
const COLLECTIBLE_BOUGHT: Header = Header::new(1583);
const SETTINGS: Header = Header::new(1823);
const ALL_TAKEN_BACK: Header = Header::new(1949);
const BOUGHT: Header = Header::new(2032);
const COLLECTIBLE_STATS: Header = Header::new(2492);
const TAKEN_BACK: Header = Header::new(3264);
const COLLECTIBLE_POSTED: Header = Header::new(3524);
const OWN_OFFERS: Header = Header::new(3884);
const PRIVATELY_OFFERED: Header = Header::new(10321);
const PRIVATE_OFFERS: Header = Header::new(10323);

/// Whether somebody may put something up for sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaySell {
    /// They may.
    Yes,
    /// They may not.
    No,
    /// They have no tokens.
    WithoutTokens,
    /// They may not trade.
    TradeLocked,
}

/// What has come of putting something up for sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posted {
    /// It is for sale.
    Done,
    /// It is not.
    Failed,
    /// There is no marketplace.
    Closed,
}

/// What has come of offering something to one person alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offered {
    /// They can buy it.
    Done,
    /// Whoever wants to may not.
    Off,
    /// There is nobody of that name.
    Nobody,
    /// They are not somebody it can be offered to.
    NotToThem,
    /// It is nothing that is sold.
    NotSellable,
    /// That is no price.
    BadPrice,
    /// It went wrong.
    Failed,
}

/// What has come of buying something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bought {
    /// The client is to look again, which is also said of something that has been bought, for this much.
    LookAgain(i32),
    /// It is not to be had any more.
    SoldOut,
    /// It is not, but this offer is, for this much.
    Instead(i32, i32),
    /// It costs this much, which is more than they have.
    TooDear(i32),
}

/// What is settled about the marketplace.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn settings(care: &MarketCare) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SETTINGS);
    packet.write_bool(true);
    // How many hundredths more the buyer pays.
    packet.write_i32(1);
    packet.write_i32(care.token_price);
    packet.write_i32(care.token_batch);
    // The least and the most that can be asked, how many hours something is for sale, and over how many days prices are
    // looked at. The hotel takes a good deal more than the client lets anybody ask.
    for number in [1, 1_000_000, 48, 7] {
        packet.write_i32(number);
    }
    // What the seller pays, which is nothing.
    for number in [0, 1_000_000, i32::MAX] {
        packet.write_i32(number);
    }
    let collectibles = &care.collectibles;
    packet.write_bool(care.has_collectibles());
    packet.write_i32(collectibles.prices.0);
    packet.write_i32(collectibles.prices.1);
    packet.write_i32(collectibles.minutes);
    packet.write_i32(collectibles.most);
    packet.write_i32(collectibles.fee);
    packet.write_i32(if collectibles.half_at > 0 {
        collectibles.half_at
    } else {
        i32::MAX
    });
    Packet::seal(packet)
}

/// What has come of buying this offer.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn bought(offer: i32, what: Bought) -> Result<Packet, WriteError> {
    let (code, instead, price) = match what {
        Bought::LookAgain(price) => (1, 0, price),
        Bought::SoldOut => (2, 0, 0),
        Bought::Instead(other, price) => (3, other, price),
        Bought::TooDear(price) => (4, 0, price),
    };
    let mut packet = PacketWriter::new(BOUGHT);
    for number in [code, instead, price, offer] {
        packet.write_i32(number);
    }
    Packet::seal(packet)
}

/// What there is for sale.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn offers(offers: &[Lot]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OFFERS);
    packet.write_i32(length(offers.len()));
    for offer in offers {
        packet.write_i32(offer.offer);
        packet.write_i32(1);
        write_ware(&mut packet, &offer.ware)?;
        packet.write_i32(offer.ware.for_buyer(offer.price));
        packet.write_i32(0);
        packet.write_i32(offer.ware.for_buyer(offer.average));
        packet.write_i32(offer.count);
    }
    packet.write_i32(length(offers.len()));
    Packet::seal(packet)
}

/// What somebody has put up for sale, at this time. What was sold and is no longer there counts for what they have
/// earned, and is not on the list.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn own_offers(offers: &[&Offer], care: &MarketCare, now: i64) -> Result<Packet, WriteError> {
    let waits = |offer: &&&Offer| offer.state == State::Sold && !offer.ware.is_collectible;
    let earned = offers.iter().filter(waits).map(|offer| offer.price);
    let mut packet = PacketWriter::new(OWN_OFFERS);
    packet.write_i32(earned.fold(0, i32::saturating_add));
    let shown = || offers.iter().filter(|offer| !offer.ware.is_gone());
    packet.write_i32(length(shown().count()));
    for offer in shown() {
        packet.write_i32(offer.id);
        packet.write_i32(offer.state.number());
        write_ware(&mut packet, &offer.ware)?;
        packet.write_i32(offer.price);
        let is_open = offer.state == State::Open;
        let left = if is_open {
            offer.seconds_left(care, now)
        } else {
            0
        };
        packet.write_i32(i32::try_from(left.div_euclid(60)).unwrap_or(i32::MAX));
        packet.write_i32(0);
        if !is_open {
            let is_sold = offer.state == State::Sold && offer.sold > 0;
            let at = if is_sold {
                offer.sold
            } else {
                offer.over_at(care)
            };
            write_long(&mut packet, at.saturating_mul(1000));
        }
    }
    Packet::seal(packet)
}

/// Whether somebody may put something up for sale, and how many tokens they have.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn may_sell(answer: MaySell, tokens: i32) -> Result<Packet, WriteError> {
    let code = match answer {
        MaySell::Yes => 1,
        MaySell::No => 2,
        MaySell::WithoutTokens => 4,
        MaySell::TradeLocked => 6,
    };
    let mut packet = PacketWriter::new(CAN_SELL);
    packet.write_i32(code);
    packet.write_i32(tokens);
    Packet::seal(packet)
}

/// What has come of putting something up for sale.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn posted(what: Posted) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(POSTED);
    packet.write_i32(what.code());
    Packet::seal(packet)
}

/// The same, of a collectible.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn collectible_posted(what: Posted) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(COLLECTIBLE_POSTED);
    packet.write_i32(what.code());
    Packet::seal(packet)
}

impl Posted {
    const fn code(self) -> i32 {
        match self {
            Self::Done => 1,
            Self::Failed => 2,
            Self::Closed => 3,
        }
    }
}

/// Whether somebody has something back that they had put up for sale.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn taken_back(offer: i32, is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TAKEN_BACK);
    packet.write_i32(offer);
    packet.write_bool(is_done);
    Packet::seal(packet)
}

/// Which of everything they had put up for sale they have back.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn all_taken_back(offers: &[i32], is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ALL_TAKEN_BACK);
    packet.write_i32(length(offers.len()));
    for &offer in offers {
        packet.write_i32(offer);
    }
    packet.write_bool(is_done);
    Packet::seal(packet)
}

/// Whether what is over has been cleared away.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn cleared(is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CLEARED);
    packet.write_bool(is_done);
    Packet::seal(packet)
}

/// How something sells, which the client has asked about by these two numbers.
///
/// # Errors
///
/// None that can happen: there are only so many days.
pub fn stats(stats: &Stats, (sort, sprite): (i32, i32)) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STATS);
    packet.write_i32(with_commission(stats.average));
    packet.write_i32(stats.count);
    write_days(&mut packet, stats, with_commission);
    packet.write_i32(sort);
    packet.write_i32(sprite);
    packet.write_i32(if stats.lowest > 0 {
        with_commission(stats.lowest)
    } else {
        0
    });
    packet.write_i32(stats.suggestion());
    Packet::seal(packet)
}

/// How a collectible sells.
///
/// # Errors
///
/// None that can happen: there are only so many days.
pub fn collectible_stats(stats: &Stats) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(COLLECTIBLE_STATS);
    packet.write_i32(stats.average);
    packet.write_i32(stats.count);
    write_days(&mut packet, stats, |price| price);
    packet.write_i32(stats.lowest);
    packet.write_i32(stats.suggestion());
    Packet::seal(packet)
}

fn write_days(packet: &mut PacketWriter, stats: &Stats, shown: impl Fn(i32) -> i32) {
    packet.write_i32(HISTORY);
    packet.write_i32(length(stats.days.len()));
    for day in &stats.days {
        packet.write_i32(day.ago.saturating_neg());
        packet.write_i32(shown(day.average));
        packet.write_i32(day.sold);
    }
}

/// What has come of buying a collectible.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn collectible_bought(upshot: &CollectibleUpshot) -> Result<Packet, WriteError> {
    let (word, offer, price) = match upshot {
        CollectibleUpshot::Sold(sale) => ("SUCCESS", sale.offer, sale.price),
        CollectibleUpshot::TooPoor(offer, price) => ("NOT_ENOUGH_EMERALDS", *offer, *price),
        CollectibleUpshot::SoldOut => ("SOLD_OUT", 0, 0),
        CollectibleUpshot::Own => ("OWN_OFFER", 0, 0),
        CollectibleUpshot::Dearer(offer, price) => ("PRICE_CHANGED", *offer, *price),
        CollectibleUpshot::Off => ("DISABLED", 0, 0),
        CollectibleUpshot::Failed => ("FAILED", 0, 0),
    };
    let mut packet = PacketWriter::new(COLLECTIBLE_BOUGHT);
    packet.write_string(word)?;
    // The client reads the offer in eight bytes.
    packet.write_i32(0);
    packet.write_i32(offer);
    packet.write_i32(price);
    Packet::seal(packet)
}

/// How many emeralds somebody has.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn emeralds(amount: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EMERALDS);
    packet.write_i32(amount);
    Packet::seal(packet)
}

/// What has come of offering something to one person alone.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn privately_offered(what: Offered) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PRIVATELY_OFFERED);
    packet.write_i32(match what {
        Offered::Done => 0,
        Offered::Off => 1,
        Offered::Nobody => 2,
        Offered::NotToThem => 3,
        Offered::NotSellable => 4,
        Offered::BadPrice => 5,
        Offered::Failed => 6,
    });
    Packet::seal(packet)
}

/// What is offered to somebody alone.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn private_offers(offers: &[PrivateOffer]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PRIVATE_OFFERS);
    packet.write_i32(length(offers.len()));
    for offer in offers {
        packet.write_i32(offer.id);
        packet.write_i32(offer.price);
        packet.write_i32(place(offer.is_on_wall));
        packet.write_i32(offer.sprite);
        packet.write_string(&offer.seller)?;
        packet.write_i32(offer.minutes);
    }
    Packet::seal(packet)
}

/// Where something goes, as the client has it.
const fn place(is_on_wall: bool) -> i32 {
    if is_on_wall { 2 } else { 1 }
}

fn write_ware(packet: &mut PacketWriter, ware: &Ware) -> Result<(), WriteError> {
    if ware.is_collectible {
        packet.write_i32(5);
        packet.write_string(&ware.name)?;
        packet.write_i32(ware.sprite);
        packet.write_i32(place(ware.is_on_wall));
        return Ok(());
    }
    let limited = ware.limited.filter(|limited| limited.of > 0);
    if let Some(limited) = limited {
        packet.write_i32(3);
        packet.write_i32(ware.sprite);
        packet.write_i32(limited.number);
        packet.write_i32(limited.of);
        return Ok(());
    }
    packet.write_i32(place(ware.is_on_wall));
    packet.write_i32(ware.sprite);
    if ware.is_on_wall {
        return packet.write_string(&ware.poster);
    }
    packet.write_i32(0);
    packet.write_string("")
}

/// Something in eight bytes, as the client reads it.
fn write_long(packet: &mut PacketWriter, value: i64) {
    let high = i32::try_from(value.wrapping_shr(32)).unwrap_or(0);
    let low = u32::try_from(value & i64::from(u32::MAX)).unwrap_or(0);
    packet.write_i32(high);
    packet.write_i32(low.cast_signed());
}

fn length(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
