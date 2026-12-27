//! The pages of the shop.

/// Which of the two shops: the one for everybody, or that for those in the builders' club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Wing {
    /// The one for everybody.
    #[default]
    Normal,
    /// The one for builders.
    Builders,
}

/// In which of them a page is shown, and what a client asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The one for everybody.
    #[default]
    Normal,
    /// The one for builders.
    Builders,
    /// Either.
    Both,
}

impl Mode {
    /// The mode a word stands for. One that is unknown is the normal one.
    #[must_use]
    pub fn of(word: &str) -> Self {
        match word.trim().to_uppercase().as_str() {
            "BUILDERS_CLUB" | "BUILDER" | "BC" => Self::Builders,
            "BOTH" => Self::Both,
            _ => Self::Normal,
        }
    }

    /// Which shop is meant.
    #[must_use]
    pub const fn wing(self) -> Wing {
        match self {
            Self::Builders => Wing::Builders,
            Self::Normal | Self::Both => Wing::Normal,
        }
    }

    /// Whether what is for one of these is for the other.
    #[must_use]
    pub fn suits(self, other: Self) -> bool {
        self == other || self == Self::Both || other == Self::Both
    }
}

/// The layout of a page for a room.
const ROOM: &str = "room_bundle";

/// A picture on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Picture {
    Headline,
    Teaser,
    Special,
    None,
    /// Everything in the teaser and then in the special, each with semicolons between.
    Several,
}

/// A text on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Words {
    First,
    Second,
    Details,
    Teaser,
    None,
    /// Everything in the first, with two bars between.
    Several,
}

/// What is special about a page of some layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trait {
    /// Nothing.
    Plain,
    /// It is only there for the pages under it.
    Heading,
    /// It has what somebody bought before.
    Recent,
    /// It shows what the hotel wants to be seen, after its offers.
    Front,
}

/// How a page is laid out: what the client calls it, and what is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub(super) name: &'static str,
    pub(super) pictures: &'static [Picture],
    pub(super) words: &'static [Words],
    pub(super) is: Trait,
}

const TWO: &[Picture] = &[Picture::Headline, Picture::Teaser];
const THREE: &[Picture] = &[Picture::Headline, Picture::Teaser, Picture::Special];
const TWO_AND_NONE: &[Picture] = &[Picture::Headline, Picture::Teaser, Picture::None];
const DETAILED: &[Words] = &[Words::First, Words::Details, Words::Teaser];
const DETAILED_FIRST: &[Words] = &[Words::First, Words::Details, Words::Teaser, Words::Second];
const FOUR: &[Words] = &[Words::First, Words::Second, Words::Details, Words::Teaser];

const fn plain(
    name: &'static str,
    pictures: &'static [Picture],
    words: &'static [Words],
) -> Layout {
    Layout {
        name,
        pictures,
        words,
        is: Trait::Plain,
    }
}

impl Layout {
    /// The layout that the database calls this. `None` is one the emulator does not know.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        use Words::{Details, First, None as Nothing, Second, Teaser};

        const HEADLINE: &[Picture] = &[Picture::Headline];
        Some(match name {
            "default_3x3" | "plasto" | "root" | "collectibles" => {
                plain("default_3x3", THREE, DETAILED)
            }
            "recent_purchases" => Self {
                is: Trait::Recent,
                ..plain("default_3x3", THREE, DETAILED)
            },
            "page_heading" => Self {
                is: Trait::Heading,
                ..plain("page_heading", THREE, DETAILED)
            },
            "frontpage" => Self {
                is: Trait::Front,
                ..plain("frontpage4", TWO, &[First, Second, Teaser])
            },
            "frontpage_featured" => Self {
                is: Trait::Front,
                ..plain(
                    "frontpage_featured",
                    &[Picture::Headline, Picture::Several],
                    DETAILED,
                )
            },
            "badge_display" => plain("badge_display", THREE, DETAILED),
            "spaces" | "spaces_new" => plain("spaces_new", THREE, DETAILED),
            "trophies" => plain("trophies", THREE, DETAILED),
            "bots" => plain("bots", TWO, &[First, Details, Second]),
            "club_buy" => plain("club_buy", TWO, &[]),
            "club_gift" => plain("club_gifts", HEADLINE, &[First]),
            "sold_ltd_items" => plain("sold_ltd_items", THREE, &[]),
            "single_bundle" => plain("single_bundle", TWO_AND_NONE, DETAILED_FIRST),
            "room_bundle" => plain("room_bundle", TWO_AND_NONE, DETAILED_FIRST),
            "roomads" => plain("roomads", TWO, &[First, Second]),
            "recycler" => plain("recycler", TWO, &[First]),
            "recycler_info" => plain("recycler_info", THREE, DETAILED),
            "recycler_prizes" => plain("recycler_prizes", THREE, DETAILED),
            "marketplace" => plain("marketplace", &[], &[]),
            "marketplace_own_items" => plain("marketplace_own_items", &[], &[]),
            "info_duckets" => plain("info_duckets", HEADLINE, &[First]),
            "info_loyalty" => plain("info_loyalty", HEADLINE, &[First]),
            "info_pets" => plain("info_pets", TWO, &[First, Nothing, Teaser]),
            "info_rentables" => plain("info_rentables", HEADLINE, &[Words::Several]),
            "loyalty_vip_buy" => plain("loyalty_vip_buy", THREE, DETAILED),
            "guilds" => plain("guild_frontpage", TWO, DETAILED),
            "guild_furni" => plain("guild_custom_furni", TWO, DETAILED),
            "guild_forum" => plain("guild_forum", TWO, DETAILED),
            "pets" => plain("pets", TWO, FOUR),
            "pets2" => plain("pets2", TWO, FOUR),
            "pets3" => plain("pets3", TWO, FOUR),
            "productpage1" => plain("productpage1", TWO, FOUR),
            "soundmachine" => plain("soundmachine", TWO, &[First, Details]),
            "default_3x3_color_grouping" => plain("default_3x3_color_grouping", THREE, DETAILED),
            "recolorable_furniture" => plain("recolorable_furniture", THREE, DETAILED),
            "petcustomization" => plain("petcustomization", THREE, DETAILED),
            "vip_buy" => plain("vip_buy", THREE, DETAILED),
            "builders_club_addons" => plain("builders_club_addons", THREE, DETAILED),
            "builders_club_frontpage" => plain("builders_club_frontpage", THREE, DETAILED),
            "builders_club_loyalty" => plain("builders_club_loyalty", THREE, DETAILED),
            "monkey" => plain("monkey", THREE, DETAILED),
            "niko" => plain("niko", THREE, DETAILED),
            "mad_money" => plain("mad_money", TWO, &[First, Second]),
            _ => return None,
        })
    }

    /// Whether a hotel without a recycler has no pages like this.
    pub(super) fn is_of_the_recycler(&self) -> bool {
        self.name.starts_with("recycler")
    }

    /// Whether a hotel without a marketplace has no pages like this.
    pub(super) fn is_of_the_marketplace(&self) -> bool {
        self.name.starts_with("marketplace")
    }
}

/// A page as it is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredPage {
    /// Its number.
    pub id: i32,
    /// The page it is under, or -1.
    pub parent: i32,
    /// What it is known by to links.
    pub name: String,
    /// What it is called.
    pub caption: String,
    /// What its layout is called.
    pub layout: String,
    /// The picture before its name.
    pub icon: i32,
    /// The rank that it takes to see it.
    pub min_rank: i32,
    /// Its place among those under the same page.
    pub position: i32,
    /// Whether it is listed.
    pub is_visible: bool,
    /// Whether it can be opened.
    pub is_enabled: bool,
    /// Whether it is only for the club.
    pub is_for_the_club: bool,
    /// In which shop it is.
    pub mode: Mode,
    /// The large picture on it.
    pub headline: String,
    /// The small one.
    pub teaser: String,
    /// Another one.
    pub special: String,
    /// The first text.
    pub first_text: String,
    /// The second.
    pub second_text: String,
    /// What it says of what is chosen.
    pub details: String,
    /// What it says before anything is.
    pub teaser_text: String,
    /// The room it stands for, if it is for a room, or 0.
    pub room: i32,
    /// The pages whose offers are on it as well.
    pub includes: Vec<i32>,
}

impl StoredPage {
    /// Whether what it sells is a whole room.
    #[must_use]
    pub fn sells_room(&self) -> bool {
        self.layout.eq_ignore_ascii_case(ROOM) && self.room > 0
    }
}

/// A page of the shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// What is stored of it. Its rank is at least that of the page above it.
    pub record: StoredPage,
    /// How it is laid out.
    pub layout: Layout,
    /// The pages under it, in order.
    pub children: Vec<i32>,
    /// What it sells, in order.
    pub offers: Vec<i32>,
    /// The same in the order the emulator looks through it.
    pub(super) unsorted: Vec<i32>,
    /// By which numbers a client finds what it sells.
    pub finds: Vec<i32>,
}

impl Page {
    /// Whether somebody of this rank may open it. Who sees the numbers of pages opens those that are
    /// shut as well.
    #[must_use]
    pub const fn opens_for(&self, rank: i32, sees_numbers: bool) -> bool {
        self.record.min_rank <= rank && (self.record.is_enabled || sees_numbers)
    }

    /// Whether what is on it is for somebody of this rank, who is in the club or not.
    #[must_use]
    pub const fn serves(&self, rank: i32, is_in_club: bool) -> bool {
        self.record.is_enabled
            && self.record.min_rank <= rank
            && (!self.record.is_for_the_club || is_in_club)
    }

    /// The offer the emulator comes by first on it.
    #[must_use]
    pub fn looks_first_at(&self) -> Option<i32> {
        self.unsorted.first().copied()
    }

    /// Whether what is on it is a whole room.
    #[must_use]
    pub fn sells_room(&self) -> bool {
        self.layout.name == ROOM
    }

    /// The window with offers of a club that it is, if it is one.
    #[must_use]
    pub fn sells_plans(&self) -> Option<i32> {
        crate::club::window::on(self.layout.name)
    }

    /// Whether it has the gifts that the club gives, which are not for sale.
    #[must_use]
    pub fn has_club_gifts(&self) -> bool {
        self.layout.name == "club_gifts"
    }

    /// Whether what is on it is bought like anything else. The club's own pages, gifts for it and
    /// whole rooms are not.
    #[must_use]
    pub fn sells_offers(&self) -> bool {
        !matches!(
            self.layout.name,
            "club_gifts"
                | "club_buy"
                | "vip_buy"
                | "loyalty_vip_buy"
                | "builders_club_frontpage"
                | "builders_club_addons"
                | "builders_club_loyalty"
                | "room_bundle"
        )
    }

    /// Whether somebody is shown that it is there, who asks for this mode.
    #[must_use]
    pub fn is_listed_for(&self, rank: i32, is_in_club: bool, mode: Mode) -> bool {
        self.record.is_visible
            && self.record.min_rank <= rank
            && (!self.record.is_for_the_club || is_in_club)
            && (mode == Mode::Builders || self.record.mode.suits(mode))
    }
}
