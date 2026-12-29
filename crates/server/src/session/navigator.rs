//! What a client may ask of the navigator.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::navigator::older::Older;
use crate::navigator::{ListMode, Window, trimmed};

const OF_GROUP: Header = Header::new(39);
const WITH_RIGHTS: Header = Header::new(272);
const GO_TO: Header = Header::new(314);
const TAGS: Header = Header::new(826);
const OFFICIAL: Header = Header::new(1229);
const FRIENDS_HERE: Header = Header::new(1786);
const VISITED: Header = Header::new(2264);
const FRIENDS_OWN: Header = Header::new(2266);
const OWN: Header = Header::new(2277);
const FAVOURITES: Header = Header::new(2578);
const POPULAR: Header = Header::new(2758);
const BEST_LIKED: Header = Header::new(2939);
const NAMED: Header = Header::new(3943);
const BROWSE: Header = Header::new(249);
const UNFOLD_BLOCK: Header = Header::new(637);
const DRAW_BLOCK: Header = Header::new(1202);
const SUGGEST: Header = Header::new(1703);
const NAVIGATOR_WINDOW: Header = Header::new(1782);
const FOLD_BLOCK: Header = Header::new(1834);
const FORGET_SEARCH: Header = Header::new(1954);
const OPEN_NAVIGATOR: Header = Header::new(2110);
const HOP: Header = Header::new(3736);
const KEEP_SEARCH: Header = Header::new(2226);
const ROOM_CATEGORIES: Header = Header::new(3027);
const KEEP_WINDOW: Header = Header::new(3159);
const CATEGORY_PEOPLE: Header = Header::new(3782);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        BROWSE => Some(Duration::from_millis(200)),
        FORGET_SEARCH | NAMED => Some(Duration::from_millis(500)),
        KEEP_SEARCH | GO_TO => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Something a client asks of the navigator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigatorRequest {
    /// It wants all there is to know for its navigator, but for the rooms.
    Open,
    /// It wants to know where the window of its navigator is.
    ShowWindow,
    /// It wants to know what rooms can be put under.
    Categories,
    /// It wants to know how many people there are in the rooms of each category.
    CountPeople,
    /// Somebody opens a tab of the navigator, or looks for something in it.
    Browse {
        /// The tab.
        view: String,
        /// What was typed, or nothing.
        text: String,
    },
    /// Somebody has moved the window of their navigator.
    KeepWindow(Window),
    /// Somebody wants a block of the navigator drawn like this.
    DrawBlock(String, ListMode),
    /// Somebody folds a block of the navigator up, or opens it again.
    FoldBlock(String, bool),
    /// Somebody wants to keep a search.
    KeepSearch {
        /// The tab.
        view: String,
        /// What was typed.
        text: String,
    },
    /// Somebody does not want to keep a search any longer.
    ForgetSearch(i32),
    /// Somebody wants the hotel to say where to go, and this is what kind of place they want.
    Suggest(String),
    /// Somebody wants to go to a room of this number or this name.
    GoTo(String),
    /// Somebody wants to go to any room the hotel has picked that is not full.
    Hop {
        /// The heading it is to be under, or 0 for any.
        heading: i32,
        /// The one they would rather go to than any other.
        home: i32,
    },
    /// It wants one list of rooms, as older clients do.
    List(Older),
}

impl NavigatorRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            OPEN_NAVIGATOR => Self::Open,
            NAVIGATOR_WINDOW => Self::ShowWindow,
            ROOM_CATEGORIES => Self::Categories,
            CATEGORY_PEOPLE => Self::CountPeople,
            BROWSE => Self::Browse {
                view: body.read_string()?.into_owned(),
                text: body.read_string()?.into_owned(),
            },
            // How it shows what it finds follows, which nobody has a use for.
            KEEP_WINDOW => Self::KeepWindow(Window {
                x: body.read_i32()?,
                y: body.read_i32()?,
                width: body.read_i32()?,
                height: body.read_i32()?,
                shows_searches: body.read_bool()?,
            }),
            DRAW_BLOCK => Self::DrawBlock(
                body.read_string()?.into_owned(),
                if body.read_i32()? == 1 {
                    ListMode::Thumbnails
                } else {
                    ListMode::List
                },
            ),
            FOLD_BLOCK => Self::FoldBlock(body.read_string()?.into_owned(), true),
            UNFOLD_BLOCK => Self::FoldBlock(body.read_string()?.into_owned(), false),
            KEEP_SEARCH => Self::KeepSearch {
                view: trimmed(&body.read_string()?).to_owned(),
                text: trimmed(&body.read_string()?).to_owned(),
            },
            FORGET_SEARCH => Self::ForgetSearch(body.read_i32()?),
            SUGGEST => Self::Suggest(body.read_string()?.into_owned()),
            GO_TO => Self::GoTo(body.read_string()?.into_owned()),
            HOP => Self::Hop {
                heading: body.read_i32()?,
                home: body.read_i32()?,
            },
            OF_GROUP => Self::List(Older::OfGroup),
            WITH_RIGHTS => Self::List(Older::WithRights),
            TAGS => Self::List(Older::Tags),
            FRIENDS_HERE => Self::List(Older::FriendsHere),
            VISITED => Self::List(Older::Visited),
            FRIENDS_OWN => Self::List(Older::FriendsOwn),
            OWN => Self::List(Older::Own),
            FAVOURITES => Self::List(Older::Favourites),
            NAMED => Self::List(Older::Named(body.read_string()?.into_owned())),
            // Which advertisement is to go with these follows.
            OFFICIAL => {
                body.read_i32()?;
                Self::List(Older::Official)
            }
            BEST_LIKED => {
                body.read_i32()?;
                Self::List(Older::BestLiked)
            }
            POPULAR => {
                body.read_string()?;
                body.read_i32()?;
                Self::List(Older::Popular)
            }
            _ => return Ok(None),
        }))
    }
}
