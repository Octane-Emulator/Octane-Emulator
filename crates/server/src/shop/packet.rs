//! What a client is told of the shop.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::page::{Picture, Trait, Words};
use super::{Featured, Leads, Mode, Offer, Page, ROOT, Shop, ShopCare, Wing, is_heading};
use crate::chat::Bubbles;
use crate::furniture::{Catalogue, Sort};

const REWARDED: Header = Header::new(178);
const OPENED: Header = Header::new(804);
const INDEX: Header = Header::new(1032);
const RENEWED: Header = Header::new(1866);
const GIFTS: Header = Header::new(2234);
const DISCOUNT: Header = Header::new(2347);
const FOUND: Header = Header::new(3388);
const PRODUCTS: Header = Header::new(10081);
const RUNTIME: Header = Header::new(10082);

/// How many offers the index lists of a page.
const MOST_LISTED: usize = 4000;
/// How many pages it lists under another.
const MOST_UNDER_ONE: usize = 500;
/// How deep pages may be under one another.
const DEEPEST: u32 = 20;
/// How many products are told of at once.
const MOST_PRODUCTS: usize = 500;
/// Which version of what only this hotel's client asks is spoken.
pub const VERSION: i32 = 1;
/// How many things go into a recycler of which the client knows nothing.
const USUAL_SLOTS: i32 = 8;

/// What a hotel has for whoever looks around in its shop.
#[derive(Debug, Clone, Copy)]
pub struct Counter<'a> {
    /// The shop.
    pub shop: &'a Shop,
    /// The furniture there is.
    pub catalogue: &'a Catalogue,
    /// What the hotel has settled.
    pub care: &'a ShopCare,
    /// The speech bubbles that are sold.
    pub bubbles: &'a Bubbles,
    /// The time, in seconds since 1970.
    pub now: i64,
}

/// Who looks around.
#[derive(Debug, Clone, Copy)]
pub struct Shopper {
    /// Their rank.
    pub rank: i32,
    /// Whether they are in the club.
    pub is_in_club: bool,
    /// Whether they see the numbers of pages.
    pub sees_numbers: bool,
}

pub(super) fn count(of: usize) -> i32 {
    i32::try_from(of).unwrap_or(i32::MAX)
}

/// Every page somebody may see. `asked` is the shop as they asked for it.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn index(
    shop: &Shop,
    shopper: Shopper,
    asked: &str,
    has_news: bool,
) -> Result<Packet, WriteError> {
    let mode = Mode::of(asked);
    let mut packet = PacketWriter::new(INDEX);
    packet.write_bool(true);
    packet.write_i32(0);
    packet.write_i32(-1);
    packet.write_i32(-1);
    packet.write_string("root")?;
    packet.write_string("")?;
    packet.write_i32(0);
    write_under(&mut packet, shop, ROOT, shopper, mode, 1)?;
    packet.write_bool(has_news);
    packet.write_string(asked)?;
    Packet::seal(packet)
}

/// The pages under another, each with those under it.
fn write_under(
    packet: &mut PacketWriter,
    shop: &Shop,
    parent: i32,
    shopper: Shopper,
    mode: Mode,
    depth: u32,
) -> Result<(), WriteError> {
    let pages: Vec<&Page> = shop
        .under(mode.wing(), parent)
        .filter(|page| page.is_listed_for(shopper.rank, shopper.is_in_club, mode))
        .take(MOST_UNDER_ONE)
        .collect();
    packet.write_i32(count(pages.len()));
    for page in pages {
        let record = &page.record;
        packet.write_bool(record.is_visible);
        packet.write_i32(record.icon);
        // Without its number, a page only shows those under it.
        let opens = !is_heading(page) && (record.is_enabled || shopper.sees_numbers);
        packet.write_i32(if opens { record.id } else { -1 });
        packet.write_i32(record.parent);
        packet.write_string(&record.name)?;
        if shopper.sees_numbers {
            packet.write_string(&format!("{} ({})", record.caption, record.id))?;
        } else {
            packet.write_string(&record.caption)?;
        }
        let mut finds: Vec<i32> = Vec::with_capacity(page.finds.len());
        let mut seen = std::collections::HashSet::new();
        finds.extend(page.finds.iter().filter(|&&number| seen.insert(number)));
        finds.truncate(MOST_LISTED);
        packet.write_i32(count(finds.len()));
        for number in finds {
            packet.write_i32(number);
        }
        if depth >= DEEPEST {
            packet.write_i32(0);
        } else {
            write_under(
                packet,
                shop,
                record.id,
                shopper,
                mode,
                depth.saturating_add(1),
            )?;
        }
    }
    Ok(())
}

/// A page, with what it sells or, on the page for that, with what somebody bought before. `asked`
/// is the offer they want to see first and the shop as they asked for it.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn opened(
    counter: Counter<'_>,
    page: &Page,
    recent: &[&Offer],
    (first, asked): (i32, &str),
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OPENED);
    packet.write_i32(page.record.id);
    packet.write_string(asked)?;
    write_layout(&mut packet, page)?;

    let sold;
    let offers = if page.layout.is == Trait::Recent {
        recent
    } else {
        sold = counter.shop.on(Mode::of(asked).wing(), page, counter.care);
        &sold
    };
    packet.write_i32(count(offers.len()));
    for offer in offers {
        write_offer(&mut packet, counter, offer)?;
    }
    packet.write_i32(first);
    packet.write_bool(false);
    if page.layout.is == Trait::Front {
        write_featured(&mut packet, counter)?;
    }
    Packet::seal(packet)
}

/// What is between these in a text. Nothing at the end of it counts, but there is always something.
fn parts<'a>(text: &'a str, between: &str) -> Vec<&'a str> {
    let mut parts: Vec<&str> = text.split(between).collect();
    while parts.len() > 1 && parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    if parts == [""] && !text.is_empty() {
        parts.clear();
    }
    parts
}

fn write_layout(packet: &mut PacketWriter, page: &Page) -> Result<(), WriteError> {
    let (layout, record) = (&page.layout, &page.record);
    packet.write_string(layout.name)?;

    let mut pictures: Vec<&str> = Vec::new();
    for picture in layout.pictures {
        match picture {
            Picture::Headline => pictures.push(&record.headline),
            Picture::Teaser => pictures.push(&record.teaser),
            Picture::Special => pictures.push(&record.special),
            Picture::None => pictures.push(""),
            Picture::Several => {
                pictures.extend(parts(&record.teaser, ";"));
                pictures.extend(parts(&record.special, ";"));
            }
        }
    }
    packet.write_i32(count(pictures.len()));
    for picture in pictures {
        packet.write_string(picture)?;
    }

    let mut texts: Vec<&str> = Vec::new();
    for words in layout.words {
        match words {
            Words::First => texts.push(&record.first_text),
            Words::Second => texts.push(&record.second_text),
            Words::Details => texts.push(&record.details),
            Words::Teaser => texts.push(&record.teaser_text),
            Words::None => texts.push(""),
            Words::Several => texts.extend(parts(&record.first_text, "||")),
        }
    }
    packet.write_i32(count(texts.len()));
    for text in texts {
        packet.write_string(text)?;
    }
    Ok(())
}

fn write_featured(packet: &mut PacketWriter, counter: Counter<'_>) -> Result<(), WriteError> {
    let all = counter.shop.featured(counter.now);
    packet.write_i32(count(all.len()));
    for Featured {
        slot,
        caption,
        image,
        leads,
        until,
    } in all
    {
        packet.write_i32(*slot);
        packet.write_string(caption)?;
        packet.write_string(image)?;
        match leads {
            Leads::ToPageNamed(name) => {
                packet.write_i32(0);
                packet.write_string(name)?;
            }
            Leads::ToPage(page) => {
                packet.write_i32(1);
                packet.write_i32(*page);
            }
            Leads::ToProduct(name) => {
                packet.write_i32(2);
                packet.write_string(name)?;
            }
        }
        let left = if *until <= 0 {
            0
        } else {
            until.saturating_sub(counter.now).max(0)
        };
        packet.write_i32(i32::try_from(left).unwrap_or(i32::MAX));
    }
    Ok(())
}

/// An offer, as it is written wherever there is one.
pub(crate) fn write_offer(
    packet: &mut PacketWriter,
    counter: Counter<'_>,
    offer: &Offer,
) -> Result<(), WriteError> {
    let record = &offer.record;
    let is_icon = record.icon > 0;
    let bubble = if is_icon {
        0
    } else {
        counter.bubbles.sold_as(record.id)
    };
    packet.write_i32(record.id);
    packet.write_string(&record.name)?;
    packet.write_bool(record.rented_for > 0);
    packet.write_i32(record.credits);
    packet.write_i32(record.points);
    packet.write_i32(record.currency);
    // A speech bubble is somebody's own, and in no box.
    packet.write_bool(bubble <= 0 && offer.is_giftable);

    if is_icon {
        packet.write_i32(1);
        write_other(packet, "habbicon", record.icon)?;
    } else {
        let extra = usize::from(bubble > 0);
        packet.write_i32(count(offer.articles.len().saturating_add(extra)));
        for &article in &offer.articles {
            write_article(packet, counter, offer, article)?;
        }
    }
    if bubble > 0 {
        write_other(packet, "chat_style", bubble)?;
    }
    packet.write_bool_as_i32(record.is_for_the_club);
    packet.write_bool(offer.has_discount);
    packet.write_bool(false);
    packet.write_string(&format!("{}.png", record.name))?;
    packet.write_string(&record.contents)?;
    packet.write_bool(record.is_cheaper_by_the_dozen);
    Ok(())
}

/// Something that is no furniture, and goes by a number.
fn write_other(packet: &mut PacketWriter, what: &str, number: i32) -> Result<(), WriteError> {
    packet.write_string(what)?;
    packet.write_i32(number);
    packet.write_string(&number.to_string())?;
    packet.write_i32(1);
    packet.write_bool(false);
    Ok(())
}

fn write_article(
    packet: &mut PacketWriter,
    counter: Counter<'_>,
    offer: &Offer,
    id: i32,
) -> Result<(), WriteError> {
    let Some(article) = counter.catalogue.article(id) else {
        return Ok(());
    };
    let (record, name) = (&offer.record, article.definition.name.as_str());
    packet.write_string(article.sort.letter())?;
    if article.sort == Sort::Badge {
        return packet.write_string(name);
    }
    let is_effect = article.sort == Sort::Effect;
    packet.write_i32(if is_effect && article.effect > 0 {
        article.effect
    } else {
        article.definition.sprite
    });
    let papers = ["wallpaper_single", "floor_single", "landscape_single"];
    if papers.iter().any(|paper| record.name.contains(paper)) {
        packet.write_string(record.name.split('_').nth(2).unwrap_or_default())?;
    } else if article.sort == Sort::Robot && name.contains("bot") {
        packet.write_string(offer.figure())?;
    } else if article.sort == Sort::Robot
        || name.eq_ignore_ascii_case("poster")
        || record.name.starts_with("SONG ")
    {
        packet.write_string(&record.details)?;
    } else if is_effect {
        packet.write_string(&offer.effect_lasts().to_string())?;
    } else {
        packet.write_string("")?;
    }
    packet.write_i32(offer.amount_of(id));
    packet.write_bool(offer.is_limited());
    if offer.is_limited() {
        packet.write_i32(record.edition);
        packet.write_i32(counter.shop.left_of(record.id));
    }
    Ok(())
}

/// The offer somebody was looking for.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn found(counter: Counter<'_>, offer: &Offer) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOUND);
    write_offer(&mut packet, counter, offer)?;
    Packet::seal(packet)
}

/// The shop is not what it was, so what a client knows of it is out of date.
///
/// # Errors
///
/// Never.
pub fn renewed() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RENEWED);
    packet.write_bool(false);
    Packet::seal(packet)
}

/// What many of the same cost.
///
/// # Errors
///
/// [`WriteError`] when there are too many thresholds to send.
pub fn discount(care: &ShopCare) -> Result<Packet, WriteError> {
    let discount = &care.discount;
    let mut packet = PacketWriter::new(DISCOUNT);
    packet.write_i32(discount.most);
    packet.write_i32(discount.batch);
    packet.write_i32(discount.free_in_batch);
    packet.write_i32(discount.batches_for_bonus);
    write_numbers(&mut packet, discount.thresholds.iter().copied());
    Packet::seal(packet)
}

/// What gifts are wrapped in, and what that costs.
///
/// # Errors
///
/// [`WriteError`] when there is too much of it to send.
pub fn gifts(shop: &Shop, care: &ShopCare) -> Result<Packet, WriteError> {
    let wrapping = shop.wrapping();
    let mut packet = PacketWriter::new(GIFTS);
    packet.write_bool(true);
    packet.write_i32(care.wrapping_costs);
    write_numbers(&mut packet, wrapping.paper.iter().map(|&(look, _)| look));
    write_numbers(&mut packet, care.boxes.iter().copied());
    write_numbers(&mut packet, care.ribbons.iter().copied());
    write_numbers(&mut packet, wrapping.boxes.iter().map(|&(look, _)| look));
    Packet::seal(packet)
}

fn write_numbers(packet: &mut PacketWriter, numbers: impl ExactSizeIterator<Item = i32>) {
    packet.write_i32(count(numbers.len()));
    for number in numbers {
        packet.write_i32(number);
    }
}

/// What may be done with what a page sells, for a client that asked under this name. There is no
/// page when they may not see it.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn products(
    counter: Counter<'_>,
    asked: &str,
    id: i32,
    page: Option<(Wing, &Page)>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PRODUCTS);
    packet.write_i32(VERSION);
    packet.write_string(asked)?;
    packet.write_i32(id);
    let mut offers = page.map_or_else(Vec::new, |(wing, page)| {
        counter.shop.on(wing, page, counter.care)
    });
    offers.sort_by_key(|offer| offer.record.id);
    let mut products = Vec::new();
    for offer in offers {
        let mut articles = offer.articles.clone();
        articles.sort_unstable();
        products.extend(
            articles
                .into_iter()
                .filter_map(|article| counter.catalogue.article(article))
                .map(|article| (offer.record.id, article)),
        );
    }
    products.truncate(MOST_PRODUCTS);
    packet.write_i32(count(products.len()));
    for (offer, article) in products {
        packet.write_i32(offer);
        packet.write_i32(article.definition.id);
        packet.write_i32(article.definition.sprite);
        packet.write_u8(u8::from(article.is_tradable) | (u8::from(article.is_recyclable) << 1));
    }
    Packet::seal(packet)
}

/// What only this hotel's client wants to know, that asked under this name in a version that is
/// known or not.
///
/// # Errors
///
/// [`WriteError`] when the name is too long to send.
pub fn runtime(care: &ShopCare, asked: &str, is_known: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RUNTIME);
    packet.write_i32(VERSION);
    packet.write_string(asked)?;
    packet.write_i32(if is_known {
        care.recycler_slots
    } else {
        USUAL_SLOTS
    });
    Packet::seal(packet)
}

/// Somebody has got something for what they did, or not, as the client counts the ways of that.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn rewarded(how: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(REWARDED);
    packet.write_i32(how);
    Packet::seal(packet)
}
