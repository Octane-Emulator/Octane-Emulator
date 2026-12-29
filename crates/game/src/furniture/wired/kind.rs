//! Which boxes there are.

use super::approach::ApproachKind;
use super::bot::{ActKind, CastSource};
use super::contract::ContractKind;
use super::directive::DirectiveKind;
use super::enrolling::EnrollingKind;
use super::film::ShotKind;
use super::game::{GameCheckKind, PlayKind};
use super::gift::{BoonKind, Fund};
use super::happening::HappeningKind;
use super::hours::TimingKind;
use super::look::LookKind;
use super::media::MediaKind;
use super::menu;
use super::person::{Company, PersonKind};
use super::place::PlaceCheckKind;
use super::progress::ProgressKind;
use super::pursuit::Aim;
use super::source::{FurniSource, UserSource, WHOLE_ROOM};
use super::style::StyleKind;
use super::supply::SupplyKind;
use super::treat::TreatKind;
use super::tuning::TuningKind;
use super::variable::Holder;
use crate::furniture::chest::Keeps;
use crate::room::profile::Gender;

/// What a box does in a stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// It waits for something to happen.
    Trigger,
    /// It does something about it.
    Effect,
    /// It says whether to.
    Condition,
    /// It says how to.
    Extra,
    /// It finds what the others are about.
    Selector,
    /// It makes a variable, and does nothing in a stack.
    Maker,
}

impl Family {
    /// Whether it lights up with the stack it lies in, for it goes for an extra there.
    pub(crate) const fn is_extra(self) -> bool {
        matches!(self, Self::Extra | Self::Maker)
    }
}

/// A kind of box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoxKind {
    /// A trigger.
    Trigger(TriggerKind),
    /// An effect.
    Effect(EffectKind),
    /// A condition.
    Condition {
        /// What it looks at.
        what: CheckKind,
        /// Whether it wants the opposite.
        is_negated: bool,
    },
    /// An extra.
    Extra(ExtraKind),
    /// A selector.
    Selector(SelectorKind),
    /// A maker of variables that something of this sort has.
    Maker(Holder),
    /// One that has a variable of another room be one of this.
    Reference,
    /// One that has a variable go by one more name.
    Echo,
    /// One that stands for whichever variable is called for.
    Pointer,
    /// One that has quests or tasks of the day be variables.
    Pursuit(Aim),
}

/// What a trigger waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TriggerKind {
    /// Somebody says something.
    Says,
    /// Somebody walks onto furniture.
    WalksOn,
    /// Somebody walks off furniture.
    WalksOff,
    /// Somebody clicks furniture.
    Clicks,
    /// Somebody changes the state of furniture by using it.
    Toggled,
    /// The state of furniture changes, whoever or whatever did it.
    Changed,
    /// Some time goes by, again and again.
    Every,
    /// The same, for times of less than a second.
    EveryShort,
    /// The same, for long times.
    EveryLong,
    /// Some time has gone by since the clocks of the room were started.
    At,
    /// The same, for long times.
    AtLong,
    /// Somebody comes in.
    Enters,
    /// Somebody leaves.
    Leaves,
    /// A piece that wired moves runs into somebody.
    Collides,
    /// A bot walks onto furniture.
    BotArrives,
    /// A bot gets to somebody it has walked up to.
    BotMeets,
    /// A signal comes to an antenna.
    Signalled,
    /// Something gets a variable or loses it, or it changes.
    Varied,
    /// A message comes out of a Link.
    Message,
    /// A frame does.
    Frame,
    /// A deal is done.
    Dealt,
    /// Nothing has come of one.
    Undealt,
    /// A clock begins a round of the games.
    Began,
    /// One ends it.
    Over,
    /// Somebody has won.
    Won,
    /// Somebody else has.
    Lost,
    /// A team has scored enough.
    Scored,
    /// A clock comes to some time.
    Ticked,
    /// Somebody waves, dances or does something else that can be seen.
    Acts,
    /// Something else that people do, or that is done with them.
    Happens(HappeningKind),
}

/// What an effect does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectKind {
    /// It puts furniture in its next state.
    Toggle,
    /// It puts furniture in any of its states.
    Shuffle,
    /// It starts the clocks of the room again.
    ResetTimers,
    /// It switches the dimmer of the room.
    Dim,
    /// It shows somebody a message.
    Say,
    /// The same, when the conditions are not met.
    SayOtherwise,
    /// It writes something down for whoever builds with it.
    Note,
    /// The same, when the conditions are not met.
    NoteOtherwise,
    /// It takes people to furniture.
    Teleport,
    /// It shows people out.
    Kick,
    /// It has the stacks on other squares go off.
    Call,
    /// The same, when the conditions are not met.
    CallOtherwise,
    /// It puts furniture back the way it was when the box was set.
    Restore,
    /// It moves furniture by a square, and turns it.
    Move,
    /// It has furniture go after people.
    Chase,
    /// It has furniture run from people.
    Flee,
    /// It has furniture go on in one direction until something is in the way.
    Patrol,
    /// It moves the furniture that set the trigger off next to other furniture.
    Join,
    /// It moves furniture some squares along the walls.
    Shift,
    /// It raises or lowers furniture.
    Raise,
    /// It moves furniture all together to where somebody or something is.
    MoveTogether,
    /// It moves furniture by a square, all together.
    StepTogether,
    /// It sends a signal to antennas.
    Signal,
    /// The same, when the conditions are not met.
    SignalOtherwise,
    /// It has people walk to furniture.
    WalkTo,
    /// It has people sit down where they are.
    Sit,
    /// It has people lie down where they are.
    LieDown,
    /// It has people walk fast.
    Hurry,
    /// It pushes people by a square, and turns them.
    Push,
    /// It pushes them by several.
    PushFar,
    /// It holds people where they are.
    Freeze,
    /// It lets them go.
    Thaw,
    /// It moves furniture to people.
    Bring,
    /// It moves people to furniture.
    PutOn,
    /// It moves furniture to other furniture.
    Gather,
    /// A variable is given to something.
    Give,
    /// One is taken from it.
    Take,
    /// One that it has changes.
    Change,
    /// Something is done with the rows of one that is a table.
    Tabulate,
    /// A message goes through Links.
    Message,
    /// A frame does.
    Frame,
    /// Bots do something, or pets.
    Cue(ActKind),
    /// People get something of the hotel's, or lose it.
    Grant(BoonKind),
    /// They get one of several prizes.
    Raffle,
    /// They get something out of chests for this.
    Pay(Keeps),
    /// They are to deal by a contract.
    Deal,
    /// Whoever set it off is not to deal any more.
    Rescind,
    /// Something is done in the games of the room.
    Play(PlayKind),
    /// Furniture comes into the room or goes out of it, or people get some.
    Supply(SupplyKind),
    /// The room is heard and seen.
    Media(MediaKind),
    /// Something is done for people.
    Treat(TreatKind),
    /// Something finds its own way to something else.
    Approach(ApproachKind),
    /// People get further with something they achieve, or on a reward track.
    Progress(ProgressKind),
    /// They are asked to join a group, or put out of one.
    Enrol(EnrollingKind),
    /// Furniture or people come to look otherwise.
    Look(LookKind),
    /// Something about the room is adjusted.
    Tune(TuningKind),
    /// People wear something, or get a tag.
    Style(StyleKind),
    /// People are told something, or have to say or do it.
    Direct(DirectiveKind),
    /// The view of people is shown around, or something is shown on it.
    Film(ShotKind),
    /// Windows are opened for them, or closed.
    Window {
        /// Whether they are opened.
        opens: bool,
    },
}

/// What a condition looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckKind {
    /// Whether furniture is as it was when the box was set.
    Matches,
    /// Whether whoever it is about is on furniture.
    Stands,
    /// Whether anybody is on furniture.
    Occupied,
    /// Whether there is furniture on furniture.
    Covered,
    /// Whether all that the stack is about to move can go where it is to.
    MovesFit,
    /// Whether the clocks of the room have not come to some time yet.
    Before,
    /// Whether they are past it.
    After,
    /// Whether there are so many people.
    Crowd,
    /// Whether furniture is the same as other furniture.
    Alike,
    /// Whether so much furniture or so many people have been found.
    Count,
    /// Whether people are frozen.
    Frozen,
    /// Whether people have an effect on them.
    Wearing,
    /// Whether people have something in their hand.
    Holding,
    /// Whether people face some way.
    Facing,
    /// Something has a variable.
    Has,
    /// The variable it has compares with a number in some way.
    Compares,
    /// It has had it for some time.
    Aged,
    /// It is a table, and what is in it is as it is to be.
    Survey,
    /// Whether people have a badge.
    Badge {
        /// Whether they have to wear it.
        is_worn: bool,
    },
    /// Whether they have so much of something.
    Fund(Fund),
    /// Whether whoever set the trigger off has furniture like some other.
    Stock,
    /// How much there is in chests.
    Stored {
        /// Whether only furniture like some other counts.
        is_by_sort: bool,
    },
    /// How the games of the room go.
    Game(GameCheckKind),
    /// What time it is.
    Timing(TimingKind),
    /// Where furniture is, and how.
    Place(PlaceCheckKind),
    /// Something about people.
    Person(PersonKind),
    /// Whether wired shows their view around.
    Filmed,
    /// Whether they have windows open.
    Windows,
}

/// What an extra changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtraKind {
    /// Only some of the effects go off, by chance.
    Random,
    /// One effect goes off at a time, each before any does again.
    Unseen,
    /// How many of the conditions have to be met.
    OrEval,
    /// The effects go off one after the other as they lie.
    InOrder,
    /// How often the stack may go off.
    Limit,
    /// Furniture that is moved is put down where it goes, and does not slide there.
    Still,
    /// How long it takes to slide there.
    Pace,
    /// People go along with the furniture they are on.
    Carry,
    /// What furniture that is moved goes through, and what stops it.
    Physics,
    /// The curve it slides along.
    Curve,
    /// Furniture that is moved is thrown.
    Throw,
    /// Only some of the furniture that was found is left.
    FilterFurni,
    /// Only some of the people who were found are left.
    FilterPeople,
    /// Only the first of the furniture is, in the order of a variable.
    RankFurni,
    /// Only the first of the people are.
    RankPeople,
    /// Messages have the names of people in them.
    InsertPeople,
    /// They have the names of furniture.
    InsertFurni,
    /// They have what a variable is.
    InsertNumber,
    /// What is said in some place is a variable.
    Catch,
    /// A row of a table is marked for the others.
    Bookmark,
    /// It counts how much of some sorts of furniture there is in chests.
    Stocktaking,
    /// It is a contract, which says what people give and get.
    Contract(ContractKind),
    /// The numbers of a variable are called something.
    Captions,
    /// They are points, with which one gets to levels.
    Levels,
    /// They are times.
    Calendar,
    /// What goes through Links goes through others as well.
    Speaker,
    /// All messages of the room have something in them.
    Notice,
    /// What lies with a variable goes with it to other rooms.
    Share,
    /// It counts in this one.
    Import,
    /// What a variable is can be seen beside whoever has it.
    Gauge(GaugeKind),
    /// Everybody is shown who has the most of it.
    Leaderboard,
    /// Programs can get at the variables of the room over the web.
    WebApi,
    /// It is a button in a menu about people, or about furniture.
    Button,
    /// It names what boxes of the room can get people further with.
    Achievements,
    /// It is a note over a piece of furniture, and no box to clients.
    Label,
}

/// What such a thing looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GaugeKind {
    /// How much is left of something.
    Health,
    /// How far something has got.
    Progress,
    /// A badge with a level on it, and how far it is to the next.
    Level,
    /// A bar with a picture that says what it is of.
    Status,
    /// A great one.
    Boss,
    /// The number itself.
    Number,
}

impl GaugeKind {
    /// The number the client tells them apart by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Health => 0,
            Self::Progress => 1,
            Self::Level => 2,
            Self::Status => 3,
            Self::Boss => 4,
            Self::Number => 5,
        }
    }
}

/// What a selector finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectorKind {
    /// Furniture in part of the room.
    FurniIn,
    /// People in part of the room.
    PeopleIn,
    /// Furniture on some squares around somebody or something.
    FurniNear,
    /// People on some squares around somebody or something.
    PeopleNear,
    /// Furniture like some other.
    Alike,
    /// Furniture at some height.
    High,
    /// Furniture where other furniture is.
    OnFurni,
    /// People where furniture is.
    PeopleOnFurni,
    /// The furniture that was picked for it.
    These,
    /// The furniture that came along with a signal.
    FurniSignalled,
    /// The people that came along with a signal.
    PeopleSignalled,
    /// Some sorts of people.
    Sorts,
    /// Whoever plays a game.
    Players,
    /// Whoever does something.
    Doing,
    /// Whoever has one of some names.
    Named,
    /// Whoever has something in their hand.
    Holding,
    /// Whoever is in a group.
    Members,
    /// What the selectors in other stacks find.
    Elsewhere,
    /// Furniture that has a variable.
    FurniHaving,
    /// Whoever has one.
    PeopleHaving,
}

/// The sources furniture may come from in an effect or a condition.
const ANY_FURNI: &[i32] = &[
    FurniSource::Trigger.number(),
    FurniSource::Picked.number(),
    FurniSource::Selector.number(),
    FurniSource::Signal.number(),
];

/// The sources furniture may come from in a trigger, which itself says what set it off.
const TRIGGER_FURNI: &[i32] = &[FurniSource::Picked.number(), FurniSource::Selector.number()];

/// The sources furniture may come from where two lots are compared.
const EITHER_FURNI: &[i32] = &[
    FurniSource::Trigger.number(),
    FurniSource::Picked.number(),
    FurniSource::SecondPicks.number(),
    FurniSource::Selector.number(),
    FurniSource::Signal.number(),
];

/// The sources the client offers where it can be all furniture in the room as well. It has some among them
/// that come to nothing: nothing is picked for such a box.
const ALL_FURNI: &[i32] = &[
    FurniSource::Trigger.number(),
    FurniSource::Picked.number(),
    FurniSource::SecondPicks.number(),
    FurniSource::Selector.number(),
    FurniSource::Signal.number(),
    WHOLE_ROOM,
];

/// The sources furniture may come from where nothing has been found yet.
const FOUND_FURNI: &[i32] = &[
    FurniSource::Trigger.number(),
    FurniSource::Picked.number(),
    FurniSource::Signal.number(),
];

/// The sources furniture may come from where it is counted, and nothing can be picked for it.
const COUNTED_FURNI: &[i32] = &[
    FurniSource::Trigger.number(),
    FurniSource::Selector.number(),
    FurniSource::Signal.number(),
];

/// The sources people may come from.
const SOME_PEOPLE: &[i32] = &[
    UserSource::Trigger.number(),
    UserSource::Selector.number(),
    UserSource::Signal.number(),
];

/// A lot of people who may come from any of those.
const ANY_PEOPLE: &[Lot] = &[Lot {
    allowed: SOME_PEOPLE,
    usual: UserSource::Trigger.number(),
}];

/// The people whose view a box is about, and those it is about besides: up to three lots of them.
const VIEWERS: &[Lot] = &[Lot {
    allowed: SOME_PEOPLE,
    usual: UserSource::Trigger.number(),
}; 4];

/// So many lots of them.
const fn viewers(lots: usize) -> &'static [Lot] {
    VIEWERS.split_at(lots).0
}

/// The people somebody is looked for among, and those who are looked for.
const EITHER_PEOPLE: &[Lot] = &[
    Lot {
        allowed: SOME_PEOPLE,
        usual: UserSource::Trigger.number(),
    },
    Lot {
        allowed: &[
            UserSource::Trigger.number(),
            Company::NAMED,
            UserSource::Selector.number(),
            UserSource::Signal.number(),
        ],
        usual: Company::NAMED,
    },
];

/// The sources bots may come from.
const SOME_BOTS: &[i32] = &[
    UserSource::Trigger.number(),
    CastSource::Named.number(),
    UserSource::Selector.number(),
    UserSource::Signal.number(),
];

/// The bots who say something.
const BOTS: Lot = Lot {
    allowed: SOME_BOTS,
    usual: CastSource::Named.number(),
};

const ONLY_BOTS: &[Lot] = &[BOTS];

/// The same, and the people they do something for.
const BOTS_AND_PEOPLE: &[Lot] = &[
    BOTS,
    Lot {
        allowed: SOME_PEOPLE,
        usual: UserSource::Trigger.number(),
    },
];

/// The bots a trigger waits for.
const AWAITED_BOTS: &[Lot] = &[Lot {
    allowed: &[CastSource::Named.number(), UserSource::Selector.number()],
    usual: CastSource::Named.number(),
}];

/// The pets that are sent somewhere.
const PETS: &[Lot] = &[Lot {
    allowed: &[
        UserSource::Trigger.number(),
        CastSource::Named.number_for_pets(),
        UserSource::Selector.number(),
        UserSource::Signal.number(),
    ],
    usual: CastSource::Named.number_for_pets(),
}];

/// The same, where it is usually whom selectors find.
const CHOSEN_PEOPLE: &[Lot] = &[Lot {
    usual: UserSource::Selector.number(),
    allowed: SOME_PEOPLE,
}];

/// The sources people may come from where nobody has been found yet.
const FOUND_PEOPLE: &[Lot] = &[Lot {
    allowed: &[UserSource::Trigger.number(), UserSource::Signal.number()],
    usual: UserSource::Trigger.number(),
}];

/// The same as any, where it can be everybody in the room as well.
const ALL_PEOPLE: &[Lot] = &[Lot {
    allowed: &[
        UserSource::Trigger.number(),
        UserSource::Selector.number(),
        UserSource::Signal.number(),
        WHOLE_ROOM,
    ],
    usual: WHOLE_ROOM,
}];

/// The people whose variable something is about, and those whose variable that goes by.
const OWNERS: &[Lot] = &[
    Lot {
        allowed: SOME_PEOPLE,
        usual: UserSource::Trigger.number(),
    },
    Lot {
        allowed: SOME_PEOPLE,
        usual: UserSource::Selector.number(),
    },
];

/// How many pieces the client lets one pick for a box that is about furniture.
pub(super) const PICKS: i32 = 20;

/// How many it lets one pick for some of those that are not, and do nothing with them.
const IDLE_PICKS: i32 = 5;

/// A lot of furniture or of people a box is about. Sources have the client's numbers here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lot {
    /// The sources it may come from.
    pub(super) allowed: &'static [i32],
    /// Where it comes from unless somebody says otherwise.
    pub(super) usual: i32,
}

/// What the client has to know about a kind of box, whatever one of them is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Traits {
    /// The number of its form.
    pub(super) code: i32,
    /// How many pieces of furniture can be picked for it.
    pub(super) picks: i32,
    /// The lots of furniture the client offers sources for.
    pub(super) furni: &'static [Lot],
    /// The lots of people it offers them for.
    pub(super) people: &'static [Lot],
    /// Whether what is offered includes things on the wall.
    pub(super) offers_walls: bool,
    /// The numbers its form starts with, where the client has to be told.
    pub(super) numbers: &'static [i32],
    /// What a condition asks when it is about several: nothing, of furniture or of people.
    pub(super) quantifier: u8,
}

impl Traits {
    const fn of(code: i32, picks: i32) -> Self {
        Self {
            code,
            picks,
            furni: &[],
            people: &[],
            offers_walls: false,
            numbers: &[],
            quantifier: 0,
        }
    }

    const fn about(self, furni: &'static [Lot]) -> Self {
        Self { furni, ..self }
    }

    const fn and(self, people: &'static [Lot]) -> Self {
        Self { people, ..self }
    }

    const fn and_people(self) -> Self {
        self.and(ANY_PEOPLE)
    }

    const fn and_everybody(self) -> Self {
        self.and(ALL_PEOPLE)
    }

    const fn starting_with(self, numbers: &'static [i32]) -> Self {
        Self { numbers, ..self }
    }

    const fn and_walls(self) -> Self {
        Self {
            offers_walls: true,
            ..self
        }
    }

    /// Of one that gives people something out of chests, and may go by a variable of others.
    const fn paying(self) -> Self {
        self.about(PAYING_LOTS).and(OWNERS).and_walls()
    }

    /// Whether things on the wall can be picked. Where the client is offered no sources at all, it
    /// goes by the box itself, and they can.
    pub(super) const fn takes_walls(self) -> bool {
        self.offers_walls || (self.furni.is_empty() && self.people.is_empty())
    }
}

const TRIGGER_LOT: &[Lot] = &[Lot {
    allowed: TRIGGER_FURNI,
    usual: FurniSource::Picked.number(),
}];

const ONE_LOT: &[Lot] = &[Lot {
    allowed: ANY_FURNI,
    usual: FurniSource::Picked.number(),
}];

const TWO_LOTS: &[Lot] = &[
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Picked.number(),
    },
];

/// Links that are picked and nothing else.
const PICKED: Lot = Lot {
    allowed: &[FurniSource::Picked.number()],
    usual: FurniSource::Picked.number(),
};

const LINK_LOT: &[Lot] = &[PICKED];

/// Whatever says something on somebody's view, and the furniture whose variable a number is.
const SPEECH_LOTS: &[Lot] = &[
    Lot {
        allowed: ANY_FURNI,
        usual: FurniSource::Picked.number(),
    },
    SCANNED,
];

/// The furniture whose variables say how dark it gets and how large the spot is, and what that is on.
const DARKNESS_LOTS: &[Lot] = &[MODELS, SCANNED, MODELS];

/// The Links something goes through.
const SENDING: Lot = Lot {
    allowed: &[FurniSource::Picked.number(), FurniSource::Selector.number()],
    usual: FurniSource::Picked.number(),
};

const SENDING_LOT: &[Lot] = &[SENDING];

/// The furniture whose variable a row of a frame is about.
const ROW: Lot = Lot {
    allowed: &[
        FurniSource::Trigger.number(),
        FurniSource::SecondPicks.number(),
        FurniSource::Selector.number(),
        FurniSource::Signal.number(),
    ],
    usual: FurniSource::Trigger.number(),
};

/// The Links a frame goes through, and what each of its rows is about.
const FRAME_LOTS: &[Lot] = &[
    SENDING, ROW, ROW, ROW, ROW, ROW, ROW, ROW, ROW, ROW, ROW, ROW, ROW,
];

/// The people each of its rows is about.
const FRAME_PEOPLE: &[Lot] = &[Lot {
    allowed: SOME_PEOPLE,
    usual: UserSource::Trigger.number(),
}; 12];

/// What a selector starts from, and what a filter leaves some of.
const FOUND_LOT: &[Lot] = &[Lot {
    allowed: FOUND_FURNI,
    usual: FurniSource::Picked.number(),
}];

/// The furniture there are to be doubles of, which is always what was picked, what they come to, and the furniture
/// whose variable says what theirs is.
const DOUBLE_LOTS: &[Lot] = &[
    Lot {
        allowed: &[0, 100, 101, MODELS_NOW, 200, 201],
        usual: MODELS_NOW,
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Selector.number(),
    },
];

/// The number the client knows furniture by that is recorded as it is when a box is set.
const MODELS_NOW: i32 = 110;

/// The furniture that goes somewhere, and that which it goes to.
const APPROACH_LOTS: &[Lot] = &[
    Lot {
        allowed: ANY_FURNI,
        usual: FurniSource::Picked.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Picked.number(),
    },
];

/// The packs of sounds, and the furniture whose variable says which sound it is.
const SOUND_LOTS: &[Lot] = &[
    Lot {
        allowed: ANY_FURNI,
        usual: FurniSource::Picked.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
];

/// The people who hear a sound, and those whose variable says which it is.
const SOUND_PEOPLE: &[Lot] = &[Lot {
    allowed: SOME_PEOPLE,
    usual: UserSource::Trigger.number(),
}; 2];

/// What is counted.
const COUNTED_LOT: &[Lot] = &[Lot {
    allowed: COUNTED_FURNI,
    usual: FurniSource::Selector.number(),
}];

/// The antennas a signal goes to, and what goes along.
const SIGNAL_LOTS: &[Lot] = &[
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Picked.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Selector.number(),
    },
];

/// What has the variable that says how high a jump is.
const HOLDER_LOT: &[Lot] = &[Lot {
    allowed: ANY_FURNI,
    usual: FurniSource::Trigger.number(),
}];

/// The furniture whose variable something is about.
const OWNER_LOT: &[Lot] = &[Lot {
    allowed: EITHER_FURNI,
    usual: FurniSource::Trigger.number(),
}];

/// The same, and the furniture whose variable that goes by.
const OWNER_LOTS: &[Lot] = &[
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Selector.number(),
    },
];

/// What is moved, and where to.
const FLOCK_LOTS: &[Lot] = &[
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Picked.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
];

/// The chests something is given out of, and the furniture whose variable says how much.
const PAYING_LOTS: &[Lot] = &[
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Picked.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Selector.number(),
    },
];

/// The same where it is looked what is in them.
const CHEST_LOTS: &[Lot] = &[
    Lot {
        allowed: ANY_FURNI,
        usual: FurniSource::Picked.number(),
    },
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
];

/// Furniture that stands for whatever is like it, the chests, and the furniture whose variable says how much.
const SORT_LOTS: &[Lot] = &[
    MODELS,
    SCANNED,
    Lot {
        allowed: EITHER_FURNI,
        usual: FurniSource::Trigger.number(),
    },
];

const MODELS: Lot = Lot {
    allowed: EITHER_FURNI,
    usual: FurniSource::Picked.number(),
};

const SCANNED: Lot = Lot {
    allowed: EITHER_FURNI,
    usual: FurniSource::SecondPicks.number(),
};

/// The chests of a deal, the contract, and the furniture whose variable says how often it can be had.
const DEALING_LOTS: &[Lot] = &[MODELS, SCANNED, REFERRED];

/// The furniture that stands for what people give and get, and that whose variables say how much.
const BESPOKE_LOTS: &[Lot] = &[MODELS, SCANNED, REFERRED, REFERRED];

const REFERRED: Lot = Lot {
    allowed: EITHER_FURNI,
    usual: FurniSource::Selector.number(),
};

/// The people whose variables say how much people give, and how much they get.
const BESPOKE_PEOPLE: &[Lot] = &[
    Lot {
        allowed: SOME_PEOPLE,
        usual: UserSource::Selector.number(),
    },
    Lot {
        allowed: SOME_PEOPLE,
        usual: UserSource::Selector.number(),
    },
];

/// The first two of those.
const SCANNED_LOTS: &[Lot] = &[MODELS, SCANNED];

/// What is gone through, and what stops a piece.
const WHOLE_LOTS: &[Lot] = &[
    Lot {
        allowed: ALL_FURNI,
        usual: WHOLE_ROOM,
    },
    Lot {
        allowed: ALL_FURNI,
        usual: WHOLE_ROOM,
    },
];

impl TriggerKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Says => Traits::of(0, IDLE_PICKS),
            Self::WalksOn => Traits::of(1, PICKS),
            Self::WalksOff => Traits::of(2, PICKS).about(TRIGGER_LOT),
            Self::Clicks => Traits::of(18, PICKS).about(TRIGGER_LOT).and_walls(),
            Self::Toggled => Traits::of(4, PICKS).about(TRIGGER_LOT).and_walls(),
            Self::Changed => Traits::of(20, PICKS).about(TRIGGER_LOT).and_walls(),
            Self::Every => Traits::of(6, IDLE_PICKS),
            Self::EveryShort => Traits::of(19, IDLE_PICKS),
            Self::EveryLong => Traits::of(12, IDLE_PICKS),
            Self::At => Traits::of(3, IDLE_PICKS),
            Self::AtLong => Traits::of(1004, IDLE_PICKS),
            Self::Enters => Traits::of(7, IDLE_PICKS),
            Self::Leaves => Traits::of(23, IDLE_PICKS),
            Self::Collides => Traits::of(11, PICKS),
            Self::BotArrives => Traits::of(13, PICKS),
            Self::BotMeets => Traits::of(14, IDLE_PICKS).and(AWAITED_BOTS),
            Self::Signalled => Traits::of(17, PICKS),
            Self::Varied => Traits::of(22, PICKS),
            Self::Message => Traits::of(29, PICKS).about(LINK_LOT),
            Self::Frame => Traits::of(30, PICKS).about(LINK_LOT),
            Self::Dealt => Traits::of(25, PICKS).about(LINK_LOT),
            Self::Undealt => Traits::of(26, PICKS).about(LINK_LOT),
            Self::Began => Traits::of(8, IDLE_PICKS),
            Self::Over => Traits::of(9, IDLE_PICKS),
            Self::Won | Self::Lost => Traits::of(1_003, IDLE_PICKS),
            Self::Scored => Traits::of(10, IDLE_PICKS),
            Self::Ticked => Traits::of(15, PICKS),
            Self::Acts => Traits::of(16, IDLE_PICKS),
            Self::Happens(kind) => kind.traits(),
        }
    }
}

impl HappeningKind {
    const fn traits(self) -> Traits {
        match self {
            // The client has one window for all that has nothing to choose on it.
            Self::DozesOff | Self::WakesUp | Self::BeginsDancing | Self::StopsDancing => {
                Traits::of(11, PICKS)
            }
            Self::TakesItem => Traits::of(1_001, PICKS),
            Self::DiceRests => Traits::of(1_000, PICKS),
            Self::PressesKey => Traits::of(1_002, PICKS),
            Self::RoomOpens => Traits::of(28, IDLE_PICKS),
            Self::SaysOwnName => Traits::of(1_005, IDLE_PICKS),
            Self::ClicksTile => Traits::of(21, PICKS).about(TRIGGER_LOT),
            Self::ClicksSomebody => Traits::of(24, IDLE_PICKS),
            Self::ChangesGroup => Traits::of(31, PICKS).starting_with(&[0]),
            Self::ChoosesButton => Traits::of(35, PICKS).starting_with(&[1]),
            Self::SkipsScene => Traits::of(34, PICKS),
            Self::AnswersWindow => Traits::of(33, PICKS).about(LINK_LOT),
            Self::EndsWindow => Traits::of(32, PICKS).about(LINK_LOT),
        }
    }
}

impl EffectKind {
    const fn traits(self) -> Traits {
        match self {
            // The client is shown the form of what toggles furniture for dice as well.
            Self::Toggle | Self::Tune(TuningKind::Dice) => Traits::of(0, PICKS),
            Self::Shuffle => Traits::of(15, PICKS).about(ONE_LOT).and_walls(),
            // The client has no window for a dimmer, and is shown that for the timers.
            Self::ResetTimers | Self::Dim => Traits::of(1, IDLE_PICKS),
            Self::Say | Self::SayOtherwise => Traits::of(7, 0).and_people(),
            // It is about people without the client being told where they can come from.
            Self::Note | Self::NoteOtherwise => Traits::of(49, 0),
            Self::Teleport => Traits::of(8, PICKS).about(ONE_LOT).and_people(),
            Self::Kick => Traits::of(19, IDLE_PICKS).and_people(),
            Self::Call => Traits::of(18, PICKS),
            Self::CallOtherwise => Traits::of(36, PICKS),
            Self::Restore => Traits {
                numbers: &[0; 4],
                ..Traits::of(3, PICKS).about(ONE_LOT)
            },
            Self::Move => Traits {
                numbers: &[0; 2],
                ..Traits::of(4, PICKS)
            },
            Self::Chase => Traits::of(11, PICKS),
            Self::Flee => Traits::of(12, PICKS),
            Self::Patrol => Traits::of(13, PICKS),
            Self::Join => Traits::of(16, PICKS),
            Self::Shift => Traits {
                numbers: &[0; 2],
                ..Traits::of(33, PICKS).about(ONE_LOT).and_walls()
            },
            Self::Raise => Traits::of(29, PICKS),
            Self::MoveTogether => Traits::of(57, PICKS)
                .about(FLOCK_LOTS)
                .and_people()
                .and_walls(),
            Self::StepTogether => Traits::of(1154, PICKS),
            Self::Signal => Traits::of(30, PICKS)
                .about(SIGNAL_LOTS)
                .and(CHOSEN_PEOPLE)
                .starting_with(&[0; 2]),
            Self::SignalOtherwise => Traits::of(37, PICKS)
                .about(SIGNAL_LOTS)
                .and(CHOSEN_PEOPLE)
                .starting_with(&[0; 2]),
            Self::WalkTo => Traits::of(1115, PICKS),
            Self::Sit | Self::LieDown | Self::Hurry => Traits::of(1116, IDLE_PICKS),
            Self::PushFar => Traits::of(1117, IDLE_PICKS),
            Self::Push => Traits::of(42, IDLE_PICKS).and_people(),
            Self::Freeze => Traits::of(31, IDLE_PICKS).and_people(),
            Self::Thaw => Traits::of(32, IDLE_PICKS).and_people(),
            Self::Bring => Traits::of(35, PICKS).about(ONE_LOT).and_people(),
            Self::PutOn => Traits::of(43, PICKS).about(ONE_LOT).and_people(),
            Self::Gather => Traits::of(34, PICKS).about(TWO_LOTS).and_walls(),
            Self::Give => Traits::of(39, PICKS)
                .about(OWNER_LOT)
                .and_people()
                .and_walls()
                .starting_with(&[1, 0, 0, 0, 0, -10, 0]),
            Self::Take => Traits::of(40, PICKS),
            Self::Tabulate => Traits::of(1126, PICKS),
            Self::Message => Traits::of(63, PICKS).about(SENDING_LOT),
            Self::Frame => Traits::of(64, PICKS).about(FRAME_LOTS).and(FRAME_PEOPLE),
            Self::Change => Traits::of(41, PICKS)
                .about(OWNER_LOTS)
                .and(OWNERS)
                .and_walls()
                .starting_with(&[1, 0, 0, 0, 0, -10, 0]),
            Self::Cue(act) => act.traits(),
            Self::Grant(BoonKind::Badge | BoonKind::BadgeLost) => Traits::of(1_119, 0),
            Self::Grant(BoonKind::Points) => Traits::of(1_090, 0),
            Self::Grant(_) => Traits::of(1_118, 0),
            Self::Raffle => Traits::of(17, 0),
            Self::Pay(Keeps::Coins) => Traits::of(45, PICKS).paying(),
            Self::Pay(Keeps::Furniture) => Traits::of(46, PICKS).paying(),
            Self::Deal => Traits::of(47, PICKS)
                .about(DEALING_LOTS)
                .and(OWNERS)
                .starting_with(&[0, 1, 0, -10, 0, 300]),
            Self::Rescind => Traits::of(48, PICKS).about(ONE_LOT).starting_with(&[0]),
            Self::Style(kind) => kind.traits(),
            Self::Direct(kind) => kind.traits(),
            Self::Play(play) => play.traits(),
            Self::Supply(supply) => supply.traits(),
            Self::Media(media) => media.traits(),
            Self::Treat(treat) => treat.traits(),
            Self::Approach(approach) => approach.traits(),
            Self::Progress(ProgressKind::Achieve) => Traits::of(1_123, 0),
            Self::Progress(ProgressKind::Advance) => Traits::of(51, 0),
            Self::Progress(ProgressKind::Track) => Traits::of(58, 0),
            Self::Progress(ProgressKind::Reset) => Traits::of(59, 0),
            Self::Enrol(EnrollingKind::Invite) => {
                Traits::of(65, PICKS).and_people().starting_with(&[0])
            }
            Self::Enrol(EnrollingKind::Remove) => {
                Traits::of(66, PICKS).and_people().starting_with(&[0; 2])
            }
            Self::Look(LookKind::Veil) => Traits::of(61, PICKS),
            Self::Look(LookKind::Glow) => Traits::of(62, PICKS),
            Self::Film(shot) => shot.traits(),
            Self::Window { opens } => window_traits(opens),
            Self::Tune(TuningKind::Height) => Traits::of(53, PICKS),
            Self::Tune(TuningKind::Rollers) => Traits::of(1_088, 0),
            Self::Tune(TuningKind::Music) => Traits::of(1_093, 0),
        }
    }
}

/// The traits of a box that opens windows, or closes them.
const fn window_traits(opens: bool) -> Traits {
    Traits::of(if opens { 67 } else { 68 }, PICKS)
        .about(LINK_LOT)
        .and_people()
        .starting_with(&[0])
}

impl ShotKind {
    const fn traits(self) -> Traits {
        let traits = match self {
            Self::Take => Traits::of(76, PICKS).and(viewers(1)),
            Self::GiveBack => Traits::of(70, PICKS).and(viewers(1)),
            Self::Shake => Traits::of(71, PICKS).and(viewers(1)),
            Self::Zoom => Traits::of(74, PICKS).and(viewers(1)),
            Self::Tint => Traits::of(75, PICKS).and(viewers(1)),
            Self::Move => Traits::of(72, PICKS).about(ONE_LOT).and(viewers(2)),
            Self::Follow => Traits::of(73, PICKS).about(ONE_LOT).and(viewers(2)),
            Self::Silence => Traits::of(86, PICKS).about(ONE_LOT).and(viewers(2)),
            Self::Speak => Traits::of(80, PICKS).about(SPEECH_LOTS).and(viewers(3)),
            Self::Darken => Traits::of(79, PICKS).about(DARKNESS_LOTS).and(viewers(4)),
        };
        let traits = traits.starting_with(self.usual());
        if traits.furni.is_empty() {
            traits
        } else {
            traits.and_walls()
        }
    }
}

impl SupplyKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Double => Traits::of(55, PICKS)
                .about(DOUBLE_LOTS)
                .and(OWNERS)
                .and_walls()
                .starting_with(&[0, 0, 0, 0, 0, 0, 0, 0, 0, -20]),
            Self::Dissolve => Traits::of(56, PICKS).about(COUNTED_LOT),
            Self::Make => Traits::of(1_155, 0),
            Self::Return => Traits::of(1_156, PICKS),
            Self::Endow => Traits::of(1_091, 0),
        }
    }
}

impl TimingKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Dates => Traits::of(24, IDLE_PICKS).starting_with(&[0; 2]),
            Self::Hours => Traits::of(28, IDLE_PICKS).starting_with(&[0; 9]),
            Self::Days => Traits::of(29, IDLE_PICKS).starting_with(&[0, 0, 127, 1, 1, 4_095, 0, 0]),
        }
    }
}

impl MediaKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Jingle => Traits::of(85, PICKS)
                .about(SOUND_LOTS)
                .and(SOUND_PEOPLE)
                .starting_with(&[80, 0, 1, 0, 0, 0]),
            Self::Broadcast => Traits::of(1_092, 0),
            Self::Advert => Traits::of(1_094, 0),
        }
    }
}

impl TreatKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Hold => Traits::of(1_157, 0),
            Self::Dress | Self::Open => Traits::of(1_123, 0),
            Self::SendOff => Traits::of(44, PICKS).about(ONE_LOT).and_people(),
        }
    }
}

impl ApproachKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Furniture => Traits::of(81, PICKS)
                .about(APPROACH_LOTS)
                .and_people()
                .starting_with(&[0, 1]),
            Self::People => Traits::of(78, PICKS).about(ONE_LOT).and_people(),
        }
    }
}

impl PlaceCheckKind {
    const fn traits(self) -> Traits {
        let (code, quantifier) = match self {
            Self::Near => (1_012, 1),
            Self::Level => (1_013, 1),
            Self::High => (36, 1),
            Self::Seen => (1_016, 0),
            Self::Beside => (1_002, 0),
            Self::Under => (1_001, 2),
        };
        let numbers: &'static [i32] = match self {
            Self::High => &[0; 2],
            _ => &[],
        };
        Traits {
            numbers,
            quantifier,
            ..Traits::of(code, PICKS)
        }
    }
}

impl DirectiveKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Alert => Traits::of(1_122, 0),
            // The client has the window for messages for it.
            Self::Utter => Traits::of(7, 0),
            Self::Command => Traits::of(1_123, 0),
            Self::Mute => Traits::of(20, IDLE_PICKS),
            Self::Audience => Traits::of(82, PICKS).and_people().starting_with(&[0]),
            Self::Clicks => Traits::of(54, IDLE_PICKS).and_people(),
        }
    }
}

impl PlayKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Enlist => Traits::of(9, IDLE_PICKS).and_people(),
            Self::Discharge { is_for_all: false } => Traits::of(10, IDLE_PICKS).and_people(),
            Self::Discharge { is_for_all: true } => Traits::of(1_124, IDLE_PICKS),
            Self::Reward { says_who: true } => Traits::of(6, IDLE_PICKS).and_people(),
            Self::Reward { says_who: false } => Traits::of(6, IDLE_PICKS),
            Self::RewardTeam => Traits::of(14, IDLE_PICKS),
            Self::OrderClock => Traits::of(28, PICKS).about(ONE_LOT),
            Self::ShiftClock => Traits::of(38, PICKS).about(ONE_LOT),
            Self::RaiseHighScores => Traits::of(1_118, 0),
            Self::WipeHighScores => Traits::of(1, IDLE_PICKS),
        }
    }
}

impl StyleKind {
    const fn traits(self) -> Traits {
        match self {
            // The client has one window for both.
            Self::Tag | Self::TagLost => Traits::of(1_120, 0),
            Self::Effect => Traits::of(52, 0),
            Self::Outfit => Traits::of(83, PICKS)
                .about(ONE_LOT)
                .and_people()
                .starting_with(&[0; 2]),
            Self::AnyOutfit => Traits::of(84, PICKS).and_people().starting_with(&[0]),
        }
    }
}

impl PersonKind {
    const fn traits(self, is_negated: bool) -> Traits {
        let code = self.code(is_negated);
        let about = match self {
            Self::Gender(_) | Self::Entitled | Self::Motto | Self::Tagged => {
                Traits::of(code, IDLE_PICKS)
            }
            Self::Member | Self::Does => Traits::of(code, IDLE_PICKS).and_people(),
            Self::Among => Traits::of(code, IDLE_PICKS)
                .and(EITHER_PEOPLE)
                .starting_with(&[1]),
            Self::Near => Traits::of(code, PICKS),
            Self::Dressed => Traits::of(code, PICKS)
                .about(ONE_LOT)
                .and_people()
                .starting_with(&[0; 2]),
            Self::Ranked | Self::Level => Traits::of(code, 0),
            Self::Rested | Self::First | Self::Daily => return Traits::of(code, 0),
        };
        Traits {
            quantifier: 2,
            ..about
        }
    }
}

impl GameCheckKind {
    const fn traits(self, is_negated: bool) -> Traits {
        match self {
            Self::Plays { says_who: true } => Traits {
                quantifier: 2,
                ..Traits::of(if is_negated { 17 } else { 6 }, IDLE_PICKS).and_people()
            },
            Self::Plays { says_who: false } => Traits::of(6, IDLE_PICKS),
            Self::Score => Traits {
                quantifier: 2,
                ..Traits::of(34, IDLE_PICKS)
                    .and_people()
                    .starting_with(&[0; 3])
            },
            Self::Place => Traits {
                quantifier: 2,
                ..Traits::of(31, IDLE_PICKS)
                    .and_people()
                    .starting_with(&[0; 2])
            },
            Self::BanzaiRuns => Traits::of(1_000, IDLE_PICKS),
            Self::Clocks => Traits {
                quantifier: 1,
                ..Traits::of(35, PICKS).about(ONE_LOT).starting_with(&[0; 4])
            },
            Self::HighScore => Traits {
                quantifier: 2,
                ..Traits::of(1_020, PICKS)
            },
        }
    }
}

impl ActKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Teleport => Traits::of(21, PICKS),
            Self::Walk => Traits::of(22, PICKS),
            Self::Speak => Traits::of(23, IDLE_PICKS)
                .and(ONLY_BOTS)
                .starting_with(&[0, -1, 0]),
            Self::Bring => Traits::of(24, IDLE_PICKS)
                .and(BOTS_AND_PEOPLE)
                .starting_with(&[2]),
            Self::Follow => Traits::of(25, IDLE_PICKS)
                .and(BOTS_AND_PEOPLE)
                .starting_with(&[1]),
            Self::Dress => Traits::of(26, IDLE_PICKS),
            Self::Address => Traits::of(27, IDLE_PICKS)
                .and(BOTS_AND_PEOPLE)
                .starting_with(&[0, -1, 0]),
            Self::Dance => Traits::of(1089, 0),
            Self::Roam => Traits::of(77, PICKS).about(ONE_LOT).and(PETS),
        }
    }
}

impl CheckKind {
    /// Whether the form of the opposite says that it is one. Some go by the same as what they are the opposite of.
    pub(super) const fn says_opposite(self) -> bool {
        !matches!(
            self,
            Self::Fund(_)
                | Self::Stock
                | Self::Game(GameCheckKind::HighScore)
                | Self::Place(_)
                | Self::Person(PersonKind::Entitled | PersonKind::Ranked | PersonKind::Near)
        )
    }

    /// The number clients know its form by.
    const fn code(self, is_negated: bool) -> i32 {
        match (self, is_negated) {
            (Self::Matches, false) => 0,
            (Self::Occupied, false) => 1,
            (Self::Stands, false) => 2,
            (Self::After, _) => 3,
            (Self::Before, _) => 4,
            (Self::Crowd, false) => 5,
            (Self::Covered, false) => 7,
            (Self::Alike, false) => 8,
            (Self::Matches, true) => 13,
            (Self::Occupied, true) => 14,
            (Self::Stands, true) => 15,
            (Self::Crowd, true) => 16,
            (Self::Covered, true) => 18,
            (Self::Alike, true) => 19,
            (Self::Count, _) => 38,
            (Self::MovesFit, _) => 39,
            (Self::Wearing, false) => 12,
            (Self::Wearing, true) => 23,
            (Self::Holding, false) => 25,
            (Self::Holding, true) => 30,
            (Self::Facing, _) => 37,
            (Self::Frozen, false) => 1006,
            (Self::Frozen, true) => 1007,
            (Self::Has, false) => 40,
            (Self::Has, true) => 41,
            (Self::Compares, _) => 42,
            (Self::Aged, _) => 43,
            (Self::Survey, _) => 1014,
            (Self::Badge { .. }, false) => 11,
            (Self::Badge { .. }, true) => 22,
            (Self::Fund(_), _) => 1005,
            (Self::Stock, _) => 1013,
            (Self::Stored { is_by_sort: false }, _) => 45,
            (Self::Stored { is_by_sort: true }, _) => 46,
            (Self::Game(kind), is_negated) => kind.traits(is_negated).code,
            (Self::Timing(kind), _) => kind.traits().code,
            (Self::Place(kind), _) => kind.traits().code,
            (Self::Person(kind), is_negated) => kind.code(is_negated),
            (Self::Windows, false) => 47,
            (Self::Windows, true) => 50,
            (Self::Filmed, false) => 48,
            (Self::Filmed, true) => 51,
        }
    }

    const fn traits(self, is_negated: bool) -> Traits {
        let code = self.code(is_negated);
        match self {
            Self::Matches => Traits {
                numbers: &[0; 4],
                quantifier: 1,
                ..Traits::of(code, PICKS).about(ONE_LOT).and_walls()
            },
            Self::Stands => Traits {
                quantifier: 2,
                ..Traits::of(code, PICKS).about(ONE_LOT).and_people()
            },
            Self::Alike => Traits {
                quantifier: 1,
                ..Traits::of(code, PICKS).about(TWO_LOTS)
            },
            Self::Occupied | Self::Covered => Traits::of(code, PICKS),
            Self::Before | Self::After => Traits {
                numbers: &[20],
                ..Traits::of(code, IDLE_PICKS)
            },
            Self::Crowd | Self::MovesFit => Traits::of(code, IDLE_PICKS),
            Self::Count => Traits::of(code, PICKS)
                .about(COUNTED_LOT)
                .and(CHOSEN_PEOPLE)
                .starting_with(&[0, 5, 0]),
            Self::Frozen | Self::Wearing | Self::Badge { .. } | Self::Fund(_) => Traits {
                quantifier: 2,
                ..Traits::of(code, IDLE_PICKS)
            },
            Self::Holding => Traits {
                quantifier: 2,
                ..Traits::of(code, IDLE_PICKS)
                    .and_people()
                    .starting_with(&[2])
            },
            Self::Facing => Traits {
                quantifier: 2,
                ..Traits::of(code, IDLE_PICKS)
                    .and_people()
                    .starting_with(&[0])
            },
            Self::Stock => Traits {
                quantifier: 1,
                ..Traits::of(code, PICKS)
            },
            Self::Stored { is_by_sort: false } => Traits {
                quantifier: 1,
                ..Traits::of(code, PICKS).about(CHEST_LOTS).and_people()
            },
            Self::Stored { is_by_sort: true } => Traits {
                quantifier: 1,
                ..Traits::of(code, PICKS)
                    .about(SORT_LOTS)
                    .and_people()
                    .and_walls()
            },
            Self::Game(kind) => kind.traits(is_negated),
            Self::Timing(kind) => kind.traits(),
            Self::Place(kind) => kind.traits(),
            Self::Person(kind) => kind.traits(is_negated),
            Self::Filmed => Traits {
                quantifier: 2,
                ..Traits::of(code, PICKS).and_people()
            },
            Self::Windows => Traits {
                quantifier: 2,
                ..Traits::of(code, PICKS)
                    .about(LINK_LOT)
                    .and_people()
                    .starting_with(&[0])
            },
            Self::Survey => Traits {
                quantifier: 3,
                ..Traits::of(code, PICKS)
            },
            Self::Has => Traits {
                quantifier: 3,
                ..Traits::of(code, PICKS)
                    .about(ONE_LOT)
                    .and_people()
                    .and_walls()
            },
            Self::Compares => Traits {
                quantifier: 3,
                numbers: &[1, 2, 0, 0, 0, -10, 0],
                ..Traits::of(code, PICKS)
                    .about(OWNER_LOT)
                    .and_people()
                    .and_walls()
            },
            Self::Aged => Traits {
                quantifier: 3,
                numbers: &[1, 0, 0, 0, 0, 1, 0, -10],
                ..Traits::of(code, PICKS)
                    .about(OWNER_LOT)
                    .and_people()
                    .and_walls()
            },
        }
    }
}

impl ExtraKind {
    const fn traits(self) -> Traits {
        match self {
            Self::OrEval => Traits::of(0, PICKS),
            Self::Random => Traits::of(1, 0),
            Self::Unseen => Traits::of(2, 0),
            Self::Limit => Traits::of(5, 0),
            Self::InOrder => Traits::of(17, 0),
            Self::Still => Traits::of(6, 0),
            Self::Pace => Traits::of(9, 0),
            Self::Carry => Traits::of(8, 0).and_everybody(),
            Self::Physics => Traits::of(7, 0).about(WHOLE_LOTS).and_everybody(),
            Self::Curve => Traits {
                numbers: &[0, 160, -20],
                ..Traits::of(22, PICKS).about(HOLDER_LOT).and_people()
            },
            Self::Throw => Traits::of(21, PICKS),
            Self::FilterFurni => Traits::of(10, 0)
                .about(FOUND_LOT)
                .and(FOUND_PEOPLE)
                .starting_with(&[10, 0, 1]),
            Self::FilterPeople => Traits::of(11, 0)
                .about(FOUND_LOT)
                .and(FOUND_PEOPLE)
                .starting_with(&[10, 0, 1]),
            Self::RankFurni => Traits::of(12, PICKS)
                .about(HOLDER_LOT)
                .and_people()
                .starting_with(&[10, 0, 0, 1]),
            Self::RankPeople => Traits::of(13, PICKS)
                .about(HOLDER_LOT)
                .and_people()
                .starting_with(&[10, 0, 0, 1]),
            Self::InsertPeople => Traits::of(14, 0).and_people(),
            Self::InsertFurni => Traits::of(19, PICKS),
            Self::InsertNumber => Traits::of(15, PICKS),
            Self::Catch => Traits::of(16, 0),
            Self::Bookmark => Traits::of(3007, PICKS),
            Self::Stocktaking => Traits::of(18, PICKS).about(SCANNED_LOTS).and_walls(),
            Self::Contract(ContractKind::Payment) => Traits::of(3_004, PICKS),
            Self::Contract(ContractKind::Reward) => Traits::of(3_005, PICKS),
            Self::Contract(ContractKind::Trade) => Traits::of(3_006, PICKS),
            Self::Contract(ContractKind::Bespoke) => Traits::of(20, PICKS)
                .about(BESPOKE_LOTS)
                .and(BESPOKE_PEOPLE)
                .and_walls()
                .starting_with(&[0, 0, 0, 1, -10, 0, 0, 0, 1, -10]),
            Self::Captions => Traits::of(1_000, 0),
            Self::Levels => Traits::of(1_001, 0),
            Self::Calendar => Traits::of(1_002, 0),
            Self::Speaker => Traits::of(2_003, PICKS).about(LINK_LOT),
            Self::Notice => Traits::of(2_000, 0),
            Self::Share => Traits::of(1_003, 0),
            Self::Import => Traits::of(1_004, 0),
            Self::Gauge(kind) => Traits::of(FIRST_GAUGE + kind.number(), 0),
            Self::Leaderboard => Traits::of(1_005, 0),
            Self::WebApi => Traits::of(2_002, 0),
            Self::Button => Traits::of(2_004, 0).starting_with(&menu::USUAL),
            Self::Achievements => Traits::of(2_001, 0),
            Self::Label => Traits::of(3_000, 0),
        }
    }
}

impl SelectorKind {
    const fn traits(self) -> Traits {
        match self {
            Self::Alike => Traits::of(0, PICKS).about(FOUND_LOT).and_walls(),
            Self::These => Traits::of(1, PICKS),
            Self::Sorts => Traits::of(2, 0),
            Self::Players => Traits::of(3, 0),
            Self::OnFurni => Traits::of(4, PICKS).about(FOUND_LOT),
            Self::FurniSignalled => Traits::of(5, 0),
            Self::FurniNear => Traits::of(6, 0).about(FOUND_LOT).and(FOUND_PEOPLE),
            Self::FurniIn => Traits::of(7, 0),
            Self::PeopleOnFurni => Traits::of(8, PICKS).about(FOUND_LOT),
            Self::Doing => Traits::of(9, 0),
            Self::PeopleSignalled => Traits::of(10, 0),
            Self::Named => Traits::of(11, 0),
            Self::PeopleNear => Traits::of(12, 0).about(FOUND_LOT).and(FOUND_PEOPLE),
            Self::PeopleIn => Traits::of(13, 0),
            Self::Holding => Traits::of(14, 0),
            Self::Members => Traits::of(15, 0),
            Self::High => Traits::of(16, 0),
            Self::Elsewhere => Traits::of(19, PICKS).about(FOUND_LOT),
            Self::FurniHaving => Traits::of(17, PICKS).starting_with(&[2, 0, 0, 0, -10, 0]),
            Self::PeopleHaving => Traits::of(18, PICKS).starting_with(&[2, 0, 0, 0, -10, 0]),
        }
    }
}

impl BoxKind {
    /// The kind a behaviour's name stands for, if it is a box there is.
    ///
    /// Old catalogues have other names for some of them.
    #[must_use]
    pub fn named(behaviour: &str) -> Option<Self> {
        if behaviour == "wf_label" {
            return Some(Self::Extra(ExtraKind::Label));
        }
        let (family, name) = behaviour.strip_prefix("wf_")?.split_once('_')?;
        match family {
            "trg" => trigger_named(name).map(Self::Trigger),
            "act" => effect_named(name).map(Self::Effect),
            "cnd" => {
                check_named(name).map(|(what, is_negated)| Self::Condition { what, is_negated })
            }
            "xtra" => extra_named(name).map(Self::Extra),
            "contract" => contract_named(name).map(|kind| Self::Extra(ExtraKind::Contract(kind))),
            "slc" => selector_named(name).map(Self::Selector),
            "var" if name == "reference" => Some(Self::Reference),
            "var" if name == "echo" => Some(Self::Echo),
            "var" if name == "pointer" => Some(Self::Pointer),
            "var" if name == "quest" => Some(Self::Pursuit(Aim::Quest)),
            "var" if name == "quest_chain" => Some(Self::Pursuit(Aim::Chain)),
            "var" if name == "daily_task" => Some(Self::Pursuit(Aim::Task)),
            "var" => holder_named(name).map(Self::Maker),
            _ => None,
        }
    }

    /// What it does in a stack.
    #[must_use]
    pub const fn family(self) -> Family {
        match self {
            Self::Trigger(_) => Family::Trigger,
            Self::Effect(_) => Family::Effect,
            Self::Condition { .. } => Family::Condition,
            Self::Extra(_) => Family::Extra,
            Self::Selector(_) => Family::Selector,
            Self::Maker(_) | Self::Reference | Self::Echo | Self::Pointer | Self::Pursuit(_) => {
                Family::Maker
            }
        }
    }

    /// Whether what is typed on its form can be longer than on others, for it describes something. What is too long is
    /// for the box itself to say.
    pub(super) const fn takes_long_text(self) -> bool {
        matches!(
            self,
            Self::Maker(_)
                | Self::Effect(EffectKind::Tabulate)
                | Self::Condition {
                    what: CheckKind::Survey,
                    ..
                }
                | Self::Extra(ExtraKind::Captions | ExtraKind::Bookmark | ExtraKind::Achievements)
        )
    }

    pub(super) const fn traits(self) -> Traits {
        match self {
            Self::Trigger(kind) => kind.traits(),
            Self::Effect(kind) => kind.traits(),
            Self::Condition { what, is_negated } => what.traits(is_negated),
            Self::Extra(kind) => kind.traits(),
            Self::Selector(kind) => kind.traits(),
            Self::Maker(holder) => Traits::of(maker_code(holder), 0),
            Self::Reference => Traits::of(REFERENCE_CODE, 0),
            Self::Echo => Traits::of(ECHO_CODE, 0),
            Self::Pointer => Traits::of(POINTER_CODE, 0),
            Self::Pursuit(aim) => Traits::of(pursuit_code(aim), 0),
        }
    }
}

/// The numbers of the forms of a reference, an echo and a pointer.
const REFERENCE_CODE: i32 = 4;
const ECHO_CODE: i32 = 7;
const POINTER_CODE: i32 = 9;

/// The number of the form of the first gauge. Those of the others come after it.
const FIRST_GAUGE: i32 = 1_200;

/// The number of the form of one that has quests or tasks be variables.
const fn pursuit_code(aim: Aim) -> i32 {
    match aim {
        Aim::Quest => 5,
        Aim::Chain => 6,
        Aim::Task => 8,
    }
}

/// The number of the form of a maker.
const fn maker_code(holder: Holder) -> i32 {
    match holder {
        Holder::Furni => 0,
        Holder::User => 1,
        Holder::Room => 2,
        Holder::Context => 3,
    }
}

fn trigger_named(name: &str) -> Option<TriggerKind> {
    Some(match name {
        "says_something" | "exact_keyword" | "habbo_says_command" | "says_command" => {
            TriggerKind::Says
        }
        "walks_on_furni" => TriggerKind::WalksOn,
        "walks_off_furni" => TriggerKind::WalksOff,
        "click_furni" | "double_click_furni" => TriggerKind::Clicks,
        "stuff_state" => TriggerKind::Toggled,
        "state_changed" => TriggerKind::Changed,
        "periodically" => TriggerKind::Every,
        "period_short" => TriggerKind::EveryShort,
        "period_long" => TriggerKind::EveryLong,
        "at_given_time" => TriggerKind::At,
        "at_time_long" => TriggerKind::AtLong,
        "enter_room" => TriggerKind::Enters,
        "leave_room" | "user_exits_room" => TriggerKind::Leaves,
        "collision"
        | "cnd_collision"
        | "other_collides_user"
        | "user_collides_bot"
        | "user_collides_other" => TriggerKind::Collides,
        "bot_reached_stf" => TriggerKind::BotArrives,
        "bot_reached_avtr" => TriggerKind::BotMeets,
        "recv_signal" => TriggerKind::Signalled,
        "var_changed" => TriggerKind::Varied,
        "receive_message" => TriggerKind::Message,
        "receive_dataframe" => TriggerKind::Frame,
        "transaction_complete" => TriggerKind::Dealt,
        "transaction_fail" => TriggerKind::Undealt,
        "game_starts" => TriggerKind::Began,
        "game_ends" => TriggerKind::Over,
        "game_team_win" => TriggerKind::Won,
        "game_team_lose" => TriggerKind::Lost,
        "score_achieved" => TriggerKind::Scored,
        "clock_counter" => TriggerKind::Ticked,
        "user_performs_action" => TriggerKind::Acts,
        _ => return happening_named(name).map(TriggerKind::Happens),
    })
}

fn happening_named(name: &str) -> Option<HappeningKind> {
    Some(match name {
        "idles" => HappeningKind::DozesOff,
        "unidles" | "anti_afk" => HappeningKind::WakesUp,
        "starts_dancing" => HappeningKind::BeginsDancing,
        "stops_dancing" => HappeningKind::StopsDancing,
        "user_gets_handitem" => HappeningKind::TakesItem,
        "dice_rolled" => HappeningKind::DiceRests,
        "press_keybind" => HappeningKind::PressesKey,
        "room_initialized" => HappeningKind::RoomOpens,
        "username_as_trigger" => HappeningKind::SaysOwnName,
        "click_tile" => HappeningKind::ClicksTile,
        "click_user" | "click_bot" => HappeningKind::ClicksSomebody,
        "group_membership" => HappeningKind::ChangesGroup,
        "click_context_menu" => HappeningKind::ChoosesButton,
        "cine_skip_camera" => HappeningKind::SkipsScene,
        "ui_input" => HappeningKind::AnswersWindow,
        "ui_closed" => HappeningKind::EndsWindow,
        _ => return None,
    })
}

fn effect_named(name: &str) -> Option<EffectKind> {
    Some(match name {
        "toggle_state" | "close_dice" | "close_gates" | "cnd_toggle_state" | "color_furni"
        | "double_click" | "toggle_state_down" | "toggle_state_trg" => EffectKind::Toggle,
        "toggle_to_rnd" => EffectKind::Shuffle,
        "reset_timers" => EffectKind::ResetTimers,
        "toggle_moodlight" => EffectKind::Dim,
        "show_message" | "show_message_room" => EffectKind::Say,
        "neg_show_message" => EffectKind::SayOtherwise,
        "log" => EffectKind::Note,
        "neg_log" => EffectKind::NoteOtherwise,
        "teleport_to" | "teleport_all" | "teleport_blue" | "teleport_green" | "teleport_red"
        | "teleport_yellow" => EffectKind::Teleport,
        "kick_user" => EffectKind::Kick,
        "call_stacks" | "call_stacks_custom" | "execute_for_users" | "execute_stack_custom" => {
            EffectKind::Call
        }
        "neg_call_stacks" | "neg_call_stack" => EffectKind::CallOtherwise,
        "match_to_sshot"
        | "match_to_sshot_new"
        | "match_to_sshot_height"
        | "match_to_sshot_height_instant"
        | "plus_match_furni_state"
        | "open_gates"
        | "set_state"
        | "set_trg_state" => EffectKind::Restore,
        "move_rotate"
        | "cnd_move_rotate"
        | "move_furni_from_stack"
        | "move_rotate_no_under"
        | "move_rotate_collide"
        | "move_rotate_diagonal" => EffectKind::Move,
        "chase" => EffectKind::Chase,
        "flee" | "dont_chase" | "dont_chase_top" => EffectKind::Flee,
        "move_to_dir" | "allign_furni_stack" => EffectKind::Patrol,
        "move_furni_to" | "cnd_move_furni" => EffectKind::Join,
        "rel_mov" => EffectKind::Shift,
        "set_altitude" | "lower_furni" | "raise_furni" => EffectKind::Raise,
        "move_furni_as_group" => EffectKind::MoveTogether,
        "move_group_step" => EffectKind::StepTogether,
        "send_signal" => EffectKind::Signal,
        "neg_send_signal" => EffectKind::SignalOtherwise,
        "walk_to_furni" => EffectKind::WalkTo,
        "sit" => EffectKind::Sit,
        "lay" => EffectKind::LieDown,
        "make_fast_walk" => EffectKind::Hurry,
        "move_rotate_user" | "rotate_habbo" => EffectKind::Push,
        "move_user_tiles" => EffectKind::PushFar,
        "freeze" | "freeze_habbo" => EffectKind::Freeze,
        "unfreeze" | "unfreeze_habbo" => EffectKind::Thaw,
        "furni_to_user" | "tp_furni_to_habbo" => EffectKind::Bring,
        "user_to_furni" => EffectKind::PutOn,
        "furni_to_furni" | "move_furni_to_furni" => EffectKind::Gather,
        "give_var" => EffectKind::Give,
        "remove_var" => EffectKind::Take,
        "change_var_val" => EffectKind::Change,
        "modify_array" => EffectKind::Tabulate,
        "send_message" => EffectKind::Message,
        "send_dataframe" => EffectKind::Frame,
        "give_reward" => EffectKind::Raffle,
        "give_currency" => EffectKind::Pay(Keeps::Coins),
        "give_furni" => EffectKind::Pay(Keeps::Furniture),
        "init_transaction" => EffectKind::Deal,
        "cancel_transaction" => EffectKind::Rescind,
        _ => return effect_of_an_area_named(name),
    })
}

/// The same of those that are about one thing each: bots, gifts, games, how things look, what the room does and what people
/// wear.
fn effect_of_an_area_named(name: &str) -> Option<EffectKind> {
    Some(match name {
        "bot_teleport" | "teleport_bots_to_furni" => EffectKind::Cue(ActKind::Teleport),
        "bot_move" => EffectKind::Cue(ActKind::Walk),
        "bot_talk" | "bot_talk_custom" => EffectKind::Cue(ActKind::Speak),
        "bot_talk_to_avatar" | "bot_talk_to_avatar_custom" => EffectKind::Cue(ActKind::Address),
        "bot_give_handitem" | "bot_give_handitem_or_effect" => EffectKind::Cue(ActKind::Bring),
        "bot_follow_avatar" => EffectKind::Cue(ActKind::Follow),
        "bot_clothes" => EffectKind::Cue(ActKind::Dress),
        "bot_start_dance" | "bot_stop_dance" => EffectKind::Cue(ActKind::Dance),
        "pet_move" => EffectKind::Cue(ActKind::Roam),
        "give_badge" | "give_userbadge" => EffectKind::Grant(BoonKind::Badge),
        "remove_badge" => EffectKind::Grant(BoonKind::BadgeLost),
        "give_credits" => EffectKind::Grant(BoonKind::Credits),
        "give_duckets" => EffectKind::Grant(BoonKind::Duckets),
        "give_diamonds" => EffectKind::Grant(BoonKind::Diamonds),
        "give_points_type" => EffectKind::Grant(BoonKind::Points),
        "give_respect" => EffectKind::Grant(BoonKind::Respect),
        "give_experience" => EffectKind::Grant(BoonKind::Score),
        "join_team" => EffectKind::Play(PlayKind::Enlist),
        "leave_team" => EffectKind::Play(PlayKind::Discharge { is_for_all: false }),
        "all_users_leave_team" => EffectKind::Play(PlayKind::Discharge { is_for_all: true }),
        "give_score" => EffectKind::Play(PlayKind::Reward { says_who: true }),
        "give_score_room" | "give_score_pp" | "give_score_custom" => {
            EffectKind::Play(PlayKind::Reward { says_who: false })
        }
        "give_score_tm" => EffectKind::Play(PlayKind::RewardTeam),
        "control_clock" => EffectKind::Play(PlayKind::OrderClock),
        "adjust_clock" => EffectKind::Play(PlayKind::ShiftClock),
        "give_points_highscore" => EffectKind::Play(PlayKind::RaiseHighScores),
        "reset_highscores" => EffectKind::Play(PlayKind::WipeHighScores),
        "give_hotelview_hof_points" => EffectKind::Grant(BoonKind::Fame),
        "give_hotelview_bonus_rare_points" => EffectKind::Grant(BoonKind::Rare),
        "give_achievement" => EffectKind::Progress(ProgressKind::Achieve),
        "progress_achievement" => EffectKind::Progress(ProgressKind::Advance),
        "progress_reward_track" => EffectKind::Progress(ProgressKind::Track),
        "reset_reward_track" => EffectKind::Progress(ProgressKind::Reset),
        "invite_group" => EffectKind::Enrol(EnrollingKind::Invite),
        "remove_group" => EffectKind::Enrol(EnrollingKind::Remove),
        "change_opacity" => EffectKind::Look(LookKind::Veil),
        "set_highlight" => EffectKind::Look(LookKind::Glow),
        "override_height" => EffectKind::Tune(TuningKind::Height),
        "roller_speed" => EffectKind::Tune(TuningKind::Rollers),
        "roll_dice" => EffectKind::Tune(TuningKind::Dice),
        "quick_bopper" => EffectKind::Tune(TuningKind::Music),
        "add_tag" | "add_tag_perm" => EffectKind::Style(StyleKind::Tag),
        "remove_tag" => EffectKind::Style(StyleKind::TagLost),
        "give_effect" | "give_enable" => EffectKind::Style(StyleKind::Effect),
        "give_user_effect" => EffectKind::Style(StyleKind::Outfit),
        "give_user_effect_sandbox" => EffectKind::Style(StyleKind::AnyOutfit),
        "alert" | "alert_habbo" => EffectKind::Direct(DirectiveKind::Alert),
        "make_user_say" | "send_bubble" => EffectKind::Direct(DirectiveKind::Utter),
        "say_command" => EffectKind::Direct(DirectiveKind::Command),
        "mute_triggerer" => EffectKind::Direct(DirectiveKind::Mute),
        "set_speech_visibility" => EffectKind::Direct(DirectiveKind::Audience),
        "click_conf" => EffectKind::Direct(DirectiveKind::Clicks),
        "open_ui" => EffectKind::Window { opens: true },
        "close_ui" => EffectKind::Window { opens: false },
        _ => {
            let shot = name.strip_prefix("cine_").and_then(shot_named);
            return shot.map(EffectKind::Film).or_else(|| provider_named(name));
        }
    })
}

/// What a box about the view of people does, by the rest of its name.
fn shot_named(name: &str) -> Option<ShotKind> {
    Some(match name {
        "control_camera" => ShotKind::Take,
        "stop_camera" => ShotKind::GiveBack,
        "camera_shake" => ShotKind::Shake,
        "move_camera" => ShotKind::Move,
        "follow_object" => ShotKind::Follow,
        "zoom_camera" => ShotKind::Zoom,
        "camera_fx" => ShotKind::Tint,
        "darkness" => ShotKind::Darken,
        "speech" => ShotKind::Speak,
        "close_speech" => ShotKind::Silence,
        _ => return None,
    })
}

/// The same for those that provide a room or people with something.
fn provider_named(name: &str) -> Option<EffectKind> {
    Some(match name {
        "place_furni" => EffectKind::Supply(SupplyKind::Double),
        "remove_furni" => EffectKind::Supply(SupplyKind::Dissolve),
        "spawn_furni" => EffectKind::Supply(SupplyKind::Make),
        "pickup_furni" => EffectKind::Supply(SupplyKind::Return),
        "give_or_take_furni" => EffectKind::Supply(SupplyKind::Endow),
        "play_trax_sound" => EffectKind::Media(MediaKind::Jingle),
        "play_youtube_sound" => EffectKind::Media(MediaKind::Broadcast),
        "set_room_ad" => EffectKind::Media(MediaKind::Advert),
        "give_handitem" => EffectKind::Treat(TreatKind::Hold),
        "give_look" => EffectKind::Treat(TreatKind::Dress),
        "open_habbo_pages" => EffectKind::Treat(TreatKind::Open),
        "teleport_to_room" | "forward_user_to_room" | "tele_room" => {
            EffectKind::Treat(TreatKind::SendOff)
        }
        "move_furni_towards" => EffectKind::Approach(ApproachKind::Furniture),
        "user_walk_to_furni" => EffectKind::Approach(ApproachKind::People),
        _ => return None,
    })
}

/// What a condition of some name looks at, and whether it wants the opposite.
fn check_named(name: &str) -> Option<(CheckKind, bool)> {
    Some(match name {
        "match_snapshot"
        | "match_snapshot_new"
        | "furni_state_pattern"
        | "is_state"
        | "trg_state_is" => (CheckKind::Matches, false),
        "not_match_snap" | "not_match_snap_new" => (CheckKind::Matches, true),
        "valid_moves" => (CheckKind::MovesFit, false),
        "trggrer_on_frn" => (CheckKind::Stands, false),
        "not_trggrer_on" => (CheckKind::Stands, true),
        "furnis_hv_avtrs"
        | "furnis_hv_avtrs_custom"
        | "tgr_furni_hv_avtrs"
        | "x_habbos_on_furni" => (CheckKind::Occupied, false),
        "not_hv_avtrs" | "not_tgr_furni_hv_avtrs" => (CheckKind::Occupied, true),
        "has_furni_on" => (CheckKind::Covered, false),
        "not_furni_on" => (CheckKind::Covered, true),
        "time_less_than" => (CheckKind::Before, false),
        "time_more_than" => (CheckKind::After, false),
        "user_count_in" => (CheckKind::Crowd, false),
        "not_user_count" => (CheckKind::Crowd, true),
        "stuff_is" | "trgr_stuff_matches" => (CheckKind::Alike, false),
        "not_stuff_is" => (CheckKind::Alike, true),
        "slc_quantity" => (CheckKind::Count, false),
        "freeze" => (CheckKind::Frozen, false),
        "not_freeze" => (CheckKind::Frozen, true),
        "wearing_effect" | "wears_effect" => (CheckKind::Wearing, false),
        "not_wearing_fx" | "not_wears_effect" => (CheckKind::Wearing, true),
        "has_handitem" | "wears_handitem" => (CheckKind::Holding, false),
        "not_has_handitem" | "not_wears_handitem" => (CheckKind::Holding, true),
        "actor_dir" => (CheckKind::Facing, false),
        "has_var" => (CheckKind::Has, false),
        "neg_has_var" => (CheckKind::Has, true),
        "var_val_match" => (CheckKind::Compares, false),
        "var_age_match" => (CheckKind::Aged, false),
        "check_array" => (CheckKind::Survey, false),
        "wearing_badge" => (CheckKind::Badge { is_worn: true }, false),
        "not_wearing_b" => (CheckKind::Badge { is_worn: true }, true),
        "habbo_owns_badge" => (CheckKind::Badge { is_worn: false }, false),
        "not_habbo_owns_badge" => (CheckKind::Badge { is_worn: false }, true),
        "habbo_has_credits" => (CheckKind::Fund(Fund::Credits), false),
        "not_habbo_has_credits" => (CheckKind::Fund(Fund::Credits), true),
        "habbo_has_duckets" => (CheckKind::Fund(Fund::Duckets), false),
        "not_habbo_has_duckets" => (CheckKind::Fund(Fund::Duckets), true),
        "not_habbo_has_diamonds" => (CheckKind::Fund(Fund::Diamonds), true),
        "habbo_has_at_least_x_items" => (CheckKind::Fund(Fund::Things), false),
        "habbo_owns_furni" => (CheckKind::Stock, false),
        "habbo_not_owns_furni" => (CheckKind::Stock, true),
        "chest_has_items" => (CheckKind::Stored { is_by_sort: false }, false),
        "chest_has_item_type" => (CheckKind::Stored { is_by_sort: true }, false),
        "actor_in_team" => (
            CheckKind::Game(GameCheckKind::Plays { says_who: true }),
            false,
        ),
        "atleast_one_user_in_team" => (
            CheckKind::Game(GameCheckKind::Plays { says_who: false }),
            false,
        ),
        "not_in_team" => (
            CheckKind::Game(GameCheckKind::Plays { says_who: true }),
            true,
        ),
        "team_has_score" => (CheckKind::Game(GameCheckKind::Score), false),
        "team_has_rank" => (CheckKind::Game(GameCheckKind::Place), false),
        "battlebanzai" => (CheckKind::Game(GameCheckKind::BanzaiRuns), false),
        "not_battlebanzai" | "not_battlebz" => (CheckKind::Game(GameCheckKind::BanzaiRuns), true),
        "counter_time_matches" => (CheckKind::Game(GameCheckKind::Clocks), false),
        "x_points_leaderboard" => (CheckKind::Game(GameCheckKind::HighScore), false),
        "not_x_points_leaderboard" => (CheckKind::Game(GameCheckKind::HighScore), true),
        "date_rng_active" => (CheckKind::Timing(TimingKind::Dates), false),
        "match_time" => (CheckKind::Timing(TimingKind::Hours), false),
        "match_date" => (CheckKind::Timing(TimingKind::Days), false),
        "furni_in_range" => (CheckKind::Place(PlaceCheckKind::Near), false),
        "furni_not_in_range" => (CheckKind::Place(PlaceCheckKind::Near), true),
        "has_same_height" => (CheckKind::Place(PlaceCheckKind::Level), false),
        "not_has_same_height" => (CheckKind::Place(PlaceCheckKind::Level), true),
        "has_altitude" => (CheckKind::Place(PlaceCheckKind::High), false),
        "furni_opacity_is" => (CheckKind::Place(PlaceCheckKind::Seen), false),
        "not_furni_opacity_is" => (CheckKind::Place(PlaceCheckKind::Seen), true),
        "trg_frn_adjacent_state" => (CheckKind::Place(PlaceCheckKind::Beside), false),
        "user_on_furni_with_state" => (CheckKind::Place(PlaceCheckKind::Under), false),
        "cine_camera_controlled" => (CheckKind::Filmed, false),
        "cine_no_camera_control" => (CheckKind::Filmed, true),
        "ui_is_open" => (CheckKind::Windows, false),
        "ui_not_open" => (CheckKind::Windows, true),
        _ => {
            let (kind, is_negated) = person_named(name)?;
            (CheckKind::Person(kind), is_negated)
        }
    })
}

/// What a condition of some name asks about people, and whether it wants the opposite.
fn person_named(name: &str) -> Option<(PersonKind, bool)> {
    Some(match name {
        "habbo_is_male" => (PersonKind::Gender(Gender::Male), false),
        "habbo_is_female" => (PersonKind::Gender(Gender::Female), false),
        "habbo_has_rights" => (PersonKind::Entitled, false),
        "not_habbo_has_rights" => (PersonKind::Entitled, true),
        "habbo_has_rank" => (PersonKind::Ranked, false),
        "not_habbo_has_rank" => (PersonKind::Ranked, true),
        "actor_in_group" | "habbo_in_group" => (PersonKind::Member, false),
        "not_in_group" | "not_habbo_in_group" => (PersonKind::Member, true),
        "triggerer_match" | "trg_by_user" => (PersonKind::Among, false),
        "not_triggerer_match" | "not_trg_by_user" => (PersonKind::Among, true),
        "motto_contains" => (PersonKind::Motto, false),
        "user_level" => (PersonKind::Level, false),
        "user_performs_action" | "bot_is_dancing" | "habbo_is_dancing" => (PersonKind::Does, false),
        "not_user_performs_action" | "not_bot_is_dancing" | "not_habbo_is_dancing" => {
            (PersonKind::Does, true)
        }
        "user_in_range" => (PersonKind::Near, false),
        "user_not_in_range" => (PersonKind::Near, true),
        "user_cooldown" => (PersonKind::Rested, false),
        "first_trg" => (PersonKind::First, false),
        "daily_trg" => (PersonKind::Daily, false),
        "has_tag" => (PersonKind::Tagged, false),
        "not_has_tag" => (PersonKind::Tagged, true),
        "user_has_effect" => (PersonKind::Dressed, false),
        "not_user_has_effect" => (PersonKind::Dressed, true),
        _ => return None,
    })
}

fn contract_named(name: &str) -> Option<ContractKind> {
    Some(match name {
        "payment" => ContractKind::Payment,
        "reward" => ContractKind::Reward,
        "trade" => ContractKind::Trade,
        _ => return None,
    })
}

fn extra_named(name: &str) -> Option<ExtraKind> {
    Some(match name {
        "random" => ExtraKind::Random,
        "unseen" => ExtraKind::Unseen,
        "scan_chest_furni_by_type" => ExtraKind::Stocktaking,
        "custom_contract" => ExtraKind::Contract(ContractKind::Bespoke),
        "or_eval" | "condition_change" | "one_condition" => ExtraKind::OrEval,
        "exec_in_order" => ExtraKind::InOrder,
        "execution_limit" => ExtraKind::Limit,
        "mov_no_animation" => ExtraKind::Still,
        "anim_time" => ExtraKind::Pace,
        "mov_carry_users" => ExtraKind::Carry,
        "mov_physics" => ExtraKind::Physics,
        "mov_curve" => ExtraKind::Curve,
        "rotate_to_dir" => ExtraKind::Throw,
        "filter_furni" => ExtraKind::FilterFurni,
        "filter_users" | "filter_user" => ExtraKind::FilterPeople,
        "filter_furni_by_var" => ExtraKind::RankFurni,
        "filter_users_by_var" => ExtraKind::RankPeople,
        "text_output_username" => ExtraKind::InsertPeople,
        "text_output_furni_name" => ExtraKind::InsertFurni,
        "text_output_variable" => ExtraKind::InsertNumber,
        "text_input_variable" => ExtraKind::Catch,
        "array_capture_variable" => ExtraKind::Bookmark,
        "var_text_connector" => ExtraKind::Captions,
        "var_lvlup_system" => ExtraKind::Levels,
        "var_time_util" => ExtraKind::Calendar,
        "link_speaker" => ExtraKind::Speaker,
        "achievement_enabler" => ExtraKind::Achievements,
        "text_output_global" => ExtraKind::Notice,
        "var_share" => ExtraKind::Share,
        "var_import" => ExtraKind::Import,
        "var_leaderboard" => ExtraKind::Leaderboard,
        "var_web_api" => ExtraKind::WebApi,
        "varfx_hp" | "var_fx_health" => ExtraKind::Gauge(GaugeKind::Health),
        "varfx_prog" | "var_fx_progress" => ExtraKind::Gauge(GaugeKind::Progress),
        "varfx_levelling" | "var_fx_level" => ExtraKind::Gauge(GaugeKind::Level),
        "varfx_status" | "var_fx_status" => ExtraKind::Gauge(GaugeKind::Status),
        "varfx_boss" | "var_fx_boss" => ExtraKind::Gauge(GaugeKind::Boss),
        "varfx_number" | "var_fx_number" => ExtraKind::Gauge(GaugeKind::Number),
        "context_menu_item" => ExtraKind::Button,
        _ => return None,
    })
}

fn selector_named(name: &str) -> Option<SelectorKind> {
    Some(match name {
        "furni_area" => SelectorKind::FurniIn,
        "users_area" => SelectorKind::PeopleIn,
        "furni_neighborhood" => SelectorKind::FurniNear,
        "users_neighborhood" => SelectorKind::PeopleNear,
        "furni_bytype" => SelectorKind::Alike,
        "furni_altitude" => SelectorKind::High,
        "furni_onfurni" => SelectorKind::OnFurni,
        "users_onfurni" => SelectorKind::PeopleOnFurni,
        "furni_picks" => SelectorKind::These,
        "furni_signal" => SelectorKind::FurniSignalled,
        "users_signal" => SelectorKind::PeopleSignalled,
        "users_bytype" => SelectorKind::Sorts,
        "users_team" => SelectorKind::Players,
        "users_byaction" => SelectorKind::Doing,
        "users_byname" => SelectorKind::Named,
        "users_handitem" => SelectorKind::Holding,
        "users_group" => SelectorKind::Members,
        "remote" => SelectorKind::Elsewhere,
        "furni_with_var" => SelectorKind::FurniHaving,
        "users_with_var" => SelectorKind::PeopleHaving,
        _ => return None,
    })
}

/// What has the variables of a maker of some name.
fn holder_named(name: &str) -> Option<Holder> {
    Some(match name {
        "user" => Holder::User,
        "furni" => Holder::Furni,
        "room" => Holder::Room,
        "context" => Holder::Context,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::BoxKind;

    #[test]
    fn a_box_with_another_name_is_the_same_box() {
        for (name, others) in [
            (
                "wf_act_match_to_sshot",
                &[
                    "wf_act_match_to_sshot_height",
                    "wf_act_match_to_sshot_height_instant",
                    "wf_act_plus_match_furni_state",
                ][..],
            ),
            (
                "wf_act_move_rotate",
                &["wf_act_move_rotate_collide", "wf_act_move_rotate_diagonal"],
            ),
            (
                "wf_trg_collision",
                &[
                    "wf_trg_cnd_collision",
                    "wf_trg_other_collides_user",
                    "wf_trg_user_collides_bot",
                    "wf_trg_user_collides_other",
                ],
            ),
        ] {
            let kind = BoxKind::named(name);
            assert!(kind.is_some(), "{name}");
            for other in others {
                assert_eq!(BoxKind::named(other), kind, "{other}");
            }
        }
    }
}
