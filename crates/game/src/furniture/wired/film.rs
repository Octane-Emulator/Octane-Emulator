//! What boxes are set to that take hold of what people see of a room, and show it around as in a film.

use super::letters::{cut, length};
use super::source::{FurniSource, Picks, UserSource};
use super::variable::{Holder, Operation, Subject, Variable};
use crate::furniture::ItemId;

/// What an effect does with the view of some people, or shows them on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Film {
    /// The people. Bots and pets see nothing.
    pub viewers: UserSource,
    /// The furniture that was picked, whatever the box goes by.
    pub picks: Vec<ItemId>,
    /// What was picked as the second lot, where there are two.
    pub second_picks: Vec<ItemId>,
    /// What it does.
    pub shot: Shot,
}

/// What is done with the view of somebody, or shown on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shot {
    /// It is taken hold of.
    Take(Guidance),
    /// They have it back.
    GiveBack {
        /// How many thousandths of a second it takes to be as large as it was.
        time: u16,
        /// Whether everything that is shown on it ends as well.
        ends_all: bool,
    },
    /// It shakes.
    Shake {
        /// For so many thousandths of a second.
        time: u16,
        /// How far, in dots.
        strength: u8,
    },
    /// It moves to something.
    Move {
        /// In so many thousandths of a second.
        time: u16,
        /// How it sets off and arrives, by the client's number.
        easing: u8,
        /// Where to.
        to: Focus,
    },
    /// It goes along with something from then on.
    Follow(Focus),
    /// It comes nearer, or goes further away.
    Zoom {
        /// In so many thousandths of a second.
        time: u16,
        /// How large everything is then, in hundredths.
        size: u16,
    },
    /// It is coloured or blurred for a while.
    Tint(Tint),
    /// It gets dark, but for some spot.
    Darken(Box<Darkness>),
    /// Something or somebody says something on it, in a large bubble.
    Speak(Box<Speech>),
    /// Those bubbles of something or somebody go away.
    Silence(Focus),
}

/// The sorts of such effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotKind {
    /// The view is taken hold of.
    Take,
    /// People have it back.
    GiveBack,
    /// It shakes.
    Shake,
    /// It moves.
    Move,
    /// It goes along with something.
    Follow,
    /// It comes nearer.
    Zoom,
    /// It is coloured.
    Tint,
    /// It gets dark.
    Darken,
    /// Somebody says something on it.
    Speak,
    /// They do not any more.
    Silence,
}

/// What somebody can still do whose view is shown around.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a box to tick, and any goes with any"
)]
pub struct Guidance {
    /// Whether they walk by clicking.
    pub may_walk: bool,
    /// Whether they have the line they type in. Without the bubbles there is none.
    pub keeps_chat: bool,
    /// Whether they come nearer by themselves.
    pub may_zoom: bool,
    /// How large everything is, in hundredths.
    pub size: u16,
    /// How many thousandths of a second it takes to get to that, and back if they skip it.
    pub time: u16,
    /// Whether they use furniture.
    pub may_use: bool,
    /// Whether they skip all of it.
    pub may_skip: bool,
    /// Whether they see what is said in the room.
    pub keeps_bubbles: bool,
    /// Whether they click people.
    pub may_click_people: bool,
    /// Whether they click furniture.
    pub may_click_furniture: bool,
}

/// A colour or something else that lies over the view for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tint {
    /// Which, by the client's number.
    pub what: u8,
    /// For how many thousandths of a second. Some stay for good if it is none.
    pub time: u16,
    /// How strong it is, in hundredths. With none it goes away.
    pub strength: u8,
    /// Whether the view shakes as well.
    pub shakes: bool,
}

/// What the view goes to, or who says something on it: furniture or somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Focus {
    /// Whether it is somebody.
    pub is_somebody: bool,
    /// Where the furniture comes from.
    pub furni: FurniSource,
    /// Where the people do.
    pub users: UserSource,
}

/// A number that a box has by itself, or that a variable is for something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Measure {
    /// Whether it goes by the variable.
    pub is_variable: bool,
    /// The number if it does not.
    pub number: i32,
    /// The variable, which is remembered either way.
    pub variable: Option<Variable>,
    /// What has it.
    pub holder: Holder,
    /// Where the furniture comes from that does.
    pub furni: FurniSource,
    /// Where the people do.
    pub users: UserSource,
}

/// How dark it gets, and what stays light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Darkness {
    /// Whether it gets light again instead.
    pub is_over: bool,
    /// How dark it is, in hundredths.
    pub amount: Measure,
    /// How large the spot is, in squares.
    pub radius: Measure,
    /// The shape of the spot, by the client's number.
    pub shape: u8,
    /// How soft its edge is, by the same.
    pub edge: u8,
    /// Whether it gets dark slowly.
    pub is_slow: bool,
    /// What the spot is on.
    pub spot: Focus,
}

/// What something or somebody says in a large bubble.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a box to tick, and any goes with any"
)]
pub struct Speech {
    /// What they say.
    pub text: String,
    /// Who does.
    pub speakers: Focus,
    /// Whether the bubble goes away by itself, and after how many thousandths of a second.
    pub closes: bool,
    /// After how many.
    pub closes_after: u16,
    /// Whether it is written one letter after the other.
    pub is_gradual: bool,
    /// Whether there is a button to go on with, and after how many thousandths of a second.
    pub goes_on: bool,
    /// After how many.
    pub goes_on_after: u16,
    /// Whether it is on the right, and not on the left.
    pub is_right: bool,
    /// For which [endings](Ending) a variable of whoever sees it changes, together.
    pub endings: u8,
    /// That variable.
    pub variable: Option<Variable>,
    /// What is done with its number.
    pub operation: Operation,
    /// The number that is done with, as it is when the bubble ends.
    pub by: Measure,
}

/// How such a bubble comes to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Somebody has gone on.
    Next,
    /// Its time was over.
    Timeout,
    /// The same speaker has said something else.
    Replaced,
    /// Wired has closed it.
    Closed,
    /// Whoever has said it is not there any more.
    SpeakerGone,
}

/// Why a box about the view could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilmFault {
    /// It cannot wait for less than half a second.
    Delay,
    /// More is said than there is room for.
    TooMuchText,
    /// It has too many lines.
    TooManyLines,
    /// A variable is missing, or is none that can be changed.
    NoVariable,
}

impl Ending {
    /// All of them together.
    pub const ALL: u8 = 0b1_1111;

    /// The number that stands for it among several.
    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::Next => 1,
            Self::Timeout => 1 << 1,
            Self::Replaced => 1 << 2,
            Self::Closed => 1 << 3,
            Self::SpeakerGone => 1 << 4,
        }
    }
}

impl FilmFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Delay => "Delay too long",
            Self::TooMuchText => "wiredfurni.error.too_much_text",
            Self::TooManyLines => "wiredfurni.error.too_many_newlines",
            Self::NoVariable => "wiredfurni.error.reference_not_found",
        }
    }
}

/// One of some numbers, or the usual one if there are fewer.
fn at(numbers: &[i32], usual: &[i32], index: usize) -> i32 {
    let number = numbers.get(index).or_else(|| usual.get(index));
    number.copied().unwrap_or_default()
}

fn within(number: i32, least: u16, most: u16) -> u16 {
    let number = number.clamp(least.into(), most.into());
    u16::try_from(number).unwrap_or(least)
}

fn small(number: i32, least: u8, most: u8) -> u8 {
    let number = number.clamp(least.into(), most.into());
    u8::try_from(number).unwrap_or(least)
}

impl ShotKind {
    /// The numbers the form of one starts with.
    pub(super) const fn usual(self) -> &'static [i32] {
        match self {
            Self::Take => &[0, 0, 0, 200, 800, 0, 0, 0, 0, 0],
            Self::GiveBack => &[800, 0],
            Self::Shake => &[1_000, 8],
            Self::Move => &[800, 1, 0],
            Self::Follow | Self::Silence => &[0],
            Self::Zoom => &[800, 200],
            Self::Tint => &[0, 1_000, 50, 0],
            Self::Darken => &[0, 0, 80, 0, 0, 3, 0, 0, 1, 0, 0],
            Self::Speak => &[0, 0, 4_000, 0, 0, 1_000, 0, 0, 0, 0, 0, 0],
        }
    }

    /// Whether there are two lots of furniture that can be picked for one.
    pub(super) const fn has_second_picks(self) -> bool {
        matches!(self, Self::Darken | Self::Speak)
    }
}

/// What such a box is made out of, be it from a form or as it was written down.
#[derive(Debug, Clone, Default)]
pub struct FilmParts<'a> {
    /// The numbers on its form. Those that are missing are as usual, and each is brought to where it makes sense.
    pub numbers: &'a [i32],
    /// Where furniture comes from, for each lot there is.
    pub furni: [FurniSource; 3],
    /// Where people come from: the viewers, and then for each other lot.
    pub users: [UserSource; 4],
    /// The variables that were chosen.
    pub variables: [Option<Variable>; 2],
    /// What is said.
    pub text: String,
}

impl Shot {
    /// The one of some kind that is made out of these.
    #[must_use]
    pub fn made(kind: ShotKind, parts: FilmParts<'_>) -> Self {
        let number = |index| at(parts.numbers, kind.usual(), index);
        let is_ticked = |index| number(index) != 0;
        let [_, users, ..] = parts.users;
        let focus = |index| Focus {
            is_somebody: is_ticked(index),
            furni: parts.furni[0],
            users,
        };
        match kind {
            ShotKind::Take => Self::Take(Guidance::of(&number)),
            ShotKind::GiveBack => Self::GiveBack {
                time: within(number(0), 0, Self::LONGEST),
                ends_all: is_ticked(1),
            },
            ShotKind::Shake => Self::Shake {
                time: within(number(0), 0, Self::LONGEST_SHOWN),
                strength: small(number(1), 1, 20),
            },
            ShotKind::Move => Self::Move {
                time: within(number(0), 100, Self::LONGEST),
                easing: match number(1) {
                    easing @ 1..=4 => small(easing, 1, 4),
                    _ => 1,
                },
                to: focus(2),
            },
            ShotKind::Follow => Self::Follow(focus(0)),
            ShotKind::Silence => Self::Silence(focus(0)),
            ShotKind::Zoom => Self::Zoom {
                time: within(number(0), 0, Self::LONGEST),
                size: Guidance::size(number(1)),
            },
            ShotKind::Tint => Self::Tint(Tint::of(&number)),
            ShotKind::Darken => Self::Darken(Box::new(Darkness::made(&number, parts))),
            ShotKind::Speak => Self::Speak(Box::new(Speech::made(&number, parts))),
        }
    }

    /// The longest the view takes to get somewhere, in thousandths of a second.
    const LONGEST: u16 = 20_000;
    /// The longest something is shown on it.
    const LONGEST_SHOWN: u16 = 60_000;

    /// Which sort it is.
    #[must_use]
    pub const fn kind(&self) -> ShotKind {
        match self {
            Self::Take(_) => ShotKind::Take,
            Self::GiveBack { .. } => ShotKind::GiveBack,
            Self::Shake { .. } => ShotKind::Shake,
            Self::Move { .. } => ShotKind::Move,
            Self::Follow(_) => ShotKind::Follow,
            Self::Zoom { .. } => ShotKind::Zoom,
            Self::Tint(_) => ShotKind::Tint,
            Self::Darken(_) => ShotKind::Darken,
            Self::Speak(_) => ShotKind::Speak,
            Self::Silence(_) => ShotKind::Silence,
        }
    }

    /// The numbers on its form.
    #[must_use]
    pub fn numbers(&self) -> Vec<i32> {
        match self {
            Self::Take(guidance) => guidance.numbers().to_vec(),
            Self::GiveBack { time, ends_all } => vec![(*time).into(), (*ends_all).into()],
            Self::Shake { time, strength } => vec![(*time).into(), (*strength).into()],
            Self::Move { time, easing, to } => {
                vec![(*time).into(), (*easing).into(), to.is_somebody.into()]
            }
            Self::Follow(focus) | Self::Silence(focus) => vec![focus.is_somebody.into()],
            Self::Zoom { time, size } => vec![(*time).into(), (*size).into()],
            Self::Tint(tint) => tint.numbers().to_vec(),
            Self::Darken(darkness) => darkness.numbers().to_vec(),
            Self::Speak(speech) => speech.numbers().to_vec(),
        }
    }

    /// Where the furniture of each lot comes from.
    #[must_use]
    pub fn furni(&self) -> Vec<FurniSource> {
        match self {
            Self::Move { to: focus, .. } | Self::Follow(focus) | Self::Silence(focus) => {
                vec![focus.furni]
            }
            Self::Darken(dark) => vec![dark.amount.furni, dark.radius.furni, dark.spot.furni],
            Self::Speak(speech) => vec![speech.speakers.furni, speech.by.furni],
            _ => Vec::new(),
        }
    }

    /// Where the people of each lot come from, but for the viewers.
    #[must_use]
    pub fn users(&self) -> Vec<UserSource> {
        match self {
            Self::Move { to: focus, .. } | Self::Follow(focus) | Self::Silence(focus) => {
                vec![focus.users]
            }
            Self::Darken(dark) => vec![dark.amount.users, dark.radius.users, dark.spot.users],
            Self::Speak(speech) => vec![speech.speakers.users, speech.by.users],
            _ => Vec::new(),
        }
    }

    /// The variables that were chosen, and what has each.
    #[must_use]
    pub fn variables(&self) -> [Option<(Holder, &Variable)>; 2] {
        match self {
            Self::Darken(dark) => [dark.amount.named(), dark.radius.named()],
            Self::Speak(speech) => {
                let changed = speech.variable.as_ref();
                [
                    changed.map(|variable| (Holder::User, variable)),
                    speech.by.named(),
                ]
            }
            _ => [None, None],
        }
    }

    /// What is said, if anything is.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Speak(speech) => &speech.text,
            _ => "",
        }
    }

    /// Whom or what it is about besides the viewers, without which it is nothing at all.
    const fn focus(&self) -> Option<Focus> {
        match self {
            Self::Move { to: focus, .. } | Self::Follow(focus) | Self::Silence(focus) => {
                Some(*focus)
            }
            Self::Speak(speech) => Some(speech.speakers),
            _ => None,
        }
    }
}

impl Film {
    /// The one that nobody has set yet.
    #[must_use]
    pub fn fresh(kind: ShotKind) -> Self {
        let furni = match kind {
            ShotKind::Darken => [
                FurniSource::Picked,
                FurniSource::SecondPicks,
                FurniSource::Picked,
            ],
            _ => [
                FurniSource::Picked,
                FurniSource::SecondPicks,
                FurniSource::Trigger,
            ],
        };
        let parts = FilmParts {
            furni,
            ..FilmParts::default()
        };
        Self {
            viewers: UserSource::Trigger,
            picks: Vec::new(),
            second_picks: Vec::new(),
            shot: Shot::made(kind, parts),
        }
    }

    /// The furniture from some source, of what was picked for that.
    #[must_use]
    pub fn furniture(&self, source: FurniSource) -> Picks {
        let items = match source {
            FurniSource::Picked => &self.picks,
            FurniSource::SecondPicks => &self.second_picks,
            _ => &Vec::new(),
        };
        Picks {
            source,
            items: items.clone(),
        }
    }

    /// What a number is taken from, if it goes by a variable that a box makes.
    #[must_use]
    pub fn subject(&self, of: &Measure) -> Option<Subject> {
        let variable = of.variable.clone();
        let is_made = matches!(variable, Some(Variable::Made(_)));
        is_made.then(|| Subject {
            variable,
            holder: of.holder,
            furni: self.furniture(of.furni),
            users: of.users,
            cell: None,
        })
    }

    pub(super) const fn needs_somebody(&self) -> bool {
        matches!(self.viewers, UserSource::Trigger)
            || matches!(
                self.shot.focus(),
                Some(Focus {
                    is_somebody: true,
                    users: UserSource::Trigger,
                    ..
                })
            )
    }

    pub(super) fn mentions(&self, id: ItemId) -> bool {
        self.picks.contains(&id) || self.second_picks.contains(&id)
    }

    pub(super) fn forget(&mut self, id: ItemId) {
        self.picks.retain(|item| *item != id);
        self.second_picks.retain(|item| *item != id);
    }
}

impl Guidance {
    /// The size nearest to a number that everything can be, in hundredths.
    fn size(number: i32) -> u16 {
        within(number, 50, 1_600)
    }

    fn of(number: &impl Fn(usize) -> i32) -> Self {
        let is_ticked = |index| number(index) != 0;
        let keeps_bubbles = is_ticked(7);
        Self {
            may_walk: is_ticked(0),
            keeps_chat: is_ticked(1) && keeps_bubbles,
            may_zoom: is_ticked(2),
            size: Self::size(number(3)),
            time: within(number(4), 0, Shot::LONGEST),
            may_use: is_ticked(5),
            may_skip: is_ticked(6),
            keeps_bubbles,
            may_click_people: is_ticked(8),
            may_click_furniture: is_ticked(9),
        }
    }

    /// Its numbers, as clients have them.
    #[must_use]
    pub fn numbers(self) -> [i32; 10] {
        [
            self.may_walk.into(),
            self.keeps_chat.into(),
            self.may_zoom.into(),
            self.size.into(),
            self.time.into(),
            self.may_use.into(),
            self.may_skip.into(),
            self.keeps_bubbles.into(),
            self.may_click_people.into(),
            self.may_click_furniture.into(),
        ]
    }

    /// Whether they say something in the room.
    #[must_use]
    pub const fn may_talk(self) -> bool {
        self.keeps_chat && self.keeps_bubbles
    }
}

impl Tint {
    /// The one that takes away all others.
    pub const CLEAR: u8 = 8;

    fn of(number: &impl Fn(usize) -> i32) -> Self {
        let what = match number(0) {
            what @ (0..=6 | 8 | 9) => small(what, 0, 9),
            _ => 0,
        };
        let stays = number(1) == 0 && matches!(what, 1 | 2 | 6 | 9);
        Self {
            what,
            time: if stays {
                0
            } else {
                within(number(1), 1_000, Shot::LONGEST_SHOWN)
            },
            strength: small(number(2), 0, 100),
            shakes: number(3) != 0,
        }
    }

    /// Its numbers, as clients have them.
    #[must_use]
    pub fn numbers(self) -> [i32; 4] {
        [
            self.what.into(),
            self.time.into(),
            self.strength.into(),
            self.shakes.into(),
        ]
    }

    /// Whether it is only seen while the view is shown around.
    #[must_use]
    pub const fn needs_guidance(self) -> bool {
        matches!(self.what, 2 | 3 | 9)
    }
}

impl Measure {
    /// The variable, if one is chosen, and what has it.
    fn named(&self) -> Option<(Holder, &Variable)> {
        Some((self.holder, self.variable.as_ref()?))
    }
}

impl Darkness {
    fn made(number: &impl Fn(usize) -> i32, parts: FilmParts<'_>) -> Self {
        let [_, of_amount, of_radius, of_spot] = parts.users;
        let [from_amount, from_radius, from_spot] = parts.furni;
        let [amount, radius] = parts.variables;
        Self {
            is_over: number(0) != 0,
            amount: Measure {
                is_variable: number(1) != 0,
                number: Self::amount(number(2)),
                variable: amount,
                holder: Holder::counted(number(3)),
                furni: from_amount,
                users: of_amount,
            },
            radius: Measure {
                is_variable: number(4) != 0,
                number: Self::radius(number(5)),
                variable: radius,
                holder: Holder::counted(number(6)),
                furni: from_radius,
                users: of_radius,
            },
            shape: small(number(7), 0, 3),
            edge: small(number(8), 0, 2),
            is_slow: number(9) != 0,
            spot: Focus {
                is_somebody: number(10) != 0,
                furni: from_spot,
                users: of_spot,
            },
        }
    }

    /// How dark it can be, nearest to a number.
    #[must_use]
    pub fn amount(number: i32) -> i32 {
        number.clamp(0, 100)
    }

    /// How large the spot can be, nearest to a number.
    #[must_use]
    pub fn radius(number: i32) -> i32 {
        number.clamp(1, 25)
    }

    fn numbers(&self) -> [i32; 11] {
        [
            self.is_over.into(),
            self.amount.is_variable.into(),
            self.amount.number,
            self.amount.holder.on_the_wire(),
            self.radius.is_variable.into(),
            self.radius.number,
            self.radius.holder.on_the_wire(),
            self.shape.into(),
            self.edge.into(),
            self.is_slow.into(),
            self.spot.is_somebody.into(),
        ]
    }
}

impl Speech {
    /// How long what is typed may be, in the client's units.
    pub const LONGEST: usize = 400;
    /// How many lines it may have.
    pub const LINES: usize = 8;
    /// How long it can get by what is written into it.
    const LONGEST_SHOWN: usize = 1_024;

    fn made(number: &impl Fn(usize) -> i32, parts: FilmParts<'_>) -> Self {
        let [_, speakers, of_number, _] = parts.users;
        let [from_speakers, from_number, _] = parts.furni;
        let [variable, by] = parts.variables;
        let operation = Operation::of(number(6));
        let endings = number(11) & i32::from(Ending::ALL);
        Self {
            text: parts.text,
            speakers: Focus {
                is_somebody: number(0) != 0,
                furni: from_speakers,
                users: speakers,
            },
            closes: number(1) != 0,
            closes_after: within(number(2), 1_000, Shot::LONGEST_SHOWN),
            is_gradual: number(3) != 0,
            goes_on: number(4) != 0,
            goes_on_after: within(number(5), 0, Shot::LONGEST_SHOWN),
            is_right: number(10) != 0,
            endings: u8::try_from(endings).unwrap_or_default(),
            variable,
            operation,
            by: Measure {
                is_variable: number(7) != 0 && !operation.is_alone(),
                number: number(8),
                variable: by,
                holder: Holder::counted(number(9)),
                furni: from_number,
                users: of_number,
            },
        }
    }

    fn numbers(&self) -> [i32; 12] {
        [
            self.speakers.is_somebody.into(),
            self.closes.into(),
            self.closes_after.into(),
            self.is_gradual.into(),
            self.goes_on.into(),
            self.goes_on_after.into(),
            self.operation.number(),
            self.by.is_variable.into(),
            self.by.number,
            self.by.holder.on_the_wire(),
            self.is_right.into(),
            self.endings.into(),
        ]
    }

    /// What is wrong with something that was typed, if anything is.
    pub(super) fn fault_of(typed: &str) -> Option<FilmFault> {
        if length(typed) > Self::LONGEST {
            return Some(FilmFault::TooMuchText);
        }
        let ends = typed.matches('\n').count();
        (ends >= Self::LINES).then_some(FilmFault::TooManyLines)
    }

    /// As much of a text as can be typed, once the hotel has seen to its words.
    pub(super) fn kept(text: &str) -> String {
        cut(text, Self::LONGEST)
    }

    /// As much of one as clients are shown, with everything written into it.
    #[must_use]
    pub fn shown(text: &str) -> String {
        cut(text, Self::LONGEST_SHOWN)
    }
}

#[cfg(test)]
mod tests {
    use super::{FilmParts, Shot, ShotKind, Speech};

    fn numbers(kind: ShotKind, numbers: &[i32]) -> Vec<i32> {
        let parts = FilmParts {
            numbers,
            ..FilmParts::default()
        };
        Shot::made(kind, parts).numbers()
    }

    #[test]
    fn every_number_is_brought_to_where_it_makes_sense() {
        for (kind, sent, kept) in [
            (
                ShotKind::Take,
                &[5, 1, -2, 9_000, 99_000, 3, 1, 0, 7, 1][..],
                &[1, 0, 1, 1_600, 20_000, 1, 1, 0, 1, 1][..],
            ),
            (ShotKind::GiveBack, &[30_000, 4], &[20_000, 1]),
            (ShotKind::Shake, &[70_000, 0], &[60_000, 1]),
            (ShotKind::Zoom, &[25_000, 10], &[20_000, 50]),
            (ShotKind::Move, &[50, 9, 3], &[100, 1, 1]),
            (ShotKind::Follow, &[7], &[1]),
            (ShotKind::Silence, &[-1], &[1]),
            (ShotKind::Tint, &[7, 0, 150, 2], &[0, 1_000, 100, 1]),
            (ShotKind::Tint, &[9, 0, -3, 0], &[9, 0, 0, 0]),
            (
                ShotKind::Darken,
                &[2, 3, 101, 7, 1, 0, 1, 9, 9, 9, 9],
                &[1, 1, 100, 0, 1, 1, 1, 3, 2, 1, 1],
            ),
            (
                ShotKind::Speak,
                &[3, 2, 500, 4, 5, 90_000, 999, 1, 7, 0, 3, 33],
                &[1, 1, 1_000, 1, 1, 60_000, 0, 1, 7, 0, 1, 1],
            ),
        ] {
            assert_eq!(numbers(kind, sent), kept, "{kind:?}");
        }
    }

    #[test]
    fn what_is_missing_is_as_on_a_new_form() {
        for kind in [
            ShotKind::Take,
            ShotKind::GiveBack,
            ShotKind::Shake,
            ShotKind::Move,
            ShotKind::Follow,
            ShotKind::Zoom,
            ShotKind::Tint,
            ShotKind::Darken,
            ShotKind::Speak,
            ShotKind::Silence,
        ] {
            assert_eq!(numbers(kind, &[]), kind.usual(), "{kind:?}");
        }
        assert_eq!(numbers(ShotKind::Zoom, &[100]), [100, 200]);
    }

    #[test]
    fn there_is_only_so_much_to_say_at_once() {
        assert_eq!(Speech::fault_of(&"a".repeat(400)), None);
        assert!(Speech::fault_of(&"a".repeat(401)).is_some());
        assert_eq!(Speech::fault_of(&"\n".repeat(7)), None);
        assert!(Speech::fault_of(&"\n".repeat(8)).is_some());
    }
}
