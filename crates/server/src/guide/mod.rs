//! Guides, who help newcomers, and guardians, who judge bullying.
//!
//! Whoever may goes on duty with a tool. A guide is offered those who ask for help, one after the other, until one takes
//! them; then the two talk until either has had enough, and the newcomer says whether they would recommend the guide. A
//! report of a bully goes to up to five guardians at once, who read what was said and vote.
//!
//! [`Guides`] decides all of it without knowing the hotel: it is told what somebody does and what time it is, and says what
//! comes of it as [`Effect`]s. Somebody is known by what they came in with, so who comes back is somebody new.

mod duty;
mod guardians;
pub mod packet;
pub mod records;
mod table;
mod tours;

pub use guardians::{Case, Pending, Suspect, TooSoon, Vote};
pub use tours::Request;

use std::collections::BTreeMap;
use std::fmt::Debug;

use guardians::Panel;
use tours::Tour;

use crate::house::Settings;

/// Whoever holds this has the tool.
pub(crate) const HAS_TOOL: &str = "acc_helper_use_guide_tool";
/// Whoever holds this is a guide.
pub(crate) const GUIDES: &str = "acc_helper_give_guide_tours";
/// Whoever holds this is a guardian.
pub(crate) const JUDGES: &str = "acc_helper_judge_chat_reviews";

/// How long it takes to get help, in seconds, as long as nobody knows.
const FIRST_WAIT: i64 = 5;
/// How long an ended session waits for what the newcomer thinks of it, in milliseconds.
const REMEMBERED: i64 = 300_000;

/// What is settled about guardians.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideCare {
    /// How many seconds a guardian has to take a case.
    pub to_accept: i32,
    /// How many guardians are asked at most.
    pub most: i32,
    /// How often others are looked for when there are too few votes.
    pub resends: i32,
    /// How many votes there have to be.
    pub votes: i32,
    /// For how many seconds somebody cannot report again.
    pub pause: i32,
}

impl GuideCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        Self {
            to_accept: settings.number("guardians.accept.timer", 90),
            most: settings.number("guardians.maximum.guardians.total", 10),
            resends: settings.number("guardians.maximum.resends", 2),
            votes: settings.number("guardians.minimum.votes", 5),
            pause: settings.number("guardians.reporting.cooldown", 900),
        }
    }
}

/// Somebody who is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Who<K> {
    /// What they came in with.
    pub key: K,
    /// Their number.
    pub user: i32,
}

/// What somebody hears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News<K> {
    /// How many there are on duty, and whether they are one.
    Duty {
        /// Whether they are on duty.
        is_on: bool,
        /// How many guides there are.
        guides: usize,
        /// How many guardians.
        guardians: usize,
    },
    /// A newcomer is offered to a guide, and waits for an answer.
    Offered {
        /// Whether the guide hears it, rather than the newcomer.
        is_guide: bool,
        /// What it is about.
        kind: i32,
        /// What the newcomer says.
        text: String,
        /// How many seconds that takes, or how many the guide has.
        wait: i32,
    },
    /// A guide has taken a newcomer.
    Begun {
        /// The newcomer.
        newcomer: Who<K>,
        /// The guide.
        guide: Who<K>,
    },
    /// One of them says something.
    Said(i32, String),
    /// The other one types, or no longer does.
    Types(bool),
    /// It is over. Whether as it should be.
    Ended(bool),
    /// The window can go.
    Detached,
    /// Something is wrong with what they ask.
    Refused(Refusal),
    /// A case is waiting for a guardian, who has so many seconds to take it.
    Called(i32),
    /// What a guardian is to judge: how many seconds they have, since when it is, in milliseconds since 1970, and who said
    /// what, the first one being the one it is about.
    Case(i32, i64, Vec<(i32, String)>),
    /// How the others have voted so far.
    Votes(Vec<Vote>),
    /// How it was decided, how they had voted, and how the others had.
    Verdict(Vote, Vote, Vec<Vote>),
    /// The case is no longer theirs.
    Dismissed,
    /// What has come of what somebody has reported.
    Decided(Resolution),
}

/// What is wrong with what somebody asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// They are being helped already.
    Busy = 0,
    /// There is no guide.
    NoGuides = 1,
    /// There are not enough guardians.
    NoGuardians = 2,
}

/// What comes of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// Something is done.
    ActedOn = 0,
    /// Moderators look at it.
    Forwarded = 1,
    /// There was nothing wrong.
    Misuse = 2,
}

/// A session that is over, as it is written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    /// Who has helped, or 0 for nobody.
    pub guide: i32,
    /// Whom.
    pub newcomer: i32,
    /// What they had to say.
    pub text: String,
    /// Whether they would recommend the guide, if they have said so.
    pub recommends: Option<bool>,
    /// When they asked, in seconds since 1970.
    pub since: i64,
    /// When it ended.
    pub until: i64,
    /// How often something was said.
    pub messages: i32,
}

/// Something that comes of what somebody does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect<K> {
    /// Somebody hears something, if they are still in.
    Tell(K, News<K>),
    /// Something counts for somebody.
    Counts(Who<K>, &'static str),
    /// A session is to be written down.
    Remember(Past),
    /// Moderators are to look at a case.
    Forward {
        /// Who has reported it, and what they are called.
        by: (i32, String),
        /// Whom.
        whom: (i32, String),
    },
}

/// Something that is to happen later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alarm<K> {
    /// A guide has had their time to take this newcomer, as far as this is still the offer.
    Offer(u64, K, u32),
    /// A guardian has had their time to take this case.
    Call(u64, K),
    /// It is time to vote in this case, unless there was another round since.
    Round(u64, u32),
    /// More guardians may have come for this case.
    Search(u64),
}

/// Everybody on duty, and what they are at.
#[derive(Debug)]
pub struct Guides<K> {
    care: GuideCare,
    /// The guides on duty, and whether each is helping somebody.
    on_duty: Vec<(Who<K>, bool)>,
    /// Those of them who only show people around.
    only_tours: Vec<K>,
    tours: Vec<Tour<K>>,
    /// When somebody has asked for help, and when they got it, in seconds.
    waits: BTreeMap<i64, i64>,
    panel: Panel<K>,
    alarms: Vec<(i64, Alarm<K>)>,
    numbers: u64,
}

/// What comes of something, in order.
pub(crate) type Effects<K> = Vec<Effect<K>>;

impl<K: Copy + Eq + Debug> Guides<K> {
    /// Nobody is on duty.
    #[must_use]
    pub fn new(care: GuideCare) -> Self {
        Self {
            care,
            on_duty: Vec::new(),
            only_tours: Vec::new(),
            tours: Vec::new(),
            waits: BTreeMap::new(),
            panel: Panel::default(),
            alarms: Vec::new(),
            numbers: 0,
        }
    }

    const fn number(&mut self) -> u64 {
        self.numbers = self.numbers.saturating_add(1);
        self.numbers
    }

    fn wake_at(&mut self, at: i64, alarm: Alarm<K>) {
        self.alarms.push((at, alarm));
    }

    /// When something is to happen next, in milliseconds since 1970.
    #[must_use]
    pub fn next_alarm(&self) -> Option<i64> {
        self.alarms.iter().map(|(at, _)| *at).min()
    }

    /// Does what is due by now, in milliseconds since 1970.
    pub fn ring(&mut self, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        while let Some(at) = self.next_alarm().filter(|&at| at <= now) {
            let Some(place) = self.alarms.iter().position(|(other, _)| *other == at) else {
                break;
            };
            match self.alarms.remove(place).1 {
                Alarm::Offer(tour, guide, offer) => {
                    self.offer_runs_out(tour, guide, offer, at, &mut effects);
                }
                Alarm::Call(case, guardian) => self.call_runs_out(case, guardian, at, &mut effects),
                Alarm::Round(case, round) => self.round_ends(case, round, at, &mut effects),
                Alarm::Search(case) => self.find_guardians(case, at, &mut effects),
            }
        }
        effects
    }

    /// Forgets what is over: sessions nobody has said anything about, and old cases. `now` is milliseconds since 1970.
    pub fn tidy(&mut self, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        self.forget_sessions(now, &mut effects);
        self.panel.tidy(now);
        effects
    }

    /// Somebody leaves the hotel.
    pub fn leave(&mut self, who: Who<K>, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        self.leave_session(who, now, &mut effects);
        self.on_duty.retain(|(guide, _)| guide.key != who.key);
        self.only_tours.retain(|&guide| guide != who.key);
        self.leave_panel(who, &mut effects);
        effects
    }
}

/// Milliseconds as seconds.
const fn seconds(millis: i64) -> i64 {
    millis.div_euclid(1000)
}
