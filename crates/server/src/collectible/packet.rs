//! What clients are told about collectibles.

use polaris_game::furniture::{ItemId, Mount};
use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{
    Claim, Collector, LevelReward, Outfit, Product, Progress, Relic, StampOffer, Standing, Token,
    WornOutfit, wallet_of,
};
use crate::furniture::Catalogue;

const WALLETS: Header = Header::new(400);
const EMERALDS: Header = Header::new(652);
const SILVER: Header = Header::new(2458);
const STANDING: Header = Header::new(1789);
const SETS: Header = Header::new(9420);
const BONUS_CLAIMED: Header = Header::new(1048);
const REWARD_CLAIMED: Header = Header::new(501);
const SHOP: Header = Header::new(3495);
const BOUGHT: Header = Header::new(169);
const FEE: Header = Header::new(3909);
const PASSED_ON: Header = Header::new(2595);
const REWARDS: Header = Header::new(3865);
const REWARDS_CLAIMED: Header = Header::new(3720);
const BOX_OPENED: Header = Header::new(3374);
const BOX_ANSWER: Header = Header::new(2692);
const INVENTORY: Header = Header::new(2539);
const INVENTORY_CHANGED: Header = Header::new(1475);
const RELICS: Header = Header::new(9423);
const MAY_MINT: Header = Header::new(3059);
const STAMP_OFFERS: Header = Header::new(745);
const STAMPS: Header = Header::new(9422);
const MINTED: Header = Header::new(9421);
const OUTFITS: Header = Header::new(2236);
const OUTFIT: Header = Header::new(350);
const NOT_REDEEMED: Header = Header::new(9424);
const WORN: Header = Header::new(10305);

/// How many seconds since 1970 are written: in milliseconds, as two numbers.
fn time(packet: &mut PacketWriter, seconds: i64) {
    long(packet, seconds.saturating_mul(1000));
}

fn long(packet: &mut PacketWriter, number: i64) {
    let bytes = number.to_be_bytes();
    let (halves, _) = bytes.as_chunks::<4>();
    for half in halves {
        packet.write_i32(i32::from_be_bytes(*half));
    }
}

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

/// Which thing a product stands for, as the client knows it: furniture by what it looks like.
fn thing(product: &Product, catalogue: &Catalogue) -> String {
    let number = product.is_furniture().then(|| product.thing.trim().parse());
    let Some(Ok(number)) = number else {
        return product.thing.clone();
    };
    let article = catalogue.article(number);
    article
        .map_or(number, |article| article.definition.sprite)
        .to_string()
}

fn describe(
    packet: &mut PacketWriter,
    product: &Product,
    owned: Option<i32>,
    catalogue: &Catalogue,
) -> Result<(), WriteError> {
    packet.write_i16(i16::try_from(product.kind).unwrap_or_default());
    packet.write_string(&thing(product, catalogue))?;
    packet.write_i32(product.score);
    if let Some(owned) = owned {
        packet.write_i32(owned);
    }
    packet.write_string(&product.pet)?;
    count(packet, product.parts.len());
    for &part in &product.parts {
        packet.write_i32(part);
    }
    packet.write_string(&product.code)?;
    packet.write_string(&product.rarity)
}

fn number(header: Header, number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(number);
    Packet::seal(packet)
}

fn short(header: Header, number: i16) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i16(number);
    Packet::seal(packet)
}

/// Where somebody keeps their collectibles.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn wallets(user: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WALLETS);
    packet.write_string(&wallet_of(user))?;
    packet.write_i32(0);
    Packet::seal(packet)
}

/// How many emeralds somebody has.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn emeralds(amount: i32) -> Result<Packet, WriteError> {
    number(EMERALDS, amount)
}

/// How much silver somebody has.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn silver(amount: i32) -> Result<Packet, WriteError> {
    number(SILVER, amount)
}

/// What somebody has come to.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn standing(standing: Standing) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STANDING);
    packet.write_i32(standing.score);
    packet.write_i32(standing.highest);
    packet.write_i32(standing.level);
    Packet::seal(packet)
}

fn claim(packet: &mut PacketWriter, claim: &Claim) -> Result<(), WriteError> {
    packet.write_string(&claim.key)?;
    packet.write_i32(claim.had);
    packet.write_i32(1);
    packet.write_i16((!claim.is_open).into());
    Ok(())
}

/// How far somebody is with each set.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn sets(sets: &[Progress<'_>], catalogue: &Catalogue) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SETS);
    count(&mut packet, sets.len());
    for set in sets {
        count(&mut packet, set.products.len());
        for (product, owned) in &set.products {
            describe(&mut packet, product, Some(*owned), catalogue)?;
        }
        packet.write_string(&set.collection.id)?;
        packet.write_string(&set.collection.name)?;
        packet.write_i32(set.score.0);
        packet.write_i32(set.score.1);
        packet.write_i32(set.collection.score);
        for product in [&set.bonus, &set.reward] {
            packet.write_bool(product.is_some());
            if let Some((product, _)) = product {
                describe(&mut packet, product, Some(0), catalogue)?;
            }
        }
        let (from, to) = set.collection.bonus_time;
        if set.bonus.is_some() && to > 0 {
            time(&mut packet, from);
            time(&mut packet, to);
        } else {
            long(&mut packet, -1);
            long(&mut packet, -1);
        }
        packet.write_i16(set.is_complete.into());
        for (_, open) in [&set.bonus, &set.reward].into_iter().flatten() {
            claim(&mut packet, open)?;
        }
    }
    Packet::seal(packet)
}

/// Whether somebody has been given what there is for a set, or, if this is so, what there is for a time.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn set_claimed(
    is_bonus: bool,
    set: &str,
    wallet: &str,
    is_given: bool,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(if is_bonus {
        BONUS_CLAIMED
    } else {
        REWARD_CLAIMED
    });
    packet.write_string(set)?;
    packet.write_string(wallet)?;
    packet.write_bool(is_given);
    Packet::seal(packet)
}

/// What is for sale, out of all products.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn shop(products: &[Product], catalogue: &Catalogue) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SHOP);
    let sold = products.iter().filter(|product| product.is_for_sale());
    count(&mut packet, sold.clone().count());
    for product in sold {
        packet.write_string(&product.code)?;
        packet.write_i32(product.price);
        packet.write_bool(false);
        packet.write_bool(!product.has_more());
        packet.write_i32(product.limit.max(-1));
        packet.write_i32(product.minted);
        describe(&mut packet, product, None, catalogue)?;
    }
    Packet::seal(packet)
}

/// Whether somebody has what they wanted to buy.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn bought(is_done: bool) -> Result<Packet, WriteError> {
    short(BOUGHT, (!is_done).into())
}

/// What it costs somebody to pass everything on.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn fee(amount: i32) -> Result<Packet, WriteError> {
    number(FEE, amount)
}

/// What came of passing everything on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passing {
    /// It is done.
    Done,
    /// They have nothing.
    Nothing,
    /// There is nobody called that.
    Nobody,
    /// They do not have the silver.
    TooPoor,
    /// It is to themselves.
    ToThemselves,
    /// They may not, or it went wrong.
    Failed,
}

/// Whether somebody has passed everything on.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn passed_on(how: Passing) -> Result<Packet, WriteError> {
    short(
        PASSED_ON,
        match how {
            Passing::Done => 0,
            Passing::Nothing => 1,
            Passing::Nobody => 2,
            Passing::TooPoor => 3,
            Passing::ToThemselves => 4,
            Passing::Failed => 5,
        },
    )
}

/// What somebody can have for their level.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn rewards(
    user: i32,
    collector: &Collector,
    open: &[(&LevelReward, &Product, i32)],
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(REWARDS);
    count(&mut packet, open.len());
    for (reward, product, had) in open {
        let set = product.collection.as_deref().unwrap_or_default();
        let mut collections = collector.collections.iter();
        let name = collections.find(|collection| collection.id == set);
        let name = name.map(|collection| collection.name.as_str());
        packet.write_string(&reward.key())?;
        packet.write_i32(0);
        packet.write_i32(*had);
        packet.write_i32(reward.times);
        time(&mut packet, reward.time.0);
        time(&mut packet, reward.time.1);
        time(&mut packet, reward.time.0);
        time(&mut packet, 0);
        packet.write_string(set)?;
        packet.write_string(&product.code)?;
        packet.write_string(&wallet_of(user))?;
        describe(&mut packet, product, None, catalogue)?;
        packet.write_string(set)?;
        packet.write_string(name.filter(|name| !name.is_empty()).unwrap_or(set))?;
    }
    Packet::seal(packet)
}

/// Whether somebody was given anything for their level.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn rewards_claimed(is_any: bool) -> Result<Packet, WriteError> {
    short(REWARDS_CLAIMED, (!is_any).into())
}

/// Somebody opens a box, for everybody in the room to see, or, if this is so, has it open.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn box_opened(
    is_open: bool,
    user: i32,
    product: &Product,
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(BOX_OPENED);
    packet.write_i16(is_open.into());
    packet.write_i32(user);
    describe(&mut packet, product, None, catalogue)?;
    Packet::seal(packet)
}

/// Whether somebody has had something out of a box.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn box_answer(is_open: bool) -> Result<Packet, WriteError> {
    short(BOX_ANSWER, (!is_open).into())
}

/// Writes these tokens, but for those of a product there is not any more.
fn tokens(
    packet: &mut PacketWriter,
    tokens: &[Token],
    collector: &Collector,
    catalogue: &Catalogue,
) -> Result<(), WriteError> {
    let known = tokens
        .iter()
        .filter_map(|token| Some((token.id, collector.product(&token.product)?)));
    count(packet, known.clone().count());
    for (id, product) in known {
        long(packet, id);
        describe(packet, product, None, catalogue)?;
    }
    Ok(())
}

/// Everything somebody has.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn inventory(collector: &Collector, catalogue: &Catalogue) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(INVENTORY);
    tokens(&mut packet, &collector.tokens, collector, catalogue)?;
    Packet::seal(packet)
}

/// What somebody has come by, and what is gone.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn inventory_changed(
    new: &[Token],
    gone: &[Token],
    collector: &Collector,
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(INVENTORY_CHANGED);
    tokens(&mut packet, new, collector, catalogue)?;
    tokens(&mut packet, gone, collector, catalogue)?;
    Packet::seal(packet)
}

/// Which furniture can be made into collectibles, and when. What the hotel does not have is left out.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn relics(relics: &[Relic], catalogue: &Catalogue) -> Result<Packet, WriteError> {
    let known = relics
        .iter()
        .filter_map(|relic| Some((relic, &catalogue.article(relic.article)?.definition)));
    let mut packet = PacketWriter::new(RELICS);
    count(&mut packet, known.clone().count());
    let second = |time: i64| i32::try_from(time).unwrap_or(i32::MAX);
    for (relic, furniture) in known {
        packet.write_i32(furniture.sprite);
        packet.write_i32(second(relic.time.0));
        packet.write_i32(second(relic.time.1));
        packet.write_bool(false);
        packet.write_i32(relic.price);
        packet.write_bool(false);
        packet.write_i16((furniture.mount == Mount::Wall).into());
    }
    Packet::seal(packet)
}

/// Whether furniture can be made into collectibles.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn may_mint(may: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAY_MINT);
    packet.write_bool(may);
    Packet::seal(packet)
}

/// Which stamps can be bought.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn stamp_offers(offers: &[StampOffer]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STAMP_OFFERS);
    count(&mut packet, offers.len());
    for offer in offers {
        packet.write_i32(offer.id);
        packet.write_string(&offer.product)?;
        packet.write_i32(offer.price);
        packet.write_i32(offer.amount);
    }
    Packet::seal(packet)
}

/// How many stamps somebody has.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn stamps(amount: i32) -> Result<Packet, WriteError> {
    number(STAMPS, amount)
}

/// Whether somebody's furniture has been made into a collectible.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn minted(is_done: bool) -> Result<Packet, WriteError> {
    short(MINTED, is_done.into())
}

/// Somebody gets no emeralds for this: it stands for none, or, if this is so, is somebody else's.
///
/// # Errors
///
/// None that can happen: the packet is of a few bytes.
pub fn not_redeemed(item: ItemId, is_not_theirs: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOT_REDEEMED);
    packet.write_i32(item.get());
    packet.write_i16(if is_not_theirs { 2 } else { 1 });
    Packet::seal(packet)
}

/// Which looks somebody has.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn outfits(outfits: &[Outfit]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OUTFITS);
    count(&mut packet, outfits.len());
    for outfit in outfits {
        let id = outfit.token.to_string();
        packet.write_string(&id)?;
        packet.write_string(&outfit.figure)?;
        packet.write_string(outfit.gender.letter())?;
        packet.write_string(&id)?;
        packet.write_string(&outfit.sort)?;
    }
    Packet::seal(packet)
}

/// Which of them somebody wears, and what they looked like before.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn outfit(worn: &WornOutfit) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OUTFIT);
    packet.write_string(&worn.token.to_string())?;
    packet.write_string(&worn.before.0)?;
    packet.write_string(worn.before.1.letter())?;
    Packet::seal(packet)
}

/// Which collectibles whoever goes by this number in the room wears, who has this one as their look, if any.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn worn(
    unit: i32,
    (look, outfit): (&str, Option<i64>),
    collector: &Collector,
    catalogue: &Catalogue,
) -> Result<Packet, WriteError> {
    let worn = collector.worn(look, outfit);
    let mut packet = PacketWriter::new(WORN);
    packet.write_i32(unit);
    count(&mut packet, worn.len());
    for one in worn {
        packet.write_bool(one.is_outfit);
        packet.write_i32(one.product.kind);
        packet.write_string(&thing(one.product, catalogue))?;
        packet.write_string(&one.product.code)?;
        packet.write_i32(one.serial);
        packet.write_i32(one.product.limit.max(0));
    }
    Packet::seal(packet)
}
