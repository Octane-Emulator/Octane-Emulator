//! What a box is set to.
//!
//! Each kind of box has a variant with just what can be set on one, so that a [`Setup`] says by itself
//! what [kind](Setup::kind) of box it is for.

use super::approach::Approach;
use super::bot::{Cast, Cue};
use super::catching::Catcher;
use super::chest::{Payout, Stocktaking, Stored};
use super::contract::{Contract, Dealing, Rescission};
use super::directive::Directive;
use super::enrolling::Enrolling;
use super::film::Film;
use super::flight::{Curve, Throw};
use super::form::FormLimits;
use super::game::{GameCheck, Play, Reading as ClockReading, Side};
use super::gauge::Gauge;
use super::gift::{Gift, Raffle, Stock, Wealth};
use super::happening::Happening;
use super::hours::Timing;
use super::kind::{BoxKind, CheckKind, EffectKind, ExtraKind, TriggerKind};
use super::label::Label;
use super::leaderboard::Leaderboard;
use super::link::{Frame, Intake, Letter, Speaker};
use super::log::Note;
use super::look::Look;
use super::media::Media;
use super::menu::Button;
use super::path::{Detour, Heading, Turn};
use super::person::PersonCheck;
use super::place::PlaceCheck;
use super::progress::Progress;
use super::pursuit::Pursuit;
use super::push::{Being, Bidding, Freeze, Push, Resume};
use super::selector::{Action, Comparison, Filter, Selector, Sought};
use super::shared::{Notice, Reference, Ticks};
use super::signal::{Listening, Signal};
use super::source::{FurniSource, Picks, Reach, Source, UserSource};
use super::style::Style;
use super::supply::Supply;
use super::table::{Bookmark, Survey, Upkeep};
use super::treat::Treat;
use super::tuning::Tuning;
use super::variable::{
    Age, Calendar, Captions, Echo, Holder, Levels, Maker, Operand, Operation, Order, Pointer,
    Ranking, Subject, VariableWatch,
};
use super::web::WebKeys;
use super::window::{WindowCheck, WindowDeed, windows_of};
use super::wording::{Insert, Written};
use crate::floor::Direction;
use crate::furniture::ItemId;

/// What a box is set to.
#[derive(Debug, Clone, PartialEq)]
pub enum Setup {
    /// A trigger.
    Trigger(Trigger),
    /// An effect.
    Effect(Effect),
    /// A condition.
    Condition(Condition),
    /// An extra.
    Extra(Extra),
    /// A selector.
    Selector(Selector),
    /// A maker of variables.
    Maker(Maker),
    /// A box that has a variable of another room be one of this.
    Reference(Reference),
    /// A box that has a variable go by one more name.
    Echo(Echo),
    /// A box that stands for whichever variable is called for.
    Pointer(Pointer),
    /// A box that has quests or tasks of the day be variables.
    Pursuit(Pursuit),
}

/// What a trigger waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trigger {
    /// Somebody says something.
    Says(Keyword),
    /// Somebody walks onto some furniture.
    WalksOn(Picks),
    /// Somebody takes a step onto some furniture or from one tile of it to the next: "each step" on the form for walking onto
    /// it.
    StepsOn(Picks),
    /// Somebody walks off some furniture.
    WalksOff(Picks),
    /// Somebody clicks some furniture.
    Clicks(Picks),
    /// Somebody changes the state of some furniture by using it.
    Toggled(Watch),
    /// The state of some furniture changes, whoever or whatever did it.
    Changed(Watch),
    /// So many thousandths of a second go by, again and again.
    Every(Beat, u32),
    /// So many thousandths of a second have gone by since the clocks of the room were started. It is
    /// [`Long`](Beat::Long) or [`Normal`](Beat::Normal).
    At(Beat, u32),
    /// Somebody comes in: whoever has this name, or anybody if there is none.
    Enters(String),
    /// Somebody leaves, by name as well.
    Leaves(String),
    /// A piece of furniture that wired moves runs into somebody.
    Collides,
    /// One of these bots walks onto some furniture.
    BotArrives {
        /// The bots.
        bots: Cast,
        /// The furniture.
        picks: Picks,
    },
    /// One of these bots gets to somebody it has walked up to.
    BotMeets(Cast),
    /// A signal comes to an antenna.
    Signalled(Listening),
    /// Something gets a variable or loses it, or it changes.
    Varied(VariableWatch),
    /// A message comes out of one of these Links.
    Message(Vec<ItemId>),
    /// A frame does, of which it takes something.
    Frame(Intake),
    /// Something has come of a deal, or nothing has.
    Dealt {
        /// The contracts it can be by, and the effects that can have done it. If there are none, any can, so those that are gone
        /// stay in here.
        by: Vec<ItemId>,
        /// Whether nothing has to have come of it.
        has_failed: bool,
    },
    /// A clock begins a round of the games, or ends it.
    Round {
        /// Whether it ends it.
        is_over: bool,
    },
    /// Somebody is in a team that has won, or in one that has not where another has.
    Result {
        /// Whether theirs has.
        has_won: bool,
    },
    /// Somebody has scored, and their team has as much as this by that.
    Scored {
        /// How much.
        score: i32,
        /// Which team, or any if it is none.
        side: Side,
    },
    /// A clock that counts up comes to some time.
    Ticked {
        /// The clocks.
        picks: Picks,
        /// The time.
        time: ClockReading,
    },
    /// Somebody does this.
    Acts(Action),
    /// Something else happens that people do, or that is done with them.
    Happens(Happening),
}

/// What somebody has to say.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keyword {
    /// The words.
    pub key: String,
    /// What has to be the same.
    pub matching: Matching,
    /// Whether only the owner of the room can say it.
    pub by_owner: bool,
    /// Whether nobody hears it when it is said.
    pub is_hidden: bool,
}

/// How a line is compared with a [`Keyword`]. Capitals make no difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Matching {
    /// The words are somewhere in it.
    #[default]
    Contains,
    /// It is the words and nothing else.
    Whole,
    /// Anything will do.
    Anything,
}

/// Furniture whose state is watched.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Watch {
    /// Whether it matters only when it comes to the state it was in when the box was set.
    pub only_saved: bool,
    /// Where the furniture is found.
    pub source: FurniSource,
    /// What was picked, and the state it was in.
    pub states: Vec<(ItemId, String)>,
}

/// In what steps a time can be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    /// Fractions of a second, up to half of one.
    Short,
    /// Half seconds.
    Normal,
    /// Five seconds at a time.
    Long,
}

impl Beat {
    /// How many thousandths of a second a step is.
    #[must_use]
    pub const fn step(self) -> u32 {
        match self {
            Self::Short => 50,
            Self::Normal => 500,
            Self::Long => 5_000,
        }
    }

    /// The longest time that can be set.
    #[must_use]
    pub const fn longest(self) -> u32 {
        match self {
            Self::Short => 500,
            Self::Normal | Self::Long => 86_400_000,
        }
    }

    /// The time of so many steps: one at least, and no longer than the longest.
    #[must_use]
    pub fn steps(self, steps: i32) -> u32 {
        let steps = u32::try_from(steps).unwrap_or_default().max(1);
        steps.saturating_mul(self.step()).min(self.longest())
    }
}

/// How long an effect waits, as the client has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Delay(i32);

/// How many pieces of fifty thousandths of a second there are in half of one.
const PULSES_IN_HALF_A_SECOND: u32 = 10;

/// How many thousandths of a second such a piece is.
const PULSE: i32 = 50;

/// How many there are in half a second.
const HALF_A_SECOND: i32 = 500;

impl Delay {
    /// The longest one that can be set to the thousandth, which is a minute.
    const LONGEST_FINE: i32 = -60_000;

    /// The delay the client writes this way: half seconds from zero up, and below that thousandths of
    /// a second, in steps of fifty. There is none for a number that is neither.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        let is_sound = number >= 0 || (number >= Self::LONGEST_FINE && number % PULSE == 0);
        if is_sound { Some(Self(number)) } else { None }
    }

    /// The one that is closest to what a number would be if there were such a delay.
    pub(crate) const fn nearest(number: i32) -> Self {
        if number >= 0 {
            return Self(number);
        }
        // Half a step more, so that what is left of the last one is a whole one if it is half of one.
        let steps = number
            .unsigned_abs()
            .saturating_add(PULSE.unsigned_abs() >> 1);
        let steps = steps.div_euclid(PULSE.unsigned_abs()).cast_signed();
        let number = steps.saturating_mul(PULSE).saturating_neg();
        Self(if number < Self::LONGEST_FINE {
            Self::LONGEST_FINE
        } else {
            number
        })
    }

    /// As the client writes it.
    #[must_use]
    pub const fn number(self) -> i32 {
        self.0
    }

    /// The same, or as long as it may be if so many half seconds are the most there can be.
    #[must_use]
    pub fn within(self, most: i32) -> Self {
        let most = most.max(0);
        if self.0 >= 0 {
            Self(self.0.min(most))
        } else {
            Self(
                self.0
                    .max(most.saturating_mul(HALF_A_SECOND).saturating_neg()),
            )
        }
    }

    /// Whether there is any.
    #[must_use]
    pub const fn is_some(self) -> bool {
        self.0 != 0
    }

    /// In pieces of fifty thousandths of a second.
    #[must_use]
    pub const fn pulses(self) -> u64 {
        let length = self.0.unsigned_abs();
        if self.0 < 0 {
            length.div_euclid(PULSE.unsigned_abs()) as u64
        } else {
            length as u64 * PULSES_IN_HALF_A_SECOND as u64
        }
    }
}

/// What an effect does, and when.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    /// How long it waits first.
    pub delay: Delay,
    /// What it does.
    pub deed: Deed,
}

/// What an effect does.
#[derive(Debug, Clone, PartialEq)]
pub enum Deed {
    /// It puts furniture in its next state, or the one before.
    Toggle {
        /// The furniture.
        picks: Picks,
        /// Whether it goes backwards.
        backwards: bool,
    },
    /// It puts furniture in any of its states.
    Shuffle(Picks),
    /// It starts the clocks of the room again.
    ResetTimers,
    /// Switches the dimmer of the room.
    Dim,
    /// It shows people a message.
    Say {
        /// The message.
        message: Message,
        /// Whether it does so when the conditions are not met.
        is_negative: bool,
    },
    /// It writes something down for whoever builds with it.
    Note(Note),
    /// It takes people to furniture.
    Teleport {
        /// The furniture. Each of them is taken to one piece of it.
        picks: Picks,
        /// The people.
        users: UserSource,
        /// Whether it takes half a second and not a second and a half.
        is_fast: bool,
    },
    /// It shows people out.
    Kick {
        /// The people.
        users: UserSource,
        /// What they are told.
        message: String,
    },
    /// It has the stacks go off that lie where some furniture is.
    Call {
        /// The furniture.
        picks: Picks,
        /// Whether it does so when the conditions are not met.
        is_negative: bool,
    },
    /// It puts furniture back the way it was when the box was set.
    Restore(Snapshot),
    /// It moves furniture by a square, and turns it. If it is to do neither, it puts it on top of whatever
    /// else is on its square.
    Move {
        /// The furniture.
        picks: Picks,
        /// Where to.
        heading: Heading,
        /// How it is turned.
        turn: Turn,
    },
    /// It has furniture go after whoever it sees, a square at a time.
    Chase(Picks),
    /// It has furniture run from whoever is nearest, a square at a time.
    Flee(Picks),
    /// It has furniture go on in one direction, and in another once something is in the way.
    Patrol(Patrol),
    /// It moves the furniture that set the trigger off next to some of these.
    Join {
        /// The furniture it comes to stand next to.
        picks: Picks,
        /// On which side of it, by the number of the direction.
        side: i32,
        /// How many squares further away it is put each time.
        gap: u8,
    },
    /// Furniture is moved some squares along the walls.
    Shift {
        /// The furniture.
        picks: Picks,
        /// How many columns further on.
        columns: i8,
        /// How many rows further on.
        rows: i8,
    },
    /// Furniture is raised or lowered.
    Raise {
        /// The furniture.
        picks: Picks,
        /// How high.
        lift: Lift,
    },
    /// It moves furniture all together to where somebody or something is.
    MoveTogether(Flock),
    /// It moves furniture by a square, all together.
    StepTogether {
        /// The furniture.
        picks: Picks,
        /// The direction it goes in.
        way: Direction,
    },
    /// It sends a signal to antennas, for the triggers that listen to them.
    Signal {
        /// The signal.
        signal: Signal,
        /// Whether it does so when the conditions are not met.
        is_negative: bool,
    },
    /// It has people walk to furniture, each of them to one piece of it, or be taken there at once.
    WalkTo {
        /// The furniture.
        picks: Picks,
        /// The people.
        users: UserSource,
        /// Whether they are taken there.
        is_at_once: bool,
    },
    /// It has people do something, and says why.
    Bid {
        /// What they do.
        what: Bidding,
        /// The people.
        users: UserSource,
        /// What they are told.
        message: String,
    },
    /// It pushes people by a square, and turns them.
    Push {
        /// The people.
        users: UserSource,
        /// Which way.
        push: Push,
    },
    /// It pushes people by several squares, one after the other, as long as nothing is in the way.
    PushFar {
        /// The people.
        users: UserSource,
        /// Which way.
        push: Push,
        /// How many squares.
        squares: u8,
    },
    /// It holds people where they are.
    Freeze {
        /// The people.
        users: UserSource,
        /// How.
        freeze: Freeze,
    },
    /// It lets go of people that are held where they are.
    Thaw(UserSource),
    /// It moves furniture to people, and along with them if they walk.
    Bring {
        /// The furniture, which is dealt out among them.
        picks: Picks,
        /// The people.
        users: UserSource,
    },
    /// It moves people to furniture.
    PutOn {
        /// The furniture, of which the last piece counts.
        picks: Picks,
        /// The people.
        users: UserSource,
        /// Whether they walk on afterwards.
        resume: Resume,
    },
    /// It moves furniture to other furniture, each piece to one of the others in turn.
    Gather {
        /// The furniture.
        picks: Picks,
        /// The furniture it goes to.
        onto: Picks,
    },
    /// A variable is given to something.
    Give {
        /// The variable, and what gets it.
        what: Subject,
        /// The number that goes with it.
        number: Operand,
        /// Whether what has it already gets it anew.
        replaces: bool,
    },
    /// A variable is taken from something.
    Take(Subject),
    /// The number of a variable something has changes.
    Change {
        /// The variable, and what has it.
        what: Subject,
        /// What is done with its number.
        operation: Operation,
        /// The number that is done with.
        by: Operand,
    },
    /// Something is done with the rows of tables.
    Tabulate(Box<Upkeep>),
    /// A message is sent through Links.
    Message(Letter),
    /// A frame is.
    Frame(Frame),
    /// Bots do something, or pets.
    Cue(Box<Cue>),
    /// People get something of the hotel's, or lose it.
    Grant(Gift),
    /// They get one of several prizes.
    Raffle(Box<Raffle>),
    /// They get something out of chests.
    Pay(Box<Payout>),
    /// They are to deal by a contract.
    Deal(Box<Dealing>),
    /// Whoever set it off is not to deal any more.
    Rescind(Rescission),
    /// Something is done in the games of the room.
    Play(Play),
    /// Furniture comes into the room or goes out of it, or people get some.
    Supply(Box<Supply>),
    /// The room is heard and seen.
    Media(Box<Media>),
    /// Something is done for people.
    Treat(Box<Treat>),
    /// Something finds its own way to something else.
    Approach(Box<Approach>),
    /// People get further with something they achieve, or on a reward track.
    Progress(Box<Progress>),
    /// They are asked to join a group, or put out of one.
    Enrol(Enrolling),
    /// Furniture or people come to look otherwise.
    Look(Box<Look>),
    /// Something about the room is adjusted.
    Tune(Tuning),
    /// People wear something, or get a tag.
    Style(Box<Style>),
    /// People are told something, or have to say or do it.
    Direct(Box<Directive>),
    /// The view of people is shown around, or something is shown on it.
    Film(Box<Film>),
    /// Windows are opened for them, or closed.
    Window(WindowDeed),
}

/// Furniture that is moved all together. The first piece comes to where somebody or something is, or some
/// squares from there, and all others go as far as it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flock {
    /// The furniture.
    pub picks: Picks,
    /// Whether it goes to people, and not to other furniture.
    pub to_people: bool,
    /// The people, of whom the first counts.
    pub users: UserSource,
    /// Where the other furniture is found, of which the first counts. None is picked for that.
    pub beside: FurniSource,
    /// How many columns further on it comes to be.
    pub columns: i8,
    /// How many rows further on.
    pub rows: i8,
}

impl Flock {
    /// The furthest from where somebody or something is.
    const FURTHEST: i32 = 64;

    /// The number of squares nearest to a number that the first piece can be from there.
    #[must_use]
    pub fn offset(number: i32) -> i8 {
        let offset = number.clamp(-Self::FURTHEST, Self::FURTHEST);
        i8::try_from(offset).unwrap_or_default()
    }
}

impl Default for Flock {
    fn default() -> Self {
        Self {
            picks: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            to_people: true,
            users: UserSource::Trigger,
            beside: FurniSource::Trigger,
            columns: 0,
            rows: 0,
        }
    }
}

impl Deed {
    /// The greatest distance [`Join`](Self::Join) can add each time.
    const WIDEST_GAP: i32 = 5;

    /// The furthest [`Shift`](Self::Shift) moves anything.
    const FURTHEST: i32 = 20;

    /// The number of squares nearest to a number that something can be shifted by.
    #[must_use]
    pub fn offset(number: i32) -> i8 {
        let offset = number.clamp(-Self::FURTHEST, Self::FURTHEST);
        i8::try_from(offset).unwrap_or_default()
    }

    /// The gap nearest to a number.
    #[must_use]
    pub fn gap(number: i32) -> u8 {
        u8::try_from(number.clamp(0, Self::WIDEST_GAP)).unwrap_or_default()
    }
}

/// How high furniture is raised or lowered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lift {
    /// What the height is.
    pub way: LiftWay,
    /// A height, in hundredths.
    pub hundredths: u16,
}

/// What the height of a [`Lift`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LiftWay {
    /// Furniture is raised by it.
    Up,
    /// Furniture is lowered by it.
    Down,
    /// It is how high furniture is to be.
    #[default]
    To,
}

impl LiftWay {
    /// The way the client knows by a number. Any it does not know is [`To`](Self::To).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::Up,
            1 => Self::Down,
            _ => Self::To,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Up => 0,
            Self::Down => 1,
            Self::To => 2,
        }
    }
}

impl Lift {
    /// The greatest height there is, in hundredths.
    const HIGHEST: u16 = 8_000;

    /// A lift by or to as near to this height as can be, in hundredths.
    #[must_use]
    pub fn new(way: LiftWay, hundredths: i32) -> Self {
        let hundredths = hundredths.clamp(0, Self::HIGHEST.into());
        Self {
            way,
            hundredths: u16::try_from(hundredths).unwrap_or_default(),
        }
    }

    /// The height somebody has typed, in hundredths: some digits, and no more than two after a point. It is
    /// none if they typed nothing.
    #[must_use]
    pub fn typed(text: &str) -> Option<i32> {
        let text = text.trim();
        if text.is_empty() {
            return Some(0);
        }
        let (whole, rest) = match text.split_once('.') {
            Some((_, "")) => return None,
            Some(parts) => parts,
            None => (text, ""),
        };
        let is_number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || rest.len() > 2 || !is_number(whole) || !is_number(rest) {
            return None;
        }
        // What is too long for a number is higher than anything goes.
        let whole: i32 = whole.parse().unwrap_or(i32::MAX);
        let rest: i32 = format!("{rest:0<2}").parse().unwrap_or_default();
        Some(whole.saturating_mul(100).saturating_add(rest))
    }

    /// Where something comes to that is this high.
    #[must_use]
    pub fn from(self, z: f64) -> f64 {
        let height = f64::from(self.hundredths) / 100.0;
        let to = match self.way {
            LiftWay::Up => z + height,
            LiftWay::Down => z - height,
            LiftWay::To => height,
        };
        let highest = f64::from(Self::HIGHEST) / 100.0;
        to_hundredths(to.clamp(0.0, highest))
    }
}

/// A height in hundredths, as near as it can be from the floor to the highest there is.
pub(crate) fn hundredths(height: f64) -> u16 {
    let height = to_hundredths(height.clamp(0.0, f64::from(Lift::HIGHEST) / 100.0));
    let digits = format!("{height:.2}").replace('.', "");
    digits.parse().unwrap_or_default()
}

/// A height that is not below the floor to the nearest hundredth, and up from half way.
///
/// It goes by how the height is written and not by what it is to the last bit, as the reference
/// implementation does: 1.005 is a little less than that, and still becomes 1.01.
fn to_hundredths(height: f64) -> f64 {
    let text = height.to_string();
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let mut digits = rest.chars().filter_map(|digit| digit.to_digit(10));
    let mut digit = || digits.next().unwrap_or_default();
    let (tenths, hundredths, after) = (digit(), digit(), digit());
    let whole: u32 = whole.parse().unwrap_or_default();
    let all = whole * 100 + tenths * 10 + hundredths + u32::from(after >= 5);
    f64::from(all) / 100.0
}

/// Furniture that goes on in one direction until something is in the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patrol {
    /// The direction it sets out in.
    pub start: Direction,
    /// What it does when something is in the way.
    pub detour: Detour,
    /// Whether people are not in the way. It runs into them instead of turning.
    pub hits_people: bool,
    /// Where the furniture is found.
    pub source: FurniSource,
    /// What was picked, and where each piece is going.
    pub courses: Vec<Course>,
}

impl Default for Patrol {
    fn default() -> Self {
        Self {
            start: Direction::North,
            detour: Detour::default(),
            hits_people: false,
            source: FurniSource::default(),
            courses: Vec::new(),
        }
    }
}

/// Where a piece of furniture is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Course {
    /// The piece.
    pub id: ItemId,
    /// The direction it goes in.
    pub way: Direction,
    /// The way it faces, which it is turned back to.
    pub facing: Direction,
}

/// A message people are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// What it says.
    pub text: String,
    /// Whom it is about.
    pub users: UserSource,
    /// Whether the whole room is shown it, and not only them.
    pub to_everybody: bool,
    /// The speech bubble it is shown in, by its number.
    pub bubble: i32,
    /// How wide the bubble is, by the client's number, if it is not for the client to say.
    pub width: Option<u8>,
}

impl Message {
    /// The speech bubble messages are shown in, unless somebody chooses another.
    pub const USUAL_BUBBLE: i32 = 34;

    /// The width of a speech bubble the client knows by a number, if there is one.
    #[must_use]
    pub fn width_of(number: i32) -> Option<u8> {
        u8::try_from(number).ok().filter(|&width| width <= 2)
    }
}

impl Default for Message {
    fn default() -> Self {
        Self {
            text: String::new(),
            users: UserSource::Trigger,
            to_everybody: false,
            bubble: Self::USUAL_BUBBLE,
            width: None,
        }
    }
}

/// A condition.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    /// Whether it wants the opposite.
    pub is_negated: bool,
    /// What it looks at.
    pub check: Check,
}

/// What a condition looks at.
#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    /// Whether furniture is as it was when the box was set.
    Matches(Snapshot),
    /// Whether people are on furniture.
    Stands {
        /// The furniture.
        picks: Picks,
        /// The people.
        users: UserSource,
        /// Whether all of them have to be.
        quantifier: Quantifier,
    },
    /// Whether there is anybody on furniture.
    Occupied {
        /// The furniture.
        picks: Picks,
        /// Whether it has to be so for all of it.
        quantifier: Quantifier,
    },
    /// Whether there is furniture on top of furniture.
    Covered {
        /// The furniture below.
        picks: Picks,
        /// Whether it has to be so for all of it.
        quantifier: Quantifier,
    },
    /// Whether all that the effects beside it are about to move can go where it is to.
    MovesFit,
    /// Whether the clocks of the room have not come to some time yet, in half seconds.
    Before(u32),
    /// Whether they are past it.
    After(u32),
    /// Whether there are so many people.
    Crowd {
        /// No fewer than this.
        least: u16,
        /// No more than this.
        most: u16,
        /// Which people. Whoever set the trigger off stands for everybody in the room.
        users: UserSource,
    },
    /// Whether furniture is of the same sort as other furniture.
    Alike {
        /// The first lot.
        picks: Picks,
        /// What of it is compared with it.
        others: Picks,
        /// Whether it has to be so for all of the first.
        quantifier: Quantifier,
    },
    /// Whether so much furniture or so many people have been found.
    Count {
        /// Fewer than the number, as many or more.
        comparison: Comparison,
        /// The number.
        quantity: u8,
        /// Whom or what it counts.
        of: Source,
        /// The furniture that was picked, which is remembered though it counts something else.
        items: Vec<ItemId>,
    },
    /// Whether something is so of people.
    People {
        /// What.
        are: Being,
        /// The people.
        users: UserSource,
        /// Whether it has to be so of all of them.
        quantifier: Quantifier,
    },
    /// Something has a variable.
    Has {
        /// The variable, and what has it.
        what: Subject,
        /// Whether that is not enough if it is a table, and that has to have a row in the place somebody has said.
        by_row: bool,
        /// Whether all of them have to have it.
        quantifier: Quantifier,
    },
    /// The number of a variable something has compares with another in some way.
    Compares {
        /// The variable, and what has it.
        what: Subject,
        /// How they have to compare.
        order: Order,
        /// The other number.
        with: Operand,
        /// Whether that has to be so for all of them.
        quantifier: Quantifier,
    },
    /// Something has had a variable for some time.
    Aged(Age),
    /// What is in tables is as it is to be.
    Survey(Box<Survey>),
    /// People have something of the hotel's.
    Wealth {
        /// What, and how much of it.
        has: Wealth,
        /// The people.
        users: UserSource,
        /// Whether all of them have to have it.
        quantifier: Quantifier,
    },
    /// Whoever set the trigger off has furniture like some other.
    Stock(Stock),
    /// There is so much in chests.
    Stored(Box<Stored>),
    /// Something is so of the games of the room.
    Game(GameCheck),
    /// It is some time.
    Timing(Timing),
    /// Something is so of furniture.
    Place(PlaceCheck),
    /// Something is so of people, or they have not been let by before.
    Person(Box<PersonCheck>),
    /// Wired shows the view of people around.
    Filmed {
        /// The people.
        users: UserSource,
        /// Whether that of all of them has to be.
        quantifier: Quantifier,
    },
    /// People have windows open.
    Windows(WindowCheck),
}

/// Whether something has to be so for all or for any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quantifier {
    /// For all of them.
    #[default]
    All,
    /// For one of them at least.
    Any,
}

/// How some furniture was when a box was set.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    /// What about it matters.
    pub aspects: Aspects,
    /// Where the furniture is found that is compared.
    pub source: FurniSource,
    /// Whether all of it has to be the same.
    pub quantifier: Quantifier,
    /// How each piece was.
    pub looks: Vec<Looks>,
}

/// What about a piece of furniture is compared with how it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a box to tick, and any goes with any"
)]
pub struct Aspects {
    /// Its state.
    pub state: bool,
    /// Which way it faces.
    pub rotation: bool,
    /// Where it is.
    pub position: bool,
    /// How high it is.
    pub altitude: bool,
}

/// How a piece of furniture was.
#[derive(Debug, Clone, PartialEq)]
pub struct Looks {
    /// The piece.
    pub id: ItemId,
    /// Its state.
    pub state: String,
    /// Which way it faced, by its number.
    pub rotation: u8,
    /// Where it was: a column, and a row.
    pub square: (u16, u16),
    /// How high it was.
    pub z: f64,
    /// Where on the wall it was, if it hung on one.
    pub wall: Option<String>,
}

impl Looks {
    /// What is recorded for the state of a piece that wired is not to put back in one.
    pub const NO_STATE: &str = " ";
}

/// An extra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extra {
    /// Only some of the effects go off, by chance.
    Random {
        /// How many.
        pick: u8,
        /// For how many times after one has gone off it is passed over.
        skip: u8,
    },
    /// One effect goes off at a time, each before any does again.
    Unseen,
    /// How many of the conditions have to be met.
    OrEval {
        /// How many.
        tally: Tally,
        /// The number that goes with it.
        value: u16,
        /// The conditions it is about. The others all have to be met. If there are none here, it is
        /// about all that lie with it.
        picks: Picks,
    },
    /// The effects go off one after the other as they lie.
    InOrder,
    /// How often the stack may go off.
    Limit {
        /// So many times.
        times: u8,
        /// In so many thousandths of a second.
        window: u32,
    },
    /// Furniture that is moved is put down where it goes, and does not slide there.
    Still,
    /// It takes so many thousandths of a second to slide there.
    Pace(u16),
    /// People go along with the furniture they are on.
    Carry {
        /// Whether that is anybody on its squares, and not only who is right on top of it.
        by_square: bool,
        /// Which people.
        users: Reach<UserSource>,
    },
    /// What furniture that is moved goes through, and what stops it.
    Physics(Physics),
    /// The curve it slides along.
    Curve(Curve),
    /// Furniture that is moved is thrown.
    Throw(Throw),
    /// Only some of what the selectors have found is left.
    Filter(Filter),
    /// Only the first of what selectors have found is left, in the order of a variable.
    Rank(Ranking),
    /// Something is written into messages.
    Insert(Insert),
    /// What is said in some place is a variable.
    Catch(Catcher),
    /// A row of a table is marked, for the others to go by it.
    Bookmark(Box<Bookmark>),
    /// A variable is how much of some sorts of furniture there is in chests.
    Stocktaking(Box<Stocktaking>),
    /// What people give and get who deal by it.
    Contract(Box<Contract>),
    /// What the numbers of a variable are called.
    Captions(Captions),
    /// How far one gets with them.
    Levels(Levels),
    /// What they say as times.
    Calendar(Calendar),
    /// What the effects send through Links goes through these as well.
    Speaker(Speaker),
    /// Something is written into the messages of the whole room.
    Notice(Notice),
    /// Other rooms can have what lies with a variable along with it.
    Share(Ticks),
    /// What lies with a variable in its own room counts here as well.
    Import(Ticks),
    /// What the variable is that lies with it is drawn beside whoever has it.
    Gauge(Box<Gauge>),
    /// Everybody is shown a board of those who have the most of the variables that lie with it, once it is set.
    Leaderboard(Option<Box<Leaderboard>>),
    /// Programs get at the variables of the room over the web, with these keys.
    WebApi(Box<WebKeys>),
    /// It is a button in a menu.
    Button(Box<Button>),
    /// Boxes of the room can get people further with these achievements, if the hotel lets them.
    Achievements(Vec<String>),
    /// It is a note over a piece of furniture.
    Label(Label),
}

/// What furniture that is moved goes through, and what stops it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Physics {
    /// Whether it stays as high as it is, whatever is under it.
    pub keeps_height: bool,
    /// The furniture it goes through.
    pub through_furni: Rule<FurniSource>,
    /// The people it goes through.
    pub through_people: Rule<UserSource>,
    /// The furniture that stops it, even what it would go through.
    pub stopped_by: Rule<FurniSource>,
}

/// Something that holds for some of what is in the room, if it is ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rule<S> {
    /// Whether it holds at all.
    pub is_ticked: bool,
    /// For what.
    pub reach: Reach<S>,
}

/// How many of some conditions have to be met.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tally {
    /// All of them.
    #[default]
    All,
    /// One at least.
    Some,
    /// One at least, but not all of them.
    NotAll,
    /// None.
    None,
    /// Fewer than a number.
    Fewer,
    /// As many as a number.
    Exactly,
    /// More than a number.
    More,
}

impl Tally {
    /// The tally the client knows by a number, if there is one.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::All,
            1 => Self::Some,
            2 => Self::NotAll,
            3 => Self::None,
            4 => Self::Fewer,
            5 => Self::Exactly,
            6 => Self::More,
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::All => 0,
            Self::Some => 1,
            Self::NotAll => 2,
            Self::None => 3,
            Self::Fewer => 4,
            Self::Exactly => 5,
            Self::More => 6,
        }
    }

    /// The nearest number that makes sense with it: fewer than none there never are.
    #[must_use]
    pub fn value(self, number: i32) -> u16 {
        let least = i32::from(self == Self::Fewer);
        u16::try_from(number.clamp(least, 1_000)).unwrap_or_default()
    }

    /// Whether this many met of all there are is enough. Where there are none it always is.
    #[must_use]
    pub fn is_met(self, met: usize, of: usize, value: u16) -> bool {
        let value = usize::from(value);
        of == 0
            || match self {
                Self::All => met == of,
                Self::Some => met > 0,
                Self::NotAll => met > 0 && met < of,
                Self::None => met == 0,
                Self::Fewer => met < value,
                Self::Exactly => met == value,
                Self::More => met > value,
            }
    }
}

impl Setup {
    /// The prizes of a box, if it has any to be won.
    const fn raffle(&self) -> Option<&Raffle> {
        match self {
            Self::Effect(Effect {
                deed: Deed::Raffle(raffle),
                ..
            }) => Some(raffle),
            _ => None,
        }
    }

    /// Whether other prizes can be won than before.
    pub(crate) fn has_other_prizes(&self, before: &Self) -> bool {
        let both = self.raffle().zip(before.raffle());
        both.is_some_and(|(now, before)| !now.goes_on(before))
    }

    /// The same with no more given than there may be.
    #[must_use]
    pub fn within(self, limits: &FormLimits) -> Self {
        match self {
            Self::Effect(Effect {
                delay,
                deed: Deed::Grant(gift),
            }) => Self::Effect(Effect {
                delay,
                deed: Deed::Grant(Gift {
                    what: gift.what.within(limits.gifts),
                    ..gift
                }),
            }),
            Self::Effect(Effect {
                delay,
                deed: Deed::Play(play),
            }) => Self::Effect(Effect {
                delay,
                deed: Deed::Play(play.within(limits.gifts)),
            }),
            Self::Effect(Effect {
                delay,
                deed: Deed::Media(media),
            }) => Self::Effect(Effect {
                delay,
                deed: Deed::Media(Box::new(media.within(limits.adverts))),
            }),
            other => other,
        }
    }

    /// What a box is set to that nobody has set.
    #[must_use]
    pub fn fresh(kind: BoxKind) -> Self {
        match kind {
            BoxKind::Trigger(kind) => Self::Trigger(Trigger::fresh(kind)),
            BoxKind::Effect(kind) => Self::Effect(Effect {
                delay: Delay::default(),
                deed: Deed::fresh(kind),
            }),
            BoxKind::Condition { what, is_negated } => Self::Condition(Condition {
                is_negated,
                check: Check::fresh(what, is_negated),
            }),
            BoxKind::Extra(kind) => Self::Extra(Extra::fresh(kind)),
            BoxKind::Selector(kind) => Self::Selector(Selector {
                narrows: false,
                inverts: false,
                seeks: Sought::fresh(kind),
            }),
            BoxKind::Maker(holder) => Self::Maker(Maker::fresh(holder)),
            BoxKind::Reference => Self::Reference(Reference::unset()),
            BoxKind::Echo => Self::Echo(Echo::unset()),
            BoxKind::Pointer => Self::Pointer(Pointer::unset()),
            BoxKind::Pursuit(aim) => Self::Pursuit(Pursuit::fresh(aim)),
        }
    }

    /// The kind of box it is for.
    #[must_use]
    pub const fn kind(&self) -> BoxKind {
        match self {
            Self::Trigger(trigger) => BoxKind::Trigger(trigger.kind()),
            Self::Effect(effect) => BoxKind::Effect(effect.deed.kind()),
            Self::Condition(condition) => BoxKind::Condition {
                what: condition.check.kind(),
                is_negated: condition.is_negated,
            },
            Self::Extra(extra) => BoxKind::Extra(extra.kind()),
            Self::Selector(selector) => BoxKind::Selector(selector.seeks.kind()),
            Self::Maker(maker) => BoxKind::Maker(maker.of),
            Self::Reference(_) => BoxKind::Reference,
            Self::Echo(_) => BoxKind::Echo,
            Self::Pointer(_) => BoxKind::Pointer,
            Self::Pursuit(pursuit) => BoxKind::Pursuit(pursuit.of),
        }
    }

    /// Whether some furniture was picked for it.
    #[must_use]
    pub fn mentions(&self, id: ItemId) -> bool {
        let has = |picks: &Picks| picks.items.contains(&id);
        match self {
            Self::Trigger(trigger) => match trigger {
                Trigger::WalksOn(picks)
                | Trigger::StepsOn(picks)
                | Trigger::WalksOff(picks)
                | Trigger::Clicks(picks)
                | Trigger::BotArrives { picks, .. }
                | Trigger::Ticked { picks, .. } => has(picks),
                Trigger::Toggled(watch) | Trigger::Changed(watch) => {
                    watch.states.iter().any(|(item, _)| *item == id)
                }
                Trigger::Signalled(listening) => {
                    has(&listening.antennas) || listening.channel == id.get()
                }
                Trigger::Varied(watch) => watch.items.contains(&id),
                Trigger::Happens(happening) => happening.picks().is_some_and(has),
                Trigger::Message(links) | Trigger::Frame(Intake { links, .. }) => {
                    links.contains(&id)
                }
                _ => false,
            },
            Self::Effect(effect) => effect.deed.mentions(id),
            Self::Condition(condition) => match &condition.check {
                Check::Matches(snapshot) => snapshot.looks.iter().any(|looks| looks.id == id),
                Check::Alike { picks, others, .. } => has(picks) || has(others),
                Check::Stands { picks, .. }
                | Check::Occupied { picks, .. }
                | Check::Covered { picks, .. }
                | Check::Stock(Stock { picks, .. }) => has(picks),
                Check::Game(check) => check.picks().is_some_and(has),
                Check::Person(check) => check.picks().is_some_and(has),
                Check::Stored(stored) => stored.picks().any(has),
                Check::Count { items, .. } => items.contains(&id),
                Check::Has { what, .. } => has(&what.furni),
                Check::Compares { what, with, .. } => has(&what.furni) || has(&with.what.furni),
                Check::Aged(age) => has(&age.what.furni),
                Check::Survey(survey) => survey.items.contains(&id),
                Check::Place(check) => check.items().contains(&id),
                Check::Windows(check) => has(&check.picks),
                Check::Before(_)
                | Check::MovesFit
                | Check::After(_)
                | Check::Timing(_)
                | Check::Crowd { .. }
                | Check::Wealth { .. }
                | Check::Filmed { .. }
                | Check::People { .. } => false,
            },
            Self::Extra(extra) => match extra {
                Extra::OrEval { picks, .. } => has(picks),
                Extra::Curve(curve) => has(&curve.furni),
                Extra::Rank(ranking) => has(&ranking.amount.what.furni),
                Extra::Insert(insert) => insert.picks().is_some_and(has),
                Extra::Bookmark(mark) => mark.items.contains(&id),
                Extra::Stocktaking(stocktaking) => {
                    has(&stocktaking.sorts) || has(&stocktaking.chests)
                }
                Extra::Contract(contract) => contract.is_about(id),
                Extra::Throw(throw) => throw.items.contains(&id),
                Extra::Speaker(speaker) => speaker.links.contains(&id),
                _ => false,
            },
            Self::Selector(selector) => selector.seeks.picks().is_some_and(has),
            Self::Maker(_)
            | Self::Reference(_)
            | Self::Echo(_)
            | Self::Pointer(_)
            | Self::Pursuit(_) => false,
        }
    }

    /// Leaves some furniture out, which is not in the room any more.
    pub fn forget(&mut self, id: ItemId) {
        let drop_from = |picks: &mut Picks| picks.items.retain(|item| *item != id);
        match self {
            Self::Trigger(trigger) => match trigger {
                Trigger::WalksOn(picks)
                | Trigger::StepsOn(picks)
                | Trigger::WalksOff(picks)
                | Trigger::Clicks(picks)
                | Trigger::BotArrives { picks, .. }
                | Trigger::Ticked { picks, .. } => drop_from(picks),
                Trigger::Toggled(watch) | Trigger::Changed(watch) => {
                    watch.states.retain(|(item, _)| *item != id);
                }
                Trigger::Signalled(listening) => listening.forget(id),
                Trigger::Varied(watch) => watch.items.retain(|item| *item != id),
                Trigger::Happens(happening) => {
                    if let Some(picks) = happening.picks_mut() {
                        drop_from(picks);
                    }
                }
                Trigger::Message(links) | Trigger::Frame(Intake { links, .. }) => {
                    links.retain(|link| *link != id);
                }
                _ => {}
            },
            Self::Effect(effect) => effect.deed.forget(id),
            Self::Condition(condition) => match &mut condition.check {
                Check::Matches(snapshot) => snapshot.looks.retain(|looks| looks.id != id),
                Check::Alike { picks, others, .. } => {
                    drop_from(picks);
                    drop_from(others);
                }
                Check::Stands { picks, .. }
                | Check::Occupied { picks, .. }
                | Check::Covered { picks, .. }
                | Check::Stock(Stock { picks, .. }) => drop_from(picks),
                Check::Game(check) => {
                    if let Some(picks) = check.picks_mut() {
                        drop_from(picks);
                    }
                }
                Check::Person(check) => {
                    if let Some(picks) = check.picks_mut() {
                        drop_from(picks);
                    }
                }
                Check::Stored(stored) => stored.picks_mut().for_each(drop_from),
                Check::Count { items, .. } => items.retain(|item| *item != id),
                Check::Has { what, .. } => drop_from(&mut what.furni),
                Check::Compares { what, with, .. } => {
                    drop_from(&mut what.furni);
                    drop_from(&mut with.what.furni);
                }
                Check::Aged(age) => {
                    drop_from(&mut age.what.furni);
                    drop_from(&mut age.time.what.furni);
                }
                Check::Survey(survey) => survey.items.retain(|item| *item != id),
                Check::Place(check) => check.items_mut().retain(|item| *item != id),
                Check::Windows(check) => drop_from(&mut check.picks),
                Check::Before(_)
                | Check::MovesFit
                | Check::After(_)
                | Check::Timing(_)
                | Check::Crowd { .. }
                | Check::Wealth { .. }
                | Check::Filmed { .. }
                | Check::People { .. } => {}
            },
            Self::Extra(extra) => match extra {
                Extra::OrEval { picks, .. } => drop_from(picks),
                Extra::Curve(curve) => drop_from(&mut curve.furni),
                Extra::Rank(ranking) => drop_from(&mut ranking.amount.what.furni),
                Extra::Insert(insert) => {
                    if let Some(picks) = insert.picks_mut() {
                        drop_from(picks);
                    }
                }
                Extra::Bookmark(mark) => mark.items.retain(|item| *item != id),
                Extra::Stocktaking(stocktaking) => {
                    drop_from(&mut stocktaking.sorts);
                    drop_from(&mut stocktaking.chests);
                }
                Extra::Contract(contract) => contract.forget(id),
                Extra::Throw(throw) => throw.items.retain(|item| *item != id),
                Extra::Speaker(speaker) => speaker.links.retain(|link| *link != id),
                _ => {}
            },
            Self::Selector(selector) => {
                if let Some(picks) = selector.seeks.picks_mut() {
                    drop_from(picks);
                }
            }
            Self::Maker(_)
            | Self::Reference(_)
            | Self::Echo(_)
            | Self::Pointer(_)
            | Self::Pursuit(_) => {}
        }
    }
}

impl Trigger {
    fn fresh(kind: TriggerKind) -> Self {
        match kind {
            TriggerKind::Says => Self::Says(Keyword::default()),
            TriggerKind::WalksOn => Self::WalksOn(Picks::default()),
            TriggerKind::WalksOff => Self::WalksOff(Picks::default()),
            TriggerKind::Clicks => Self::Clicks(Picks::default()),
            TriggerKind::Toggled => Self::Toggled(Watch::default()),
            TriggerKind::Changed => Self::Changed(Watch::default()),
            TriggerKind::Every => Self::Every(Beat::Normal, Beat::Normal.steps(10)),
            TriggerKind::EveryShort => Self::Every(Beat::Short, Beat::Short.steps(10)),
            TriggerKind::EveryLong => Self::Every(Beat::Long, Beat::Long.steps(10)),
            TriggerKind::At => Self::At(Beat::Normal, 0),
            TriggerKind::AtLong => Self::At(Beat::Long, 0),
            TriggerKind::Enters => Self::Enters(String::new()),
            TriggerKind::Leaves => Self::Leaves(String::new()),
            TriggerKind::Collides => Self::Collides,
            TriggerKind::BotArrives => Self::BotArrives {
                bots: Cast::default(),
                picks: Picks::default(),
            },
            TriggerKind::BotMeets => Self::BotMeets(Cast::default()),
            TriggerKind::Signalled => Self::Signalled(Listening::default()),
            TriggerKind::Varied => Self::Varied(VariableWatch::fresh()),
            TriggerKind::Message => Self::Message(Vec::new()),
            TriggerKind::Frame => Self::Frame(Intake::default()),
            TriggerKind::Dealt | TriggerKind::Undealt => Self::Dealt {
                by: Vec::new(),
                has_failed: matches!(kind, TriggerKind::Undealt),
            },
            TriggerKind::Began | TriggerKind::Over => Self::Round {
                is_over: matches!(kind, TriggerKind::Over),
            },
            TriggerKind::Won | TriggerKind::Lost => Self::Result {
                has_won: matches!(kind, TriggerKind::Won),
            },
            TriggerKind::Scored => Self::Scored {
                score: 0,
                side: Side::NONE,
            },
            TriggerKind::Ticked => Self::Ticked {
                picks: Picks::default(),
                time: ClockReading::default(),
            },
            TriggerKind::Acts => Self::Acts(Action::Wave),
            TriggerKind::Happens(kind) => Self::Happens(Happening::fresh(kind)),
        }
    }

    const fn kind(&self) -> TriggerKind {
        match self {
            Self::Says(_) => TriggerKind::Says,
            Self::WalksOn(_) | Self::StepsOn(_) => TriggerKind::WalksOn,
            Self::WalksOff(_) => TriggerKind::WalksOff,
            Self::Clicks(_) => TriggerKind::Clicks,
            Self::Toggled(_) => TriggerKind::Toggled,
            Self::Changed(_) => TriggerKind::Changed,
            Self::Every(Beat::Short, _) => TriggerKind::EveryShort,
            Self::Every(Beat::Normal, _) => TriggerKind::Every,
            Self::Every(Beat::Long, _) => TriggerKind::EveryLong,
            Self::At(Beat::Long, _) => TriggerKind::AtLong,
            Self::At(_, _) => TriggerKind::At,
            Self::Enters(_) => TriggerKind::Enters,
            Self::Leaves(_) => TriggerKind::Leaves,
            Self::Collides => TriggerKind::Collides,
            Self::BotArrives { .. } => TriggerKind::BotArrives,
            Self::BotMeets(_) => TriggerKind::BotMeets,
            Self::Signalled(_) => TriggerKind::Signalled,
            Self::Varied(_) => TriggerKind::Varied,
            Self::Message(_) => TriggerKind::Message,
            Self::Frame(_) => TriggerKind::Frame,
            Self::Dealt {
                has_failed: false, ..
            } => TriggerKind::Dealt,
            Self::Dealt { .. } => TriggerKind::Undealt,
            Self::Round { is_over: false } => TriggerKind::Began,
            Self::Round { .. } => TriggerKind::Over,
            Self::Result { has_won: true } => TriggerKind::Won,
            Self::Result { .. } => TriggerKind::Lost,
            Self::Scored { .. } => TriggerKind::Scored,
            Self::Ticked { .. } => TriggerKind::Ticked,
            Self::Acts(_) => TriggerKind::Acts,
            Self::Happens(happening) => TriggerKind::Happens(happening.kind()),
        }
    }
}

impl Deed {
    fn bid(what: Bidding) -> Self {
        Self::Bid {
            what,
            users: UserSource::Trigger,
            message: String::new(),
        }
    }

    /// Gives a variable that is not chosen yet.
    fn give_nothing() -> Self {
        Self::Give {
            what: Subject::default(),
            number: Operand::fresh(),
            replaces: false,
        }
    }

    fn change_nothing() -> Self {
        Self::Change {
            what: Subject::default(),
            operation: Operation::Set,
            by: Operand::default(),
        }
    }

    fn say_nothing(is_negative: bool) -> Self {
        Self::Say {
            message: Message::default(),
            is_negative,
        }
    }

    fn signal_nobody(is_negative: bool) -> Self {
        Self::Signal {
            signal: Signal::default(),
            is_negative,
        }
    }

    fn push_by_one() -> Self {
        Self::PushFar {
            users: UserSource::Trigger,
            push: Push::default(),
            squares: 1,
        }
    }

    fn shift_nowhere() -> Self {
        Self::Shift {
            picks: Picks::default(),
            columns: 0,
            rows: 0,
        }
    }

    fn put_nobody_on() -> Self {
        Self::PutOn {
            picks: Picks::default(),
            users: UserSource::Trigger,
            resume: Resume::default(),
        }
    }

    fn move_nothing() -> Self {
        Self::Move {
            picks: Picks::default(),
            heading: Heading::default(),
            turn: Turn::default(),
        }
    }

    fn fresh(kind: EffectKind) -> Self {
        let picks = Picks::default();
        let users = UserSource::Trigger;
        match kind {
            EffectKind::Toggle => Self::Toggle {
                picks,
                backwards: false,
            },
            EffectKind::Shuffle => Self::Shuffle(picks),
            EffectKind::ResetTimers => Self::ResetTimers,
            EffectKind::Dim => Self::Dim,
            EffectKind::Say => Self::say_nothing(false),
            EffectKind::SayOtherwise => Self::say_nothing(true),
            EffectKind::Note => Self::Note(Note::fresh(false)),
            EffectKind::NoteOtherwise => Self::Note(Note::fresh(true)),
            EffectKind::Teleport => Self::Teleport {
                picks,
                users,
                is_fast: false,
            },
            EffectKind::Kick => Self::Kick {
                users,
                message: String::new(),
            },
            EffectKind::Call | EffectKind::CallOtherwise => Self::Call {
                picks,
                is_negative: kind == EffectKind::CallOtherwise,
            },
            EffectKind::Restore => Self::Restore(Snapshot::default()),
            EffectKind::Move => Self::move_nothing(),
            EffectKind::Chase => Self::Chase(picks),
            EffectKind::Flee => Self::Flee(picks),
            EffectKind::Patrol => Self::Patrol(Patrol::default()),
            EffectKind::Join => Self::Join {
                picks,
                side: 0,
                gap: 1,
            },
            EffectKind::Shift => Self::shift_nowhere(),
            EffectKind::Raise => Self::Raise {
                picks,
                lift: Lift::default(),
            },
            EffectKind::MoveTogether => Self::MoveTogether(Flock::default()),
            EffectKind::StepTogether => Self::StepTogether {
                picks,
                way: Direction::North,
            },
            EffectKind::Signal => Self::signal_nobody(false),
            EffectKind::SignalOtherwise => Self::signal_nobody(true),
            EffectKind::WalkTo => Self::WalkTo {
                picks,
                users,
                is_at_once: false,
            },
            EffectKind::Sit => Self::bid(Bidding::Sit),
            EffectKind::LieDown => Self::bid(Bidding::LieDown),
            EffectKind::Hurry => Self::bid(Bidding::Hurry),
            EffectKind::Push => Self::Push {
                users,
                push: Push::default(),
            },
            EffectKind::PushFar => Self::push_by_one(),
            EffectKind::Freeze => Self::Freeze {
                users,
                freeze: Freeze::default(),
            },
            EffectKind::Thaw => Self::Thaw(users),
            EffectKind::Bring => Self::Bring { picks, users },
            EffectKind::PutOn => Self::put_nobody_on(),
            EffectKind::Give => Self::give_nothing(),
            EffectKind::Take => Self::Take(Subject::default()),
            EffectKind::Change => Self::change_nothing(),
            EffectKind::Tabulate => Self::Tabulate(Box::default()),
            EffectKind::Message => Self::Message(Letter::fresh()),
            EffectKind::Frame => Self::Frame(Frame::fresh()),
            EffectKind::Cue(kind) => Self::Cue(Box::new(Cue::fresh(kind))),
            EffectKind::Grant(kind) => Self::Grant(Gift::fresh(kind)),
            EffectKind::Raffle => Self::Raffle(Box::default()),
            EffectKind::Pay(keeps) => Self::Pay(Box::new(Payout::fresh(keeps))),
            EffectKind::Deal => Self::Deal(Box::default()),
            EffectKind::Rescind => Self::Rescind(Rescission::default()),
            EffectKind::Play(kind) => Self::Play(Play::fresh(kind)),
            EffectKind::Supply(kind) => Self::Supply(Box::new(Supply::fresh(kind))),
            EffectKind::Media(kind) => Self::Media(Box::new(Media::fresh(kind))),
            EffectKind::Treat(kind) => Self::Treat(Box::new(Treat::fresh(kind))),
            EffectKind::Approach(kind) => Self::Approach(Box::new(Approach::fresh(kind))),
            EffectKind::Progress(kind) => Self::Progress(Box::new(Progress::fresh(kind))),
            EffectKind::Enrol(kind) => Self::Enrol(Enrolling::fresh(kind)),
            EffectKind::Look(kind) => Self::Look(Box::new(Look::fresh(kind))),
            EffectKind::Tune(kind) => Self::Tune(Tuning::fresh(kind)),
            EffectKind::Style(kind) => Self::Style(Box::new(Style::fresh(kind))),
            EffectKind::Direct(kind) => Self::Direct(Box::new(Directive::fresh(kind))),
            EffectKind::Film(kind) => Self::Film(Box::new(Film::fresh(kind))),
            EffectKind::Window { opens } => Self::Window(WindowDeed::fresh(opens)),
            EffectKind::Gather => Self::gather_nothing(),
        }
    }

    fn gather_nothing() -> Self {
        Self::Gather {
            picks: Picks::default(),
            onto: Picks::default(),
        }
    }

    const fn kind(&self) -> EffectKind {
        match self {
            Self::Toggle { .. } => EffectKind::Toggle,
            Self::Shuffle(_) => EffectKind::Shuffle,
            Self::ResetTimers => EffectKind::ResetTimers,
            Self::Dim => EffectKind::Dim,
            Self::Say {
                is_negative: false, ..
            } => EffectKind::Say,
            Self::Say { .. } => EffectKind::SayOtherwise,
            Self::Note(Note {
                is_negative: false, ..
            }) => EffectKind::Note,
            Self::Note(_) => EffectKind::NoteOtherwise,
            Self::Teleport { .. } => EffectKind::Teleport,
            Self::Kick { .. } => EffectKind::Kick,
            Self::Call {
                is_negative: false, ..
            } => EffectKind::Call,
            Self::Call { .. } => EffectKind::CallOtherwise,
            Self::Restore(_) => EffectKind::Restore,
            Self::Move { .. } => EffectKind::Move,
            Self::Chase(_) => EffectKind::Chase,
            Self::Flee(_) => EffectKind::Flee,
            Self::Patrol(_) => EffectKind::Patrol,
            Self::Join { .. } => EffectKind::Join,
            Self::Shift { .. } => EffectKind::Shift,
            Self::Raise { .. } => EffectKind::Raise,
            Self::MoveTogether(_) => EffectKind::MoveTogether,
            Self::StepTogether { .. } => EffectKind::StepTogether,
            Self::Signal {
                is_negative: false, ..
            } => EffectKind::Signal,
            Self::Signal { .. } => EffectKind::SignalOtherwise,
            Self::WalkTo { .. } => EffectKind::WalkTo,
            Self::Bid { what, .. } => match what {
                Bidding::Sit => EffectKind::Sit,
                Bidding::LieDown => EffectKind::LieDown,
                Bidding::Hurry => EffectKind::Hurry,
            },
            Self::Push { .. } => EffectKind::Push,
            Self::PushFar { .. } => EffectKind::PushFar,
            Self::Freeze { .. } => EffectKind::Freeze,
            Self::Thaw(_) => EffectKind::Thaw,
            Self::Bring { .. } => EffectKind::Bring,
            Self::PutOn { .. } => EffectKind::PutOn,
            Self::Gather { .. } => EffectKind::Gather,
            Self::Give { .. } => EffectKind::Give,
            Self::Take(_) => EffectKind::Take,
            Self::Change { .. } => EffectKind::Change,
            Self::Tabulate(_) => EffectKind::Tabulate,
            Self::Message(_) => EffectKind::Message,
            Self::Frame(_) => EffectKind::Frame,
            Self::Cue(cue) => EffectKind::Cue(cue.act.kind()),
            Self::Grant(gift) => EffectKind::Grant(gift.what.kind()),
            Self::Raffle(_) => EffectKind::Raffle,
            Self::Pay(payout) => EffectKind::Pay(payout.what.keeps()),
            Self::Deal(_) => EffectKind::Deal,
            Self::Rescind(_) => EffectKind::Rescind,
            Self::Play(play) => EffectKind::Play(play.kind()),
            Self::Supply(supply) => EffectKind::Supply(supply.kind()),
            Self::Media(media) => EffectKind::Media(media.kind()),
            Self::Treat(treat) => EffectKind::Treat(treat.kind()),
            Self::Approach(approach) => EffectKind::Approach(approach.kind()),
            Self::Progress(progress) => EffectKind::Progress(progress.kind()),
            Self::Enrol(enrolling) => EffectKind::Enrol(enrolling.kind()),
            Self::Look(look) => EffectKind::Look(look.kind()),
            Self::Tune(tuning) => EffectKind::Tune(tuning.kind()),
            Self::Style(style) => EffectKind::Style(style.kind()),
            Self::Direct(directive) => EffectKind::Direct(directive.kind()),
            Self::Film(film) => EffectKind::Film(film.shot.kind()),
            Self::Window(deed) => EffectKind::Window { opens: deed.opens },
        }
    }

    /// The same after the box was set to something else. What was won counts on where it gives the same as before.
    pub(super) fn after(self, before: &Setup) -> Self {
        match (self, before) {
            (
                Self::Raffle(mut raffle),
                Setup::Effect(Effect {
                    deed: Self::Raffle(before),
                    ..
                }),
            ) if raffle.goes_on(before) => {
                raffle.won = before.won;
                Self::Raffle(raffle)
            }
            (deed, _) => deed,
        }
    }

    /// Whether it is for when the conditions are not met.
    pub(crate) const fn is_negative(&self) -> bool {
        matches!(
            self,
            Self::Say {
                is_negative: true,
                ..
            } | Self::Call {
                is_negative: true,
                ..
            } | Self::Signal {
                is_negative: true,
                ..
            } | Self::Note(Note {
                is_negative: true,
                ..
            })
        )
    }

    /// Whether it is about whoever set the trigger off, and does nothing if nobody did.
    pub(crate) fn needs_somebody(&self) -> bool {
        match self {
            Self::Say { message, .. } => matches!(message.users, UserSource::Trigger),
            Self::Teleport { users, .. }
            | Self::Kick { users, .. }
            | Self::WalkTo { users, .. }
            | Self::Bid { users, .. }
            | Self::Push { users, .. }
            | Self::PushFar { users, .. }
            | Self::Freeze { users, .. }
            | Self::Thaw(users)
            | Self::Bring { users, .. }
            | Self::PutOn { users, .. } => matches!(users, UserSource::Trigger),
            Self::Change { what, by, .. } => {
                what.needs_somebody() || (by.is_variable && by.what.needs_somebody())
            }
            Self::Tabulate(upkeep) => upkeep.needs_somebody(),
            Self::Cue(cue) => cue.needs_somebody(),
            Self::Grant(gift) => matches!(gift.users, UserSource::Trigger),
            Self::Raffle(raffle) => matches!(raffle.users, UserSource::Trigger),
            Self::Pay(payout) => matches!(payout.users, UserSource::Trigger),
            Self::Play(play) => play.needs_somebody(),
            Self::Supply(supply) => supply.needs_somebody(),
            Self::Media(media) => media.needs_somebody(),
            Self::Treat(treat) => matches!(treat.users(), UserSource::Trigger),
            Self::Approach(approach) => approach.needs_somebody(),
            Self::Progress(progress) => progress.needs_somebody(),
            Self::Enrol(enrolling) => matches!(enrolling.users, UserSource::Trigger),
            Self::Look(look) => look.needs_somebody(),
            Self::Style(style) => style.needs_somebody(),
            Self::Direct(directive) => matches!(directive.users(), UserSource::Trigger),
            Self::Film(film) => film.needs_somebody(),
            Self::Window(deed) => matches!(deed.users, UserSource::Trigger),
            _ => false,
        }
    }

    /// Whether people read something that other things can be written into.
    pub(crate) const fn is_worded(&self) -> bool {
        match self {
            Self::Say { .. } | Self::Kick { .. } | Self::Bid { .. } => true,
            Self::Cue(cue) => cue.is_worded(),
            Self::Direct(directive) => directive.is_worded(),
            Self::Treat(treat) => matches!(&**treat, Treat::Hold(_)),
            _ => false,
        }
    }

    /// Whether it rests for half a second after it, as whatever moves something a step at a time does.
    pub(crate) const fn rests(&self) -> bool {
        match self {
            Self::Chase(_)
            | Self::Flee(_)
            | Self::Patrol(_)
            | Self::Join { .. }
            | Self::MoveTogether(_)
            | Self::StepTogether { .. }
            | Self::Push { .. }
            | Self::PushFar { .. }
            | Self::Gather { .. }
            | Self::Approach(_) => true,
            Self::Cue(cue) => cue.rests(),
            Self::Treat(treat) => matches!(&**treat, Treat::SendOff(_)),
            _ => false,
        }
    }

    fn mentions(&self, id: ItemId) -> bool {
        let has = |picks: &Picks| picks.items.contains(&id);
        match self {
            Self::Toggle { picks, .. }
            | Self::Shuffle(picks)
            | Self::Teleport { picks, .. }
            | Self::Call { picks, .. }
            | Self::Move { picks, .. }
            | Self::Chase(picks)
            | Self::Flee(picks)
            | Self::Join { picks, .. }
            | Self::Shift { picks, .. }
            | Self::Raise { picks, .. }
            | Self::MoveTogether(Flock { picks, .. })
            | Self::StepTogether { picks, .. }
            | Self::WalkTo { picks, .. }
            | Self::Bring { picks, .. }
            | Self::PutOn { picks, .. } => picks.items.contains(&id),
            Self::Gather { picks, onto } => picks.items.contains(&id) || onto.items.contains(&id),
            Self::Give { what, .. } | Self::Take(what) => what.furni.items.contains(&id),
            Self::Change { what, by, .. } => {
                what.furni.items.contains(&id) || by.what.furni.items.contains(&id)
            }
            Self::Tabulate(upkeep) => upkeep.items.contains(&id),
            Self::Pay(payout) => {
                payout.chests.items.contains(&id) || payout.amount.what.furni.items.contains(&id)
            }
            Self::Deal(dealing) => dealing.picks().any(|picks| picks.items.contains(&id)),
            Self::Rescind(rescission) => rescission.contracts.items.contains(&id),
            Self::Play(play) => {
                let picks = play.picks();
                picks.is_some_and(|picks| picks.items.contains(&id))
            }
            Self::Supply(supply) => supply.picks().into_iter().any(has),
            Self::Media(media) => media.picks().any(has),
            Self::Treat(treat) => treat.picks().into_iter().any(has),
            Self::Approach(approach) => approach.picks().any(has),
            Self::Look(look) => look.furni.items.contains(&id),
            Self::Film(film) => film.mentions(id),
            Self::Window(deed) => deed.picks.items.contains(&id),
            Self::Tune(tuning) => {
                let picks = tuning.picks();
                picks.is_some_and(|picks| picks.items.contains(&id))
            }
            Self::Style(style) => {
                let picks = style.picks();
                picks.is_some_and(|picks| picks.items.contains(&id))
            }
            Self::Restore(snapshot) => snapshot.looks.iter().any(|looks| looks.id == id),
            Self::Patrol(patrol) => patrol.courses.iter().any(|course| course.id == id),
            Self::Signal { signal, .. } => {
                signal.antennas.items.contains(&id) || signal.furni.items.contains(&id)
            }
            Self::Message(letter) => letter.links.items.contains(&id),
            Self::Cue(cue) => cue
                .act
                .picks()
                .is_some_and(|picks| picks.items.contains(&id)),
            Self::Frame(frame) => frame.links.items.contains(&id) || frame.furni.contains(&id),
            Self::ResetTimers
            | Self::Dim
            | Self::Say { .. }
            | Self::Note(_)
            | Self::Kick { .. }
            | Self::Bid { .. }
            | Self::Push { .. }
            | Self::PushFar { .. }
            | Self::Freeze { .. }
            | Self::Grant(_)
            | Self::Raffle(_)
            | Self::Direct(_)
            | Self::Progress(_)
            | Self::Enrol(_)
            | Self::Thaw(_) => false,
        }
    }

    fn forget(&mut self, id: ItemId) {
        let drop_from = |picks: &mut Picks| picks.items.retain(|item| *item != id);
        match self {
            Self::Toggle { picks, .. }
            | Self::Shuffle(picks)
            | Self::Teleport { picks, .. }
            | Self::Call { picks, .. }
            | Self::Move { picks, .. }
            | Self::Chase(picks)
            | Self::Flee(picks)
            | Self::Join { picks, .. }
            | Self::Shift { picks, .. }
            | Self::Raise { picks, .. }
            | Self::MoveTogether(Flock { picks, .. })
            | Self::StepTogether { picks, .. }
            | Self::WalkTo { picks, .. }
            | Self::Bring { picks, .. }
            | Self::PutOn { picks, .. } => picks.items.retain(|item| *item != id),
            Self::Gather { picks, onto } => {
                picks.items.retain(|item| *item != id);
                onto.items.retain(|item| *item != id);
            }
            Self::Take(what) => what.furni.items.retain(|item| *item != id),
            Self::Tabulate(upkeep) => upkeep.items.retain(|item| *item != id),
            Self::Give {
                what, number: by, ..
            }
            | Self::Change { what, by, .. } => {
                what.furni.items.retain(|item| *item != id);
                by.what.furni.items.retain(|item| *item != id);
            }
            Self::Restore(snapshot) => snapshot.looks.retain(|looks| looks.id != id),
            Self::Patrol(patrol) => patrol.courses.retain(|course| course.id != id),
            Self::Signal { signal, .. } => {
                signal.antennas.items.retain(|item| *item != id);
                signal.furni.items.retain(|item| *item != id);
            }
            Self::Message(letter) => letter.links.items.retain(|link| *link != id),
            Self::Cue(cue) => {
                if let Some(picks) = cue.act.picks_mut() {
                    picks.items.retain(|item| *item != id);
                }
            }
            Self::Pay(payout) => {
                payout.chests.items.retain(|item| *item != id);
                payout.amount.what.furni.items.retain(|item| *item != id);
            }
            Self::Deal(dealing) => {
                for picks in dealing.picks_mut() {
                    picks.items.retain(|item| *item != id);
                }
            }
            Self::Rescind(rescission) => {
                rescission.contracts.items.retain(|item| *item != id);
            }
            Self::Play(play) => {
                if let Some(picks) = play.picks_mut() {
                    picks.items.retain(|item| *item != id);
                }
            }
            Self::Supply(supply) => supply.picks_mut().into_iter().for_each(drop_from),
            Self::Media(media) => media.picks_mut().for_each(drop_from),
            Self::Treat(treat) => treat.picks_mut().into_iter().for_each(drop_from),
            Self::Approach(approach) => approach.picks_mut().for_each(drop_from),
            Self::Look(look) => look.furni.items.retain(|item| *item != id),
            Self::Film(film) => film.forget(id),
            Self::Window(deed) => deed.picks.items.retain(|item| *item != id),
            Self::Tune(tuning) => {
                if let Some(picks) = tuning.picks_mut() {
                    picks.items.retain(|item| *item != id);
                }
            }
            Self::Style(style) => {
                if let Some(picks) = style.picks_mut() {
                    picks.items.retain(|item| *item != id);
                }
            }
            Self::Frame(frame) => {
                frame.links.items.retain(|link| *link != id);
                frame.furni.retain(|item| *item != id);
            }
            Self::ResetTimers
            | Self::Dim
            | Self::Say { .. }
            | Self::Note(_)
            | Self::Kick { .. }
            | Self::Bid { .. }
            | Self::Push { .. }
            | Self::PushFar { .. }
            | Self::Freeze { .. }
            | Self::Grant(_)
            | Self::Raffle(_)
            | Self::Direct(_)
            | Self::Progress(_)
            | Self::Enrol(_)
            | Self::Thaw(_) => {}
        }
    }
}

impl Check {
    /// The same after the box was set to something else. An article that somebody typed stays as long as nothing is picked in
    /// its place.
    pub(super) fn after(mut self, before: &Setup) -> Self {
        if let Self::Stored(stored) = &mut self
            && let Some(sorts) = &mut stored.sorts
            && let Setup::Condition(Condition {
                check: Self::Stored(before),
                ..
            }) = before
            && let Some(before) = &before.sorts
            && sorts.picks.source == FurniSource::Picked
            && sorts.picks.items.is_empty()
        {
            sorts.article = before.article;
        }
        self
    }

    /// Whether there are so many people: from one number to the other, whichever is the greater, and
    /// neither more than a thousand.
    #[must_use]
    pub fn crowd(one: i32, other: i32, users: UserSource) -> Self {
        let bounded = |number: i32| u16::try_from(number.clamp(0, 1_000)).unwrap_or_default();
        let (one, other) = (bounded(one), bounded(other));
        Self::Crowd {
            least: one.min(other),
            most: one.max(other),
            users,
        }
    }

    /// As near to this many as can be counted.
    #[must_use]
    pub fn quantity(number: i32) -> u8 {
        u8::try_from(number.clamp(0, 100)).unwrap_or_default()
    }

    fn fresh(kind: CheckKind, is_negated: bool) -> Self {
        let picks = Picks::default();
        match kind {
            CheckKind::Has => Self::Has {
                what: Subject::default(),
                by_row: false,
                quantifier: Quantifier::All,
            },
            CheckKind::Compares => Self::Compares {
                what: Subject::default(),
                order: Order::Same,
                with: Operand::default(),
                quantifier: Quantifier::All,
            },
            CheckKind::Survey => Self::Survey(Box::default()),
            CheckKind::Badge { is_worn } => Self::Wealth {
                has: Wealth::badge(is_worn),
                users: UserSource::Trigger,
                quantifier: Quantifier::Any,
            },
            CheckKind::Fund(of) => Self::Wealth {
                has: Wealth::fund(of),
                users: UserSource::Trigger,
                quantifier: Quantifier::All,
            },
            CheckKind::Stored { is_by_sort } => Self::Stored(Box::new(Stored::fresh(is_by_sort))),
            CheckKind::Stock => Self::Stock(Stock {
                quantifier: Quantifier::Any,
                ..Stock::default()
            }),
            CheckKind::Aged => Self::Aged(Age {
                time: Operand::fresh(),
                ..Age::default()
            }),
            CheckKind::Matches => Self::Matches(Snapshot::default()),
            CheckKind::Game(kind) => Self::Game(GameCheck::fresh(kind)),
            CheckKind::Timing(kind) => Self::Timing(Timing::fresh(kind)),
            CheckKind::Place(kind) => Self::Place(PlaceCheck::fresh(kind)),
            CheckKind::Person(kind) => Self::Person(Box::new(PersonCheck::fresh(kind))),
            CheckKind::Filmed => Self::Filmed {
                users: UserSource::Trigger,
                quantifier: Quantifier::All,
            },
            CheckKind::Windows => Self::Windows(WindowCheck {
                picks: windows_of(Vec::new()),
                users: UserSource::Trigger,
                by_group: false,
                quantifier: Quantifier::All,
            }),
            CheckKind::Stands => Self::Stands {
                picks,
                users: UserSource::Trigger,
                quantifier: Quantifier::All,
            },
            CheckKind::Occupied => Self::Occupied {
                picks,
                quantifier: Quantifier::Any,
            },
            CheckKind::Covered => Self::Covered {
                picks,
                quantifier: Quantifier::Any,
            },
            CheckKind::MovesFit => Self::MovesFit,
            CheckKind::Before => Self::Before(0),
            CheckKind::After => Self::After(0),
            CheckKind::Crowd => {
                let (least, most) = if is_negated { (10, 20) } else { (0, 50) };
                Self::Crowd {
                    least,
                    most,
                    users: UserSource::Trigger,
                }
            }
            CheckKind::Alike => Self::Alike {
                picks,
                others: Picks::default(),
                quantifier: Quantifier::All,
            },
            CheckKind::Count => Self::Count {
                comparison: Comparison::Equal,
                quantity: 0,
                of: Source::default(),
                items: Vec::new(),
            },
            CheckKind::Frozen => Self::people(Being::Frozen(0), Quantifier::Any),
            CheckKind::Wearing => Self::people(Being::Wearing(0), Quantifier::Any),
            CheckKind::Holding => Self::people(Being::Holding(0), Quantifier::All),
            CheckKind::Facing => Self::people(Being::Facing(0), Quantifier::All),
        }
    }

    const fn people(are: Being, quantifier: Quantifier) -> Self {
        Self::People {
            are,
            users: UserSource::Trigger,
            quantifier,
        }
    }

    const fn kind(&self) -> CheckKind {
        match self {
            Self::Matches(_) => CheckKind::Matches,
            Self::Game(check) => CheckKind::Game(check.kind()),
            Self::Timing(timing) => CheckKind::Timing(timing.kind()),
            Self::Place(check) => CheckKind::Place(check.kind()),
            Self::Person(check) => CheckKind::Person(check.kind()),
            Self::Filmed { .. } => CheckKind::Filmed,
            Self::Windows(_) => CheckKind::Windows,
            Self::Stands { .. } => CheckKind::Stands,
            Self::Occupied { .. } => CheckKind::Occupied,
            Self::Covered { .. } => CheckKind::Covered,
            Self::MovesFit => CheckKind::MovesFit,
            Self::Before(_) => CheckKind::Before,
            Self::After(_) => CheckKind::After,
            Self::Crowd { .. } => CheckKind::Crowd,
            Self::Alike { .. } => CheckKind::Alike,
            Self::Count { .. } => CheckKind::Count,
            Self::Has { .. } => CheckKind::Has,
            Self::Compares { .. } => CheckKind::Compares,
            Self::Aged(_) => CheckKind::Aged,
            Self::Survey(_) => CheckKind::Survey,
            Self::Wealth {
                has: Wealth::Badge { is_worn, .. },
                ..
            } => CheckKind::Badge { is_worn: *is_worn },
            Self::Wealth {
                has: Wealth::Fund { of, .. },
                ..
            } => CheckKind::Fund(*of),
            Self::Stock(_) => CheckKind::Stock,
            Self::Stored(stored) => CheckKind::Stored {
                is_by_sort: stored.sorts.is_some(),
            },
            Self::People { are, .. } => match are {
                Being::Frozen(_) => CheckKind::Frozen,
                Being::Wearing(_) => CheckKind::Wearing,
                Being::Holding(_) => CheckKind::Holding,
                Being::Facing(_) => CheckKind::Facing,
            },
        }
    }
}

impl Extra {
    /// How long the stack is limited for unless somebody says otherwise, in thousandths of a second.
    const USUAL_WINDOW: u32 = 1_000;

    /// How long furniture takes to slide to where it is moved, in thousandths of a second.
    pub const USUAL_PACE: u16 = 500;

    fn fresh(kind: ExtraKind) -> Self {
        match kind {
            ExtraKind::Random => Self::Random { pick: 1, skip: 0 },
            ExtraKind::Unseen => Self::Unseen,
            ExtraKind::OrEval => Self::OrEval {
                tally: Tally::All,
                value: 1,
                picks: Picks::default(),
            },
            ExtraKind::InOrder => Self::InOrder,
            ExtraKind::Limit => Self::Limit {
                times: 1,
                window: Self::USUAL_WINDOW,
            },
            ExtraKind::Still => Self::Still,
            ExtraKind::Pace => Self::Pace(Self::USUAL_PACE),
            ExtraKind::Carry => Self::Carry {
                by_square: false,
                users: Reach::Room,
            },
            ExtraKind::Physics => Self::Physics(Physics::default()),
            ExtraKind::Curve => Self::Curve(Curve::default()),
            ExtraKind::Throw => Self::Throw(Throw::default()),
            ExtraKind::FilterFurni => Self::Filter(Filter::new(false)),
            ExtraKind::FilterPeople => Self::Filter(Filter::new(true)),
            ExtraKind::RankFurni => Self::Rank(Ranking::new(Holder::Furni)),
            ExtraKind::RankPeople => Self::Rank(Ranking::new(Holder::User)),
            ExtraKind::InsertPeople => {
                Self::Insert(Insert::fresh(Written::People(UserSource::Trigger)))
            }
            ExtraKind::InsertFurni => Self::Insert(Insert::fresh(Written::Furni(Picks::default()))),
            ExtraKind::InsertNumber => Self::Insert(Insert::fresh(Written::Number {
                what: Subject::default(),
                in_words: false,
            })),
            ExtraKind::Catch => Self::Catch(Catcher::default()),
            ExtraKind::Bookmark => Self::Bookmark(Box::default()),
            ExtraKind::Stocktaking => Self::Stocktaking(Box::default()),
            ExtraKind::Contract(kind) => Self::Contract(Box::new(Contract::fresh(kind))),
            ExtraKind::Captions => Self::Captions(Captions::default()),
            ExtraKind::Levels => Self::Levels(Levels::default()),
            ExtraKind::Calendar => Self::Calendar(Calendar::default()),
            ExtraKind::Speaker => Self::Speaker(Speaker::default()),
            ExtraKind::Notice => Self::Notice(Notice::default()),
            ExtraKind::Share => Self::Share(Ticks::default()),
            ExtraKind::Import => Self::Import(Ticks::default()),
            ExtraKind::Gauge(kind) => Self::Gauge(Box::new(Gauge::unset(kind))),
            ExtraKind::Leaderboard => Self::Leaderboard(None),
            ExtraKind::WebApi => Self::WebApi(Box::default()),
            ExtraKind::Button => Self::Button(Box::default()),
            ExtraKind::Achievements => Self::Achievements(Vec::new()),
            ExtraKind::Label => Self::Label(Label::default()),
        }
    }

    const fn kind(&self) -> ExtraKind {
        match self {
            Self::Random { .. } => ExtraKind::Random,
            Self::Unseen => ExtraKind::Unseen,
            Self::OrEval { .. } => ExtraKind::OrEval,
            Self::InOrder => ExtraKind::InOrder,
            Self::Limit { .. } => ExtraKind::Limit,
            Self::Still => ExtraKind::Still,
            Self::Pace(_) => ExtraKind::Pace,
            Self::Carry { .. } => ExtraKind::Carry,
            Self::Physics(_) => ExtraKind::Physics,
            Self::Curve(_) => ExtraKind::Curve,
            Self::Throw(_) => ExtraKind::Throw,
            Self::Filter(Filter {
                of_people: false, ..
            }) => ExtraKind::FilterFurni,
            Self::Filter(_) => ExtraKind::FilterPeople,
            Self::Rank(ranking) if matches!(ranking.of, Holder::Furni) => ExtraKind::RankFurni,
            Self::Rank(_) => ExtraKind::RankPeople,
            Self::Insert(insert) => match insert.what {
                Written::People(_) => ExtraKind::InsertPeople,
                Written::Furni(_) => ExtraKind::InsertFurni,
                Written::Number { .. } => ExtraKind::InsertNumber,
            },
            Self::Catch(_) => ExtraKind::Catch,
            Self::Bookmark(_) => ExtraKind::Bookmark,
            Self::Stocktaking(_) => ExtraKind::Stocktaking,
            Self::Contract(contract) => ExtraKind::Contract(contract.kind),
            Self::Captions(_) => ExtraKind::Captions,
            Self::Levels(_) => ExtraKind::Levels,
            Self::Calendar(_) => ExtraKind::Calendar,
            Self::Speaker(_) => ExtraKind::Speaker,
            Self::Notice(_) => ExtraKind::Notice,
            Self::Share(_) => ExtraKind::Share,
            Self::Import(_) => ExtraKind::Import,
            Self::Gauge(gauge) => ExtraKind::Gauge(gauge.kind),
            Self::Leaderboard(_) => ExtraKind::Leaderboard,
            Self::WebApi(_) => ExtraKind::WebApi,
            Self::Button(_) => ExtraKind::Button,
            Self::Achievements(_) => ExtraKind::Achievements,
            Self::Label(_) => ExtraKind::Label,
        }
    }

    /// Some effects to be picked by chance, as near to these numbers as can be.
    #[must_use]
    pub fn random(pick: i32, skip: i32) -> Self {
        Self::Random {
            pick: u8::try_from(pick.clamp(1, 100)).unwrap_or(1),
            skip: u8::try_from(skip.clamp(0, 100)).unwrap_or_default(),
        }
    }

    /// A time for furniture to slide in that is as near to this as can be, in thousandths of a second.
    #[must_use]
    pub fn pace(time: i32) -> Self {
        Self::Pace(u16::try_from(time.clamp(50, 2_000)).unwrap_or(Self::USUAL_PACE))
    }

    /// A limit as near to these numbers as can be, the second in thousandths of a second.
    #[must_use]
    pub fn limit(times: i32, window: i32) -> Self {
        const STEP: i32 = 500;
        // To the nearest step, and up from half way.
        let rounded = window.clamp(STEP, 10_000) + STEP.div_euclid(2);
        Self::Limit {
            times: u8::try_from(times.clamp(1, 100)).unwrap_or(1),
            window: (rounded - rounded % STEP).unsigned_abs(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Delay;

    #[test]
    fn a_delay_is_as_long_as_it_may_be_at_most() {
        let within = |number, most| Delay::of(number).map(|delay| delay.within(most).number());
        for (number, most, right) in [
            (100, 60, 60),
            (60, 60, 60),
            (-60_000, 60, -30_000),
            (-50, 60, -50),
            (5, -1, 0),
            (-50, -1, 0),
        ] {
            assert_eq!(within(number, most), Some(right), "{number} within {most}");
        }
    }
}
