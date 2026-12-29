//! What a variable is, drawn beside whoever has it.
//!
//! An extra that lies with the box that makes the variable says [what that looks like](Gauge) and who sees it. There are
//! bars, badges and plain numbers, and the client draws all of them: it is told of each extra as a [face](Face), and then of
//! everything the variable is for somebody as a [reading](Reading) of that.

pub(crate) mod packet;
mod style;

use std::collections::BTreeMap;

pub(crate) use packet::{Reading, Shown};
use style::{LEVEL_WITH_BAR, Style, has_segments, styles};

use super::kind::GaugeKind;
use super::variable::{Holder, Standing, Variable};
use crate::furniture::{ItemId, TeamColour};

/// What is said of a gauge beside its numbers: a word for what, and the word for that.
pub(crate) type Notes = BTreeMap<&'static str, String>;

/// The colours that depend on whoever has the variable: on their level, and on their team.
const BY_LEVEL: i32 = 1_001;
const BY_TEAM: i32 = 1_002;

/// The colour of a team as clients draw it.
const fn drawn(team: TeamColour) -> &'static str {
    match team {
        TeamColour::Red => "#df291e",
        TeamColour::Green => "#36b24a",
        TeamColour::Blue => "#3b7de3",
        TeamColour::Yellow => "#ffd83d",
    }
}

/// The greatest number where there is none.
const USUAL_MOST: i32 = 100;

/// Who sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Audience {
    /// Whoever has the variable, and nobody else.
    #[default]
    Oneself,
    /// Whoever is on their team as well.
    Team,
    /// Everybody.
    Everybody,
    /// Whoever has some variable.
    Having,
    /// Whoever has it with some number.
    HavingNumber,
}

impl Audience {
    /// The one of the number nearest to this.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            ..=0 => Self::Oneself,
            1 => Self::Team,
            2 => Self::Everybody,
            3 => Self::Having,
            _ => Self::HavingNumber,
        }
    }

    /// The number it is known by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Oneself => 0,
            Self::Team => 1,
            Self::Everybody => 2,
            Self::Having => 3,
            Self::HavingNumber => 4,
        }
    }
}

/// When it is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Showing {
    /// Always.
    #[default]
    Always,
    /// For some time after something has become of the variable.
    Changed,
    /// When somebody points at it.
    Pointed,
}

impl Showing {
    /// The one of the number nearest to this.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            ..=0 => Self::Always,
            1 => Self::Changed,
            _ => Self::Pointed,
        }
    }

    /// The number it is known by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Always => 0,
            Self::Changed => 1,
            Self::Pointed => 2,
        }
    }
}

/// One of the two numbers a gauge goes from and to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bound {
    /// What it is unless a variable says so.
    pub number: i32,
    /// Whether one does.
    pub is_variable: bool,
    /// Whether it is the room's, and not that of whoever has the variable that is shown.
    pub is_of_room: bool,
    /// Which it is. This is remembered either way.
    pub variable: Option<ItemId>,
}

/// How a gauge looks, by the numbers the client knows all that by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looks {
    /// Which of the styles there are for its kind.
    pub style: i32,
    /// The colour, or -1 for that of the style.
    pub color: i32,
    /// How wide it is.
    pub width: i32,
    /// The way it is painted, if the style leaves a choice.
    pub painter: i32,
    /// In how many pieces it is, where it can be. There are none if it is in one.
    pub segments: i32,
    /// Something only some kinds have: the bar beside a level, and the side a picture is on.
    pub special: i32,
}

/// What an extra is set to that shows a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gauge {
    /// What sort of gauge it is.
    pub kind: GaugeKind,
    /// Whether it is about people or about furniture.
    pub of: Holder,
    /// Who sees it.
    pub audience: Audience,
    /// The variable they have to have for that, and which number that has to be.
    pub admits: (Option<ItemId>, i32),
    /// When it is seen.
    pub showing: Showing,
    /// What has to become of the variable for that, with a bit for each.
    pub moments: i32,
    /// Whether it is seen as well when somebody points at it.
    pub is_pointed_at: bool,
    /// For how long, in thousandths of a second.
    pub time: i32,
    /// How it looks.
    pub looks: Looks,
    /// What it goes from.
    pub least: Bound,
    /// What it goes to.
    pub most: Bound,
    /// Its place among the others beside the same thing.
    pub order: i32,
    /// The picture beside it, if there is one by that name.
    pub icon: String,
}

impl Gauge {
    /// What has to become of a variable unless somebody says otherwise: something gets it, or it is more or less than it was.
    pub const USUAL_MOMENTS: i32 = 0b111;

    /// The longest name of a picture.
    const LONGEST_ICON: usize = 32;

    /// What one is set to that nobody has set.
    #[must_use]
    pub fn unset(kind: GaugeKind) -> Self {
        Self {
            kind,
            of: Holder::User,
            audience: Audience::Everybody,
            admits: (None, 0),
            showing: Showing::Always,
            moments: Self::USUAL_MOMENTS,
            is_pointed_at: false,
            time: 3_000,
            looks: Looks {
                style: 0,
                color: -1,
                width: 2,
                painter: 0,
                segments: 0,
                special: 0,
            },
            least: Bound::default(),
            most: Bound {
                number: USUAL_MOST,
                ..Bound::default()
            },
            order: 0,
            icon: String::new(),
        }
    }

    /// The same with numbers there can be.
    #[must_use]
    pub fn settled(self) -> Self {
        let looks = self.looks;
        let last_style = i32::try_from(styles(self.kind).len()).unwrap_or(i32::MAX) - 1;
        let color = match looks.color {
            BY_LEVEL | BY_TEAM => looks.color,
            color => color.clamp(-1, 1_000),
        };
        Self {
            moments: self.moments.clamp(0, 15),
            time: self.time.clamp(1_500, 20_000),
            looks: Looks {
                style: looks.style.clamp(0, last_style),
                color,
                width: looks.width.clamp(-1, 100),
                painter: looks.painter.clamp(-1, 201),
                segments: looks.segments.clamp(0, 100),
                special: looks.special,
            },
            icon: Self::icon(&self.icon),
            ..self
        }
    }

    /// The name of a picture, if there is one like that.
    fn icon(name: &str) -> String {
        let name = name.trim_matches(|character| character <= ' ');
        let name = super::letters::cut(name, Self::LONGEST_ICON);
        if style::is_icon(&name) {
            name
        } else {
            String::new()
        }
    }

    /// Whether it goes from one number to another. A badge goes by levels, and a number by nothing.
    pub(crate) const fn has_bounds(&self) -> bool {
        !matches!(self.kind, GaugeKind::Level | GaugeKind::Number)
    }

    /// Whether it goes by how far whoever has the variable has got with it.
    pub(crate) const fn goes_by_levels(&self) -> bool {
        matches!(self.kind, GaugeKind::Level)
    }

    /// Who sees it. Furniture is not on its own, nor on any team.
    pub(crate) const fn seen_by(&self) -> Audience {
        match (self.of, self.audience) {
            (Holder::Furni, Audience::Oneself | Audience::Team) => Audience::Everybody,
            (_, audience) => audience,
        }
    }

    /// The style it has.
    fn style(&self) -> &'static Style {
        let styles = styles(self.kind);
        let chosen = usize::try_from(self.looks.style).ok();
        let chosen = chosen.and_then(|index| styles.get(index));
        chosen.or_else(|| styles.first()).unwrap_or(&Style::PLAIN)
    }

    /// The numbers it goes from and to unless a variable says otherwise. The second is always the greater.
    pub(crate) fn bounds(&self) -> (i64, i64) {
        if !self.has_bounds() {
            return (0, USUAL_MOST.into());
        }
        let (least, most) = (i64::from(self.least.number), i64::from(self.most.number));
        let most = if most > least {
            most
        } else {
            (least + 1).max(USUAL_MOST.into())
        };
        (least, most)
    }

    /// The way the bar of a level is painted. A badge without one has the same as the smallest.
    const fn bar(&self, painter: i32) -> i32 {
        match (painter, self.looks.special) {
            (LEVEL_WITH_BAR, bar @ (style::BLOCKS | style::STRIPES | style::ARROWS)) => bar,
            (LEVEL_WITH_BAR, _) => style::BLOCKS,
            _ => style::SMALL,
        }
    }

    /// What the client is told of it.
    pub(crate) fn face(&self, id: ItemId) -> Face {
        let style = self.style();
        let painter = style.painter(self.looks.painter);
        let mut notes: Notes = style
            .notes
            .iter()
            .map(|&(what, word)| (what, word.to_owned()))
            .collect();
        let mut divided = painter;
        match self.kind {
            GaugeKind::Level => {
                divided = self.bar(painter);
                notes.insert("sub_renderer", divided.to_string());
            }
            GaugeKind::Number if !self.icon.is_empty() => {
                let side = match self.looks.special {
                    ..=0 => "left",
                    1 => "right",
                    _ => "double",
                };
                notes.insert("icon", self.icon.clone());
                notes.insert("icon_alignment", side.to_owned());
            }
            _ => {}
        }
        if self.looks.segments > 0 && has_segments(divided) {
            notes.insert("segments", self.looks.segments.to_string());
        }
        if self.order != 0 {
            notes.insert("stack_order", self.order.to_string());
        }
        Face {
            id,
            is_of_people: self.of != Holder::Furni,
            showing: self.showing,
            moments: self.moments,
            is_pointed_at: self.is_pointed_at || self.showing == Showing::Pointed,
            time: self.time,
            kind: self.kind,
            looks: Looks {
                painter,
                ..self.looks
            },
            bounds: self.bounds(),
            notes,
        }
    }

    /// What the client is told beside the number of somebody, if this is a badge how far they have got with it. One that has
    /// the colour of a level says that of the first where there are no levels, and one that has the colour of their team says
    /// which that is, if they are in one.
    pub(crate) fn notes(&self, standing: Option<Standing>, team: Option<TeamColour>) -> Notes {
        let is_badge = self.kind == GaugeKind::Level;
        let team = team.filter(|_| self.looks.color == BY_TEAM);
        let colour = team.map(|team| ("delegated_color", drawn(team).to_owned()));
        let mut notes: Notes = colour.into_iter().collect();
        if !is_badge && self.looks.color != BY_LEVEL {
            return notes;
        }
        let standing = standing.filter(|_| is_badge);
        let (level, highest) = standing.map_or((1, 1), |now| (now.level, now.highest));
        let is_highest = standing.is_some_and(|now| now.is_highest);
        notes.extend([
            ("current_level", level.to_string()),
            ("max_level", highest.to_string()),
            ("is_maxed", is_highest.to_string()),
        ]);
        notes
    }
}

/// What a client has to know of a gauge before anything is shown by it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Face {
    /// The extra it is of.
    id: ItemId,
    is_of_people: bool,
    showing: Showing,
    moments: i32,
    is_pointed_at: bool,
    time: i32,
    kind: GaugeKind,
    looks: Looks,
    bounds: (i64, i64),
    notes: Notes,
}

impl Gauge {
    /// The variables it goes by: those that say what it goes from and to, and the one whoever sees it has to have. Each is
    /// there with what has it.
    pub(in crate::furniture::wired) fn chosen(&self) -> [Option<(Holder, Variable)>; 3] {
        let by = |holder, id: Option<ItemId>| id.map(|id| (holder, Variable::Made(id)));
        let bound = |bound: &Bound| {
            let holder = if bound.is_of_room {
                Holder::Room
            } else {
                self.of
            };
            by(holder, bound.variable)
        };
        [
            bound(&self.least),
            bound(&self.most),
            by(Holder::User, self.admits.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_a_way_to_go() {
        let bounds = |least, most| {
            let mut gauge = Gauge::unset(GaugeKind::Progress);
            (gauge.least.number, gauge.most.number) = (least, most);
            gauge.bounds()
        };
        assert_eq!(bounds(0, 50), (0, 50));
        assert_eq!(bounds(-5, -5), (-5, 100));
        assert_eq!(bounds(100, 7), (100, 101));
        assert_eq!(bounds(i32::MAX, 0), (2_147_483_647, 2_147_483_648));
    }

    #[test]
    fn furniture_is_seen_by_everybody_or_by_those_who_have_something() {
        let mut gauge = Gauge::unset(GaugeKind::Health);
        gauge.audience = Audience::Oneself;
        assert_eq!(gauge.seen_by(), Audience::Oneself);
        gauge.of = Holder::Furni;
        assert_eq!(gauge.seen_by(), Audience::Everybody);
        gauge.audience = Audience::Having;
        assert_eq!(gauge.seen_by(), Audience::Having);
    }

    #[test]
    fn a_picture_that_there_is_none_of_is_left_out() {
        let icon = |name: &str| {
            let mut gauge = Gauge::unset(GaugeKind::Number);
            gauge.icon = name.to_owned();
            gauge.settled().icon
        };
        assert_eq!(icon(" misc_star "), "misc_star");
        assert_eq!(icon("moon"), "");
    }

    #[test]
    fn a_badge_is_painted_with_one_of_three_bars() {
        let bar = |style, special| {
            let mut gauge = Gauge::unset(GaugeKind::Level);
            (gauge.looks.style, gauge.looks.special) = (style, special);
            gauge.face(ItemId::new(1)).notes.remove("sub_renderer")
        };
        assert_eq!(bar(0, 4).as_deref(), Some("4"));
        assert_eq!(bar(0, 9).as_deref(), Some("2"));
        assert_eq!(bar(1, 4).as_deref(), Some("1"));
    }
}
