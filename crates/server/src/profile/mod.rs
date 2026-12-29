//! What others see of somebody in the window about them, and what somebody picks for behind themselves there.

pub mod packet;
pub mod records;
pub(crate) mod table;

use std::collections::HashMap;

use polaris_game::room::profile::{Backdrop, NameStyle, Pose};

use crate::account::Account;
use crate::guild::Guild;
use crate::house::Settings;

/// The highest number of anything there is to pick.
const HIGHEST: i32 = 9999;
/// A client that sends this wants what it had.
const KEEP: i32 = -1;
/// With this above it a colour is somebody's own, and not one that can be picked.
const OWN_COLOUR: i32 = 0x100_0000;
/// How far somebody can stand from the middle of their picture.
const FARTHEST: i32 = 16;
/// How many points for achievements each level takes.
const LEVELS: [i32; 20] = [
    0, 50, 150, 300, 500, 800, 1200, 1700, 2300, 3000, 4000, 5000, 6500, 8000, 10000, 12500, 15000,
    20000, 25000, 30000,
];

/// Which parts of the window the hotel has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileCare {
    /// Pictures that people upload.
    pub has_pictures: bool,
    /// A banner on top.
    pub has_banners: bool,
    /// A colour of their own.
    pub has_colours: bool,
}

impl Default for ProfileCare {
    fn default() -> Self {
        Self {
            has_pictures: true,
            has_banners: true,
            has_colours: true,
        }
    }
}

impl ProfileCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        Self {
            has_pictures: settings.flag("profile.images.enabled", true),
            has_banners: settings.flag("profile.banner.enabled", true),
            has_colours: settings.flag("profile.theme.enabled", true),
        }
    }

    /// The same, as the client counts it.
    #[must_use]
    pub fn parts(self) -> i32 {
        i32::from(self.has_banners)
            + 2 * i32::from(self.has_pictures)
            + 4 * i32::from(self.has_colours)
    }
}

/// What only the window about somebody has, and not a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flourish {
    /// The banner on top, or 0.
    pub banner: i32,
    /// The colour of it all, or 0.
    pub accent: i32,
}

/// Everything somebody picks for their picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Setting {
    /// What is around them.
    pub backdrop: Backdrop,
    /// What is around that.
    pub flourish: Flourish,
    /// How they stand.
    pub pose: Pose,
}

/// What a client asks to have, as it was sent. A client that is older leaves some of it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Choice {
    /// The background, the stand, the overlay, the card and the border.
    pub backdrop: [i32; 5],
    /// The banner.
    pub banner: Option<i32>,
    /// The colour.
    pub accent: Option<i32>,
    /// The direction, and how far to the right and down.
    pub pose: Option<[i32; 3]>,
}

/// Something that can be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// Behind the avatar.
    Background,
    /// Under its feet.
    Stand,
    /// In front of it.
    Overlay,
    /// Behind the whole card.
    Card,
    /// Around it.
    Border,
    /// On top of the window.
    Banner,
    /// The colour of the window.
    Accent,
}

impl Part {
    /// All of them.
    pub const ALL: [Self; 7] = [
        Self::Background,
        Self::Stand,
        Self::Overlay,
        Self::Card,
        Self::Border,
        Self::Banner,
        Self::Accent,
    ];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Stand => "stand",
            Self::Overlay => "overlay",
            Self::Card => "card",
            Self::Border => "border",
            Self::Banner => "banner",
            Self::Accent => "accent",
        }
    }

    /// The one with this name in the database.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let mut parts = Self::ALL.into_iter();
        parts.find(|part| part.name().eq_ignore_ascii_case(name))
    }
}

/// Who may pick something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reserve {
    /// The number their rank has at least.
    pub rank: i32,
    /// Only those in the club.
    pub is_for_club: bool,
    /// Only ambassadors.
    pub is_for_ambassadors: bool,
}

/// Whoever picks something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chooser {
    /// The number of their rank.
    pub rank: i32,
    /// Whether they are in the club.
    pub is_in_club: bool,
    /// Whether they are an ambassador.
    pub is_ambassador: bool,
}

/// All there is to pick. When there is nothing, anything can be.
#[derive(Debug, Clone, Default)]
pub struct Gallery(HashMap<(Part, i32), Reserve>);

impl Gallery {
    /// One with this in it.
    #[must_use]
    pub fn new(parts: impl IntoIterator<Item = ((Part, i32), Reserve)>) -> Self {
        Self(parts.into_iter().collect())
    }

    /// Whether there is nothing in it.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The numbers there are of a part, the lowest first.
    #[must_use]
    pub fn of(&self, part: Part) -> Vec<i32> {
        let all = self.0.keys().filter(|(other, _)| *other == part);
        let mut numbers: Vec<i32> = all.map(|&(_, number)| number).collect();
        numbers.sort_unstable();
        numbers
    }

    /// Whether somebody may pick this.
    #[must_use]
    pub fn allows(&self, chooser: Chooser, part: Part, number: i32) -> bool {
        self.refuses(chooser, part, number).is_none()
    }

    /// Why somebody may not pick this, as the client knows it, if they may not.
    #[must_use]
    pub fn refuses(&self, chooser: Chooser, part: Part, number: i32) -> Option<&'static str> {
        if number == 0 || self.0.is_empty() {
            return None;
        }
        let Some(reserve) = self.0.get(&(part, number)) else {
            return Some("unknown");
        };
        if reserve.is_for_club && !chooser.is_in_club {
            Some("hc")
        } else if reserve.is_for_ambassadors && !chooser.is_ambassador {
            Some("ambassador")
        } else {
            (chooser.rank < reserve.rank).then_some("rank")
        }
    }
}

/// What it comes to when somebody who has `now` asks for something else.
#[must_use]
pub fn settle(
    choice: Choice,
    now: Setting,
    gallery: &Gallery,
    chooser: Chooser,
    house: ProfileCare,
) -> Setting {
    let known = |number: i32| {
        if (0..=HIGHEST).contains(&number) {
            number
        } else {
            0
        }
    };
    let pick = |part, asked, had| {
        if gallery.allows(chooser, part, asked) {
            asked
        } else {
            had
        }
    };
    let [background, stand, overlay, card, border] = choice.backdrop.map(known);
    let or_as_it_was = |asked: Option<i32>, is_on: bool, had: i32| match asked {
        Some(asked) if asked != KEEP && is_on => known(asked),
        _ => had,
    };
    let is_own = |colour: &i32| house.has_colours && colour & !0xFF_FFFF == OWN_COLOUR;
    let banner = or_as_it_was(choice.banner, house.has_banners, now.flourish.banner);
    let accent = or_as_it_was(choice.accent, house.has_colours, now.flourish.accent);
    let near = |offset: i32| offset.clamp(-FARTHEST, FARTHEST);
    let had = now.backdrop;
    Setting {
        backdrop: Backdrop {
            background: pick(Part::Background, background, had.background),
            stand: pick(Part::Stand, stand, had.stand),
            overlay: pick(Part::Overlay, overlay, had.overlay),
            card: pick(Part::Card, card, had.card),
            border: pick(Part::Border, border, had.border),
        },
        flourish: Flourish {
            banner: pick(Part::Banner, banner, now.flourish.banner),
            accent: choice
                .accent
                .filter(is_own)
                .unwrap_or_else(|| pick(Part::Accent, accent, now.flourish.accent)),
        },
        pose: match choice.pose {
            Some([direction, right, down]) if direction != KEEP => Pose {
                direction: if (0..=7).contains(&direction) {
                    direction
                } else {
                    now.pose.direction
                },
                offset_x: near(right),
                offset_y: near(down),
            },
            _ => now.pose,
        },
    }
}

/// How somebody stands who is written down so: one that cannot be is as usual.
#[must_use]
pub fn stood([direction, right, down]: [i32; 3]) -> Pose {
    let usual = Pose::default().direction;
    Pose {
        direction: if (0..=7).contains(&direction) {
            direction
        } else {
            usual
        },
        offset_x: right.clamp(-FARTHEST, FARTHEST),
        offset_y: down.clamp(-FARTHEST, FARTHEST),
    }
}

/// Whether somebody is seen to be in the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seen {
    /// They are not there.
    #[default]
    Away,
    /// They are.
    Here,
    /// They are, and nobody is to know.
    Hidden,
}

/// Everything the window about somebody says.
#[derive(Debug, Clone, Default)]
pub struct Portrait {
    /// Who.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// What they look like.
    pub figure: String,
    /// What they say of themselves.
    pub motto: String,
    /// When they first came, in seconds since 1970.
    pub joined: i64,
    /// Their points for achievements.
    pub score: i32,
    /// Whether others see only the outline of it.
    pub is_hidden: bool,
    /// How many friends they have.
    pub friends: i32,
    /// Whether whoever looks has asked to be their friend.
    pub is_asked: bool,
    /// Whether they are there.
    pub seen: Seen,
    /// The groups they are in, in the order they are shown.
    pub guilds: Vec<Guild>,
    /// The group they show, if they are there.
    pub shown_guild: Option<i32>,
    /// When they were last there before.
    pub last_here: i64,
    /// What is around them.
    pub setting: Setting,
    /// What their name is dressed up with.
    pub name_style: NameStyle,
    /// How many different badges they have.
    pub badges: i32,
    /// The file of the banner and of the background they have uploaded.
    pub pictures: [String; 2],
    /// The background they have mixed themselves.
    pub mixture: String,
}

impl Portrait {
    /// Puts in what the hotel itself knows of somebody who is there.
    pub fn meet(&mut self, account: &Account) {
        self.name.clone_from(&account.name);
        self.figure.clone_from(&account.figure);
        self.motto.clone_from(&account.motto);
        self.score = account.achievement_score;
        let privacy = account.preferences.privacy;
        self.is_hidden = privacy.hides_profile;
        self.friends = i32::try_from(account.friends.friends.len()).unwrap_or(i32::MAX);
        self.seen = if privacy.hides_online {
            Seen::Hidden
        } else {
            Seen::Here
        };
        // The other way round than the groups are kept.
        let place = |guild: &Guild| account.guilds.iter().rev().position(|&id| id == guild.id);
        self.guilds.retain(|guild| place(guild).is_some());
        self.guilds.sort_by_key(place);
        self.shown_guild = Some(account.shown_guild());
        self.last_here = account.last_here;
        self.setting = account.setting();
        self.name_style = account.name_style.clone();
    }
}

/// The level somebody has with so many points, and how many the next one takes.
#[must_use]
pub fn level(score: i32) -> (i32, i32) {
    let reached = LEVELS.iter().take_while(|&&points| score >= points).count();
    let next = LEVELS.get(reached).copied().unwrap_or(score);
    (i32::try_from(reached).unwrap_or(i32::MAX), next)
}

/// Friends of somebody that they feel the same about, as the window about them says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bond {
    /// What they are to them: 1 is a heart, 2 a smile and 3 a skull.
    pub relation: i32,
    /// Which friend.
    pub friend: i32,
    /// Their name.
    pub name: String,
    /// What they look like.
    pub figure: String,
}
