//! The styles there are for each kind of gauge, and the pictures.
//!
//! The client has the same table, and looks a style up in it by the kind and the number. The words are the client's.

use super::GaugeKind;

/// The ways things are painted that matter here.
const PLAIN: i32 = 0;
pub(super) const SMALL: i32 = 1;
pub(super) const BLOCKS: i32 = 2;
pub(super) const STRIPES: i32 = 3;
pub(super) const ARROWS: i32 = 4;
const HEARTS: i32 = 10;
const HEALTH_BAR: i32 = 11;
const HEALTH_CROSS: i32 = 12;
const THERMOMETER: i32 = 13;
pub(super) const LEVEL_WITH_BAR: i32 = 20;
const LEVEL_IN_WORDS: i32 = 21;
const BOSS: i32 = 100;
const DESIGNED: i32 = 200;
const FROZEN: i32 = 201;

/// A style.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Style {
    /// The ways it can be painted, the first of which is the usual one.
    painters: &'static [i32],
    /// What the client has to know to paint it.
    pub(super) notes: &'static [(&'static str, &'static str)],
}

impl Style {
    /// One with nothing to it.
    pub(super) const PLAIN: Self = Self::of(&[PLAIN], &[]);

    const fn of(painters: &'static [i32], notes: &'static [(&'static str, &'static str)]) -> Self {
        Self { painters, notes }
    }

    /// The way it is painted if this one is asked for.
    pub(super) fn painter(&self, asked: i32) -> i32 {
        if self.painters.contains(&asked) {
            asked
        } else {
            self.painters.first().copied().unwrap_or(PLAIN)
        }
    }
}

const HEALTH: &[Style] = &[
    Style::of(&[HEARTS], &[("icon", "misc_heart")]),
    Style::of(&[HEALTH_CROSS], &[]),
    Style::of(&[THERMOMETER], &[]),
    Style::of(&[HEALTH_BAR], &[]),
];

const PROGRESS: &[Style] = &[
    Style::PLAIN,
    Style::of(&[BLOCKS], &[]),
    Style::of(&[STRIPES], &[]),
    Style::of(&[ARROWS], &[]),
    Style::of(&[SMALL], &[]),
];

const LEVEL: &[Style] = &[
    Style::of(&[LEVEL_WITH_BAR], &[]),
    Style::of(&[LEVEL_IN_WORDS], &[]),
];

/// A bar with a picture and a colour of its own, which may shine.
macro_rules! bar {
    ($icon:literal, $color:literal, $shines:literal) => {
        Style::of(
            BARS,
            &[("icon", $icon), ("color", $color), ("metallic", $shines)],
        )
    };
}

const BARS: &[i32] = &[BLOCKS, STRIPES, ARROWS];

const STATUS: &[Style] = &[
    bar!("energy", "#ffd83d", "false"),
    bar!("shield", "#4aa9f6", "false"),
    bar!("magic", "#8751d1", "false"),
    bar!("food", "#ff9f24", "false"),
    bar!("stamina", "#86d213", "false"),
    bar!("poison", "#8ddc35", "false"),
    bar!("mana", "#268fff", "false"),
    bar!("health", "#7dce35", "false"),
    bar!("gold", "#ffc83d", "true"),
    bar!("gems", "#416bdd", "true"),
    bar!("honor", "#fac384", "false"),
    bar!("reputation", "#ffd83d", "false"),
    bar!("cooldown", "#b8c3cc", "false"),
    bar!("timeleft", "#74b9e8", "false"),
    bar!("burning", "#ff5a1f", "false"),
    bar!("freezing", "#82cfff", "false"),
    // This one goes from red to green.
    Style::of(BARS, &[("icon", "battery")]),
    bar!("repairing", "#c9c5b8", "true"),
    bar!("stealth", "#6254a8", "false"),
    bar!("upgrading", "#6bdc34", "false"),
    bar!("star_power", "#ffd900", "true"),
    bar!("droplet", "#4aabf5", "false"),
    bar!("xmas26.tree", "#368349", "false"),
    bar!("xmas26.snowball", "#acdafa", "false"),
];

const BOSSES: &[Style] = &[
    Style::of(
        &[BOSS],
        &[("icon", "misc_skull"), ("icon_alignment", "double")],
    ),
    Style::of(&[BOSS], &[]),
    Style::of(
        &[BOSS],
        &[
            ("icon", "xmas26.snowman"),
            ("icon_alignment", "double"),
            ("color", "#3C5B92"),
            ("metallic", "true"),
        ],
    ),
];

const NUMBERS: &[Style] = &[
    Style::of(&[FROZEN], &[("design", "freeze_style")]),
    Style::of(&[DESIGNED], &[("design", "shalimar")]),
    Style::of(&[DESIGNED], &[("design", "blocky")]),
];

/// The pictures there are to go with a number.
const ICONS: &[&str] = &[
    "battery",
    "burning",
    "cash",
    "cooldown",
    "droplet",
    "energy",
    "eye",
    "fish",
    "food",
    "freezing",
    "gems",
    "gold",
    "health",
    "honor",
    "magic",
    "mana",
    "poison",
    "repairing",
    "reputation",
    "shield",
    "stamina",
    "star_power",
    "stealth",
    "timeleft",
    "upgrading",
    "wooden_logs",
    "misc_heart",
    "misc_skull",
    "misc_star",
    "misc_coin",
    "ranch.aubergine",
    "ranch.carrot",
    "ranch.corn",
    "ranch.egg",
    "ranch.grape",
    "ranch.potato",
    "ranch.pumpkin",
    "ranch.sapling",
    "ranch.tomato",
    "ranch.wheat",
    "xmas26.bauble_red",
    "xmas26.bauble_blue",
    "xmas26.bauble_green",
    "xmas26.bauble_gold",
    "xmas26.bell",
    "xmas26.candycane",
    "xmas26.coal",
    "xmas26.cookie",
    "xmas26.gingerbreadman",
    "xmas26.ice_cube",
    "xmas26.key",
    "xmas26.list",
    "xmas26.present_green",
    "xmas26.present_red",
    "xmas26.present_blue",
    "xmas26.present_purple",
    "xmas26.present_pink",
    "xmas26.present_orange",
    "xmas26.present_gold",
    "xmas26.santahat",
    "xmas26.snowball",
    "xmas26.stocking",
    "xmas26.ticket_red",
    "xmas26.ticket_blue",
    "xmas26.ticket_orange",
    "xmas26.ticket_green",
    "xmas26.tree",
    "xmas26.snowman",
];

/// The styles there are for a kind, by their numbers.
pub(super) const fn styles(kind: GaugeKind) -> &'static [Style] {
    match kind {
        GaugeKind::Health => HEALTH,
        GaugeKind::Progress => PROGRESS,
        GaugeKind::Level => LEVEL,
        GaugeKind::Status => STATUS,
        GaugeKind::Boss => BOSSES,
        GaugeKind::Number => NUMBERS,
    }
}

/// Whether something painted like this is in as many pieces as one likes.
pub(super) const fn has_segments(painter: i32) -> bool {
    matches!(painter, BLOCKS | ARROWS | THERMOMETER)
}

/// Whether there is a picture of this name.
pub(super) fn is_icon(name: &str) -> bool {
    ICONS.contains(&name)
}
