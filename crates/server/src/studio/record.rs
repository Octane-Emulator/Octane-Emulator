//! Pages and offers as they are kept, and as they are written down with a change.

use serde::{Deserialize, Serialize};

use super::Side;

/// Everything about a page but which one it is. The order is that of what is written down.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a page has as many of its own"
)]
pub struct PageDraft {
    /// Under which page it is, or -1.
    #[serde(rename = "parentId")]
    pub parent: i32,
    /// What links call it.
    #[serde(rename = "captionSave", skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is called.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// How it looks.
    #[serde(rename = "pageLayout", skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// The colour of its picture.
    pub icon_color: i32,
    /// Its picture.
    #[serde(rename = "iconImage")]
    pub icon: i32,
    /// Who may see it.
    pub min_rank: i32,
    /// Its place among those beside it.
    #[serde(rename = "orderNum")]
    pub position: i32,
    /// Whether it is in the list.
    #[serde(rename = "visible")]
    pub is_visible: bool,
    /// Whether it can be opened.
    #[serde(rename = "enabled")]
    pub is_enabled: bool,
    /// Whether it is for the club.
    #[serde(rename = "clubOnly")]
    pub is_for_the_club: bool,
    /// In which of the two shops it says it is.
    #[serde(rename = "catalogMode", skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Whether it is for very important people.
    #[serde(rename = "vipOnly")]
    pub is_for_vips: bool,
    /// The picture above it.
    #[serde(rename = "pageHeadline", skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    /// The picture beside it.
    #[serde(rename = "pageTeaser", skip_serializing_if = "Option::is_none")]
    pub teaser: Option<String>,
    /// A third picture.
    #[serde(rename = "pageSpecial", skip_serializing_if = "Option::is_none")]
    pub special: Option<String>,
    /// Its first text.
    #[serde(rename = "pageText1", skip_serializing_if = "Option::is_none")]
    pub first_text: Option<String>,
    /// Its second.
    #[serde(rename = "pageText2", skip_serializing_if = "Option::is_none")]
    pub second_text: Option<String>,
    /// The small print.
    #[serde(rename = "pageTextDetails", skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// What stands in a balloon.
    #[serde(rename = "pageTextTeaser", skip_serializing_if = "Option::is_none")]
    pub teaser_text: Option<String>,
    /// The room it sells, or 0.
    #[serde(rename = "roomId")]
    pub room: i32,
    /// The pages of which it sells the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub includes: Option<String>,
}

/// A page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRecord {
    /// Which shop it is in.
    #[serde(rename = "catalogType")]
    pub side: Side,
    /// Its number.
    #[serde(rename = "pageId")]
    pub id: i32,
    /// The rest of it.
    #[serde(flatten)]
    pub draft: PageDraft,
}

/// Everything about an offer but which one it is. The order is that of what is written down.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OfferDraft {
    /// What is in it.
    #[serde(rename = "itemIds", skip_serializing_if = "Option::is_none")]
    pub contents: Option<String>,
    /// The page it is on.
    #[serde(rename = "pageId")]
    pub page: i32,
    /// What it is called.
    #[serde(rename = "catalogName", skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it costs in credits.
    #[serde(rename = "costCredits")]
    pub credits: i32,
    /// What it costs in something else.
    #[serde(rename = "costPoints")]
    pub points: i32,
    /// What that is.
    #[serde(rename = "pointsType")]
    pub currency: i32,
    /// How many of it there are.
    pub amount: i32,
    /// How many there will ever be, or 0.
    #[serde(rename = "limitedStack")]
    pub edition: i32,
    /// Its place on the page.
    #[serde(rename = "orderNumber")]
    pub position: i32,
    /// What it is found by, or -1.
    #[serde(rename = "offerIdClient")]
    pub finds: i32,
    /// The song on it, or 0.
    #[serde(rename = "songId")]
    pub song: i32,
    /// What comes with it.
    #[serde(rename = "extradata", skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// Whether many of it are cheaper.
    #[serde(rename = "haveOffer")]
    pub is_cheaper_by_the_dozen: bool,
    /// Whether it is for the club.
    #[serde(rename = "clubOnly")]
    pub is_for_the_club: bool,
}

/// An offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferRecord {
    /// Which shop it is in.
    #[serde(rename = "catalogType")]
    pub side: Side,
    /// Its number.
    #[serde(rename = "offerId")]
    pub id: i32,
    /// The rest of it.
    #[serde(flatten)]
    pub draft: OfferDraft,
}
