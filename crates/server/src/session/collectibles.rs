//! What a client asks about collectibles.

use std::borrow::Cow;
use std::time::Duration;

use polaris_game::ItemId;
use polaris_protocol::{Header, PacketReader, ReadError};

use crate::collectible::token_id;

const WALLETS: Header = Header::new(3702);
const SELECT: Header = Header::new(3361);
const SETS: Header = Header::new(1656);
const CLAIM_BONUS: Header = Header::new(149);
const CLAIM_REWARD: Header = Header::new(9420);
const SHOP: Header = Header::new(1762);
const BUY: Header = Header::new(1542);
const FEE: Header = Header::new(9421);
const PASS_ON: Header = Header::new(1857);
const REWARDS: Header = Header::new(2902);
const CLAIM_REWARDS: Header = Header::new(3836);
const OPEN_BOX: Header = Header::new(1489);
const INVENTORY: Header = Header::new(1119);
const RELICS: Header = Header::new(1606);
const MAY_MINT: Header = Header::new(2371);
const STAMP_OFFERS: Header = Header::new(1133);
const STAMPS: Header = Header::new(2610);
const BUY_STAMPS: Header = Header::new(189);
const MINT: Header = Header::new(3779);
const REDEEM: Header = Header::new(121);
const OUTFITS: Header = Header::new(3206);
const PUT_ON: Header = Header::new(133);
const OUTFIT: Header = Header::new(3810);
const WORN: Header = Header::new(10304);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let milliseconds = match header {
        OUTFIT | WORN => 250,
        WALLETS | SELECT | SETS | SHOP | FEE | REWARDS | INVENTORY | RELICS | STAMP_OFFERS
        | STAMPS | REDEEM | OUTFITS => 500,
        CLAIM_BONUS | CLAIM_REWARD | BUY | OPEN_BOX | BUY_STAMPS | MINT | PUT_ON => 1000,
        PASS_ON | CLAIM_REWARDS => 2000,
        _ => return None,
    };
    Some(Duration::from_millis(milliseconds))
}

/// Something a client asks about collectibles. Most of it says for which wallet, and there is only one it can be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectibleRequest {
    /// It wants to know where somebody keeps their collectibles, and what they can pay with.
    Wallets,
    /// It wants to know what somebody has come to.
    Standing(String),
    /// It wants to know how far somebody is with each set.
    Sets(String),
    /// Somebody wants what there is for having all of a set, or, if this is so, what there is for that for a time.
    ClaimSet(String, String, bool),
    /// It wants to know what is for sale.
    Shop,
    /// Somebody buys one of this product.
    Buy(String, String),
    /// It wants to know what it costs somebody to pass everything on.
    Fee,
    /// Somebody passes everything on to whoever is called this.
    PassOn(String),
    /// It wants to know what somebody can have for their level.
    Rewards(String),
    /// Somebody wants all of that.
    ClaimRewards,
    /// Somebody opens a box of theirs that stands in the room.
    OpenBox(ItemId),
    /// It wants to know what somebody has.
    Inventory,
    /// It wants to know which furniture can be made into collectibles.
    Relics,
    /// It wants to know whether any can.
    MayMint,
    /// It wants to know which stamps can be bought.
    StampOffers,
    /// It wants to know how many stamps somebody has.
    Stamps(String),
    /// Somebody buys stamps.
    BuyStamps(i32, String),
    /// Somebody has furniture of theirs made into a collectible.
    Mint(ItemId, String),
    /// Somebody changes furniture in the room for emeralds.
    Redeem(ItemId),
    /// It wants to know which looks somebody has.
    Outfits,
    /// Somebody puts one of them on. `None` is none that can be.
    PutOn(Option<i64>),
    /// It wants to know which of them somebody wears.
    Outfit,
    /// It wants to know which collectibles whoever goes by this number in the room wears.
    Worn(i32),
}

impl CollectibleRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        let text = |body: &mut PacketReader<'_>| body.read_string().map(Cow::into_owned);
        let item = |body: &mut PacketReader<'_>| body.read_i32().map(ItemId::new);
        Ok(Some(match header {
            WALLETS => Self::Wallets,
            SELECT => Self::Standing(text(body)?),
            SETS => Self::Sets(text(body)?),
            CLAIM_BONUS => Self::ClaimSet(text(body)?, text(body)?, true),
            CLAIM_REWARD => Self::ClaimSet(text(body)?, text(body)?, false),
            SHOP => Self::Shop,
            BUY => Self::Buy(text(body)?, text(body)?),
            FEE => Self::Fee,
            PASS_ON => Self::PassOn(text(body)?),
            REWARDS => Self::Rewards(text(body)?),
            // It says which of them, and gets them all.
            CLAIM_REWARDS => Self::ClaimRewards,
            OPEN_BOX => Self::OpenBox(item(body)?),
            INVENTORY => Self::Inventory,
            RELICS => Self::Relics,
            MAY_MINT => Self::MayMint,
            STAMP_OFFERS => Self::StampOffers,
            STAMPS => Self::Stamps(text(body)?),
            BUY_STAMPS => Self::BuyStamps(body.read_i32()?, text(body)?),
            MINT => Self::Mint(item(body)?, text(body)?),
            REDEEM => Self::Redeem(item(body)?),
            OUTFITS => Self::Outfits,
            PUT_ON => Self::PutOn(token_id(&text(body)?)),
            OUTFIT => Self::Outfit,
            WORN => Self::Worn(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
