//! What a client asks about the marketplace.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::market::{DEAREST, Order, Search, Source};

const CLEAR: Header = Header::new(2058);
const OWN_OFFERS: Header = Header::new(2105);
const TAKE_ALL_BACK: Header = Header::new(1228);
const SELL_MANY: Header = Header::new(1551);
const BUY: Header = Header::new(1603);
const BUY_TOKENS: Header = Header::new(1866);
const SELL_COLLECTIBLE: Header = Header::new(2346);
const SEARCH: Header = Header::new(2407);
const SETTINGS: Header = Header::new(2597);
const COLLECT: Header = Header::new(2650);
const COLLECTIBLE_STATS: Header = Header::new(2706);
const STATS: Header = Header::new(3288);
const SELL: Header = Header::new(3447);
const TAKE_BACK: Header = Header::new(434);
const MAY_SELL: Header = Header::new(848);
const BUY_COLLECTIBLE: Header = Header::new(9425);
const OFFER_PRIVATELY: Header = Header::new(10320);
const PRIVATE_OFFERS: Header = Header::new(10322);

/// How much somebody can look for, in the units a client counts in.
const LONGEST_SEARCH: usize = 40;
/// How long what sets a poster apart can be.
const LONGEST_POSTER: usize = 32;
/// How long the name of a collectible can be.
const LONGEST_NAME: usize = 128;
/// How many things somebody can put up for sale at once.
const MOST_AT_ONCE: i32 = 500;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let milliseconds = match header {
        TAKE_BACK | SEARCH | MAY_SELL | SELL | SELL_MANY | SELL_COLLECTIBLE | BUY_COLLECTIBLE
        | COLLECTIBLE_STATS | OFFER_PRIVATELY => 500,
        BUY | BUY_TOKENS | PRIVATE_OFFERS => 1000,
        COLLECT | TAKE_ALL_BACK | CLEAR => 2000,
        _ => return None,
    };
    Some(Duration::from_millis(milliseconds))
}

/// What counts as the same thing for that: everything that changes what is for sale.
pub(super) const fn counted_as(header: Header) -> Header {
    match header {
        TAKE_BACK | SELL | SELL_MANY | SELL_COLLECTIBLE | BUY_COLLECTIBLE | OFFER_PRIVATELY
        | BUY | BUY_TOKENS | TAKE_ALL_BACK | CLEAR => BUY,
        _ => header,
    }
}

/// Something a client asks about the marketplace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketRequest {
    /// It wants to know what is settled about it.
    Settings,
    /// It wants to see what somebody has put up for sale themselves.
    OwnOffers,
    /// Somebody looks for something.
    Search(Search),
    /// It wants to know how furniture sells, by what sort it is and what it looks like, and which poster it is.
    Stats(i32, i32, String),
    /// It wants to know how a collectible sells.
    CollectibleStats(String),
    /// It wants to know whether somebody may put something up for sale.
    MaySell,
    /// Somebody puts something up for sale at this price.
    Sell(i32, i32),
    /// Somebody puts all of this up for sale, each at this price.
    SellMany(i32, Vec<i32>),
    /// Somebody puts a collectible up for sale: what it is, where it goes, and at which price.
    SellCollectible {
        /// Its number.
        item: i32,
        /// Whether it hangs on a wall. `None` is nowhere there is.
        is_on_wall: Option<bool>,
        /// What they ask for it.
        price: i32,
    },
    /// Somebody offers something to one person alone.
    OfferPrivately {
        /// Its number.
        item: i32,
        /// What they ask for it.
        price: i32,
        /// Whom.
        name: String,
    },
    /// It wants to see what is offered to somebody alone.
    PrivateOffers,
    /// Somebody buys what this offer is.
    Buy(i32),
    /// Somebody buys the cheapest collectible of this name, and expects to pay this.
    BuyCollectible(String, i32),
    /// Somebody buys tokens.
    BuyTokens,
    /// Somebody takes something back.
    TakeBack(i32),
    /// Somebody takes everything back.
    TakeAllBack,
    /// Somebody wants what they have sold, or what nobody bought, off their list.
    Clear(i32),
    /// Somebody wants to be paid.
    Collect,
    /// It asks for something that cannot be, and hears nothing.
    Nothing,
}

/// A bound of a price. Less than one that nobody asks for is one nobody asks for.
fn bound(price: i32) -> i32 {
    if price == -1 {
        -1
    } else {
        price.clamp(0, DEAREST)
    }
}

fn search(body: &mut PacketReader<'_>) -> Result<Search, ReadError> {
    let least = bound(body.read_i32()?);
    let mut most = bound(body.read_i32()?);
    if least > 0 && most > 0 {
        most = most.max(least);
    }
    let text = body.read_string()?;
    // What Java calls white space is everything up to a space.
    let text = text.trim_matches(|sign| sign <= ' ');
    let units: Vec<u16> = text.encode_utf16().take(LONGEST_SEARCH).collect();
    let text = String::from_utf16_lossy(&units);
    let order = match body.read_i32()? {
        2 => Order::Cheapest,
        3 => Order::MostSold,
        4 => Order::LeastSold,
        5 => Order::MostOffered,
        6 => Order::FewestOffered,
        _ => Order::Dearest,
    };
    let combines = !body.is_empty() && body.read_bool()?;
    // A client that knows nothing of collectibles does not say.
    let source = if body.remaining() < 4 {
        Source::Furniture
    } else {
        match body.read_i32()? {
            1 => Source::Collectibles,
            2 => Source::Furniture,
            _ => Source::All,
        }
    };
    Ok(Search {
        least,
        most,
        text,
        order,
        combines,
        source,
    })
}

/// Whether something of this sort hangs on a wall, if there is such a sort.
const fn is_on_wall(sort: i32) -> Option<bool> {
    match sort {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

impl MarketRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            SETTINGS => Self::Settings,
            OWN_OFFERS => Self::OwnOffers,
            SEARCH => Self::Search(search(body)?),
            STATS => {
                let (sort, sprite) = (body.read_i32()?, body.read_i32()?);
                if sprite <= 0 {
                    return Ok(Some(Self::Nothing));
                }
                let mut poster = String::new();
                if !body.is_empty() {
                    poster = body.read_string()?.into_owned();
                }
                if units(&poster) > LONGEST_POSTER {
                    poster.clear();
                }
                Self::Stats(sort, sprite, poster)
            }
            COLLECTIBLE_STATS => {
                let name = body.read_string()?.into_owned();
                if units(&name) > LONGEST_NAME {
                    return Ok(Some(Self::Nothing));
                }
                Self::CollectibleStats(name)
            }
            MAY_SELL => Self::MaySell,
            SELL => {
                let (price, sort) = (body.read_i32()?, body.read_i32()?);
                let item = body.read_i32()?.checked_abs().unwrap_or(0);
                // With nothing to sell it still hears that there is no marketplace.
                Self::Sell(price, is_on_wall(sort).map_or(0, |_| item))
            }
            SELL_MANY => {
                let (price, sort, count) = (body.read_i32()?, body.read_i32()?, body.read_i32()?);
                if !(1..=MOST_AT_ONCE).contains(&count) {
                    return Ok(Some(Self::Nothing));
                }
                let mut items = Vec::new();
                for _ in 0..count {
                    let item = body.read_i32()?;
                    if !items.contains(&item) {
                        items.push(item);
                    }
                }
                if is_on_wall(sort).is_none() {
                    items.clear();
                }
                Self::SellMany(price, items)
            }
            SELL_COLLECTIBLE => {
                let sort = body.read_i32()?;
                let (item, price) = (body.read_i32()?, body.read_i32()?);
                if item <= 0 {
                    return Ok(Some(Self::Nothing));
                }
                Self::SellCollectible {
                    item,
                    is_on_wall: is_on_wall(sort),
                    price,
                }
            }
            OFFER_PRIVATELY => Self::OfferPrivately {
                item: body.read_i32()?,
                price: body.read_i32()?,
                name: body.read_string()?.into_owned(),
            },
            PRIVATE_OFFERS => Self::PrivateOffers,
            BUY => Self::Buy(body.read_i32()?),
            BUY_COLLECTIBLE => {
                let name = body.read_string()?.into_owned();
                let price = body.read_i32()?;
                if !(1..=LONGEST_NAME).contains(&units(&name)) {
                    return Ok(Some(Self::Nothing));
                }
                Self::BuyCollectible(name, price)
            }
            BUY_TOKENS => Self::BuyTokens,
            TAKE_BACK => Self::TakeBack(body.read_i32()?),
            TAKE_ALL_BACK => Self::TakeAllBack,
            CLEAR => Self::Clear(body.read_i32()?),
            COLLECT => Self::Collect,
            _ => return Ok(None),
        }))
    }
}

#[cfg(test)]
mod tests {
    use polaris_protocol::{PacketReader, PacketWriter, ReadError};

    use super::{MarketRequest, SEARCH};
    use crate::market::{Order, Search, Source};

    fn read(write: impl Fn(&mut PacketWriter)) -> Result<Option<MarketRequest>, ReadError> {
        let mut body = PacketWriter::new(SEARCH);
        write(&mut body);
        let frame = body.finish().unwrap_or_default();
        // The length and the header come first.
        MarketRequest::read(
            SEARCH,
            &mut PacketReader::new(frame.get(6..).unwrap_or_default()),
        )
    }

    #[test]
    fn a_search_is_brought_to_where_it_makes_sense() {
        let found = read(|body| {
            body.write_i32(500);
            body.write_i32(20);
            let text = format!("  {} ", "x".repeat(50));
            body.write_string(&text).unwrap_or_default();
            body.write_i32(9);
        });
        let right = Search {
            least: 500,
            most: 500,
            text: "x".repeat(40),
            order: Order::Dearest,
            combines: false,
            source: Source::Furniture,
        };
        assert_eq!(found, Ok(Some(MarketRequest::Search(right))));
    }

    #[test]
    fn a_newer_client_says_which_sort_it_wants() {
        let found = read(|body| {
            body.write_i32(-1);
            body.write_i32(-1);
            body.write_string("").unwrap_or_default();
            body.write_i32(5);
            body.write_bool(true);
            body.write_i32(7);
        });
        let Ok(Some(MarketRequest::Search(search))) = found else {
            unreachable!("it is a search");
        };
        assert_eq!(search.key(), Some((Order::MostOffered, true, Source::All)));
    }
}
