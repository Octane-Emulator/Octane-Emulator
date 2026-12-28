//! Changing reward tracks, which staff do in the client.

use std::collections::BTreeMap;

use polaris_game::Goal;

use super::{Level, Prize, Task};
use crate::prize;

/// What sorts of prizes there are, as they are written down, in the order the form has them in.
pub(crate) const REWARDS: [&str; 8] = [
    "duckets", "diamonds", "credits", "badge", "furni", "habbicon", "bot", "pet",
];

/// How long what something goes by may be.
const LONGEST_ID: usize = 64;
/// How long the name of what a track is drawn with may be.
const LONGEST_THEME: usize = 64;
/// How long what else there is to know of something may be.
const LONGEST_DETAIL: usize = 255;
/// How many levels a task has at most.
const MOST_LEVELS: usize = 50;
/// How many of the levels a client sends are read: enough to tell that there are too many.
pub(crate) const LEVELS_READ: i32 = 51;
/// How many hundredths of the points it can be at most.
const MOST_BOOST: i32 = 1000;
/// How many points or how much money it can be at most.
const MOST: i32 = 1_000_000;
/// How long the name of a text may be.
const LONGEST_NAME: usize = 128;
/// How long a text may be.
const LONGEST_TEXT: usize = 1000;
/// How many texts a track has at most.
pub(crate) const MOST_TEXTS: i32 = 200;
/// How many copies of furniture a prize can be.
const MOST_COPIES: i32 = 10;

/// A track without what is on it, as a form has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Form {
    /// What it goes by.
    pub id: String,
    /// What clients draw it with.
    pub theme: String,
    /// The lower, the sooner it comes.
    pub order: i32,
    /// From when it is there, in seconds since 1970, or 0.
    pub starts_at: i32,
    /// From when it no longer is, or 0.
    pub ends_at: i32,
    /// Whether more of it is for sale.
    pub has_premium: bool,
    /// How many hundredths of the points those earn who have paid.
    pub boost: i32,
    /// How many points they get at once.
    pub at_once: i32,
    /// What it costs in diamonds.
    pub diamonds: i32,
    /// And in credits.
    pub credits: i32,
    /// Whether it is there at all.
    pub is_on: bool,
}

/// A change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// A track is like this from now on.
    Track(Form),
    /// A task of this track is.
    Task(String, Task),
    /// A prize of this track is.
    Prize(String, Prize),
    /// These are the words for this track, and there are no others.
    Texts(String, BTreeMap<String, String>),
    /// Something is taken away.
    Delete {
        /// What sort of thing.
        what: String,
        /// The track it is, or is on.
        track: String,
        /// What it goes by there.
        id: String,
    },
}

/// What came of a change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Why it was not made.
    pub problem: Option<String>,
    /// What sort of thing it was about.
    pub what: String,
    /// On which track.
    pub track: String,
    /// What it goes by there.
    pub id: String,
}

impl Edit {
    /// What came of it.
    #[must_use]
    pub fn came_to(&self, problem: Option<String>) -> Outcome {
        let (what, track, id) = match self {
            Self::Track(form) => ("track", &form.id, &*form.id),
            Self::Task(track, task) => ("task", track, &*task.id),
            Self::Prize(track, prize) => ("prize", track, &*prize.id),
            Self::Texts(track, _) => ("texts", track, ""),
            Self::Delete { what, track, id } => (&**what, track, &**id),
        };
        Outcome {
            problem,
            what: what.to_owned(),
            track: track.clone(),
            id: id.to_owned(),
        }
    }

    /// Why it cannot be made, if it cannot.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        let checked = match self {
            Self::Track(form) => form.check(),
            Self::Task(track, task) => check_task(track, task),
            Self::Prize(track, prize) => check_prize(track, prize),
            Self::Texts(track, texts) => check_texts(track, texts),
            Self::Delete { what, track, id } => {
                check_id(track, "track id").and_then(|()| match &**what {
                    "track" => Ok(()),
                    "task" => check_id(id, "task id"),
                    "prize" => check_id(id, "prize id"),
                    _ => Err(format!("Unknown entity: {what}")),
                })
            }
        };
        checked.err()
    }
}

type Check = Result<(), String>;

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn is_plain(text: &str) -> bool {
    let is_plain = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    text.chars().all(is_plain)
}

/// Says this unless it is so.
fn ensure(is_so: bool, problem: impl Into<String>) -> Check {
    if is_so { Ok(()) } else { Err(problem.into()) }
}

fn check_id(id: &str, what: &str) -> Check {
    ensure(!id.trim().is_empty(), format!("The {what} is required"))?;
    ensure(
        length(id) <= LONGEST_ID,
        format!("The {what} is too long (up to {LONGEST_ID} characters)"),
    )?;
    ensure(
        is_plain(id),
        format!("The {what} may only use letters, digits, '_', '-' and '.'"),
    )
}

impl Form {
    fn check(&self) -> Check {
        check_id(&self.id, "track id")?;
        ensure(
            !self.theme.trim().is_empty() && length(&self.theme) <= LONGEST_THEME,
            format!("The theme is required (up to {LONGEST_THEME} characters)"),
        )?;
        ensure(
            self.starts_at >= 0 && self.ends_at >= 0,
            "Start and end must be unix timestamps, 0 for none",
        )?;
        ensure(
            self.starts_at == 0 || self.ends_at == 0 || self.ends_at > self.starts_at,
            "The end must come after the start",
        )?;
        let amounts = [self.at_once, self.diamonds, self.credits];
        ensure(
            self.boost >= 0 && amounts.iter().all(|amount| *amount >= 0),
            "Premium values cannot be negative",
        )?;
        ensure(
            self.boost <= MOST_BOOST,
            format!("The premium boost is at most {MOST_BOOST}% (10x)"),
        )?;
        ensure(
            !self.has_premium || self.boost == 0 || self.boost >= 100,
            "The premium boost is 0 (none) or from 100% (1x) up",
        )?;
        ensure(
            amounts.iter().all(|amount| *amount <= MOST),
            format!("Premium values are at most {MOST}"),
        )
    }
}

fn check_task(track: &str, task: &Task) -> Check {
    check_id(track, "track id")?;
    check_id(&task.id, "task id")?;
    ensure(
        Goal::named(&task.action).is_some(),
        format!("Unknown action type: {}", task.action),
    )?;
    ensure(
        length(&task.detail) <= LONGEST_DETAIL,
        format!("The parameter is too long (up to {LONGEST_DETAIL} characters)"),
    )?;
    ensure(!task.levels.is_empty(), "A task needs at least one level")?;
    ensure(
        task.levels.len() <= MOST_LEVELS,
        format!("A task can have up to {MOST_LEVELS} levels"),
    )?;
    let mut before = 0;
    for &Level { needed, points, .. } in &task.levels {
        ensure(
            needed > before,
            "Level counts must grow: each level needs more than the one before",
        )?;
        ensure(
            (0..=MOST).contains(&points),
            format!("Level points must be between 0 and {MOST}"),
        )?;
        before = needed;
    }
    Ok(())
}

fn check_prize(track: &str, prize: &Prize) -> Check {
    check_id(track, "track id")?;
    check_id(&prize.id, "prize id")?;
    let amount = prize.reward.amount;
    ensure(
        prize.needed >= 0 && amount >= 0 && prize.picture >= 0,
        "Points, amount and product type cannot be negative",
    )?;
    ensure(
        prize.needed <= MOST && amount <= MOST,
        format!("Points and amount are at most {MOST}"),
    )?;
    ensure(
        prize.picture <= i16::MAX.into(),
        "The product type must fit in 16 bits",
    )?;
    let kind = prize.reward.kind.trim().to_lowercase();
    let is_blank = prize.reward.extra.trim().is_empty();
    match prize.reward.prize() {
        prize::Prize::Money(_) => {
            ensure(amount >= 1, format!("A {kind} prize hands out at least 1"))?;
        }
        prize::Prize::Badge(_) => ensure(
            !is_blank,
            "A badge prize needs the badge code in the extra parameters",
        )?,
        prize::Prize::Furniture(_) => {
            ensure(
                !is_blank,
                "A furni prize needs the furni name (items_base.item_name) in the extra parameters",
            )?;
            ensure(
                (1..=MOST_COPIES).contains(&amount),
                format!("A furni prize hands out 1 to {MOST_COPIES} copies"),
            )?;
        }
        prize::Prize::Unreadable => {
            return Err(match &*kind {
                "habbicon" => "A Habbicon prize needs the Habbicon id in the extra parameters",
                "bot" => {
                    "A bot prize needs at least \"figure:<figure>\" in the extra parameters (full form: \
                     <ai type>;name:<name>;figure:<figure>;gender:<M|F>;motto:<motto>)"
                }
                _ => {
                    "A pet prize needs \"<type> <race> <colour> [name]\" in the extra parameters, e.g. \
                     15 2 FFFFFF Horse"
                }
            }
            .to_owned());
        }
        prize::Prize::Unknown => {
            return Err(format!("Unknown reward type: {}", prize.reward.kind));
        }
        prize::Prize::Habbicon(_) | prize::Prize::Bot(_) | prize::Prize::Pet(_) => {}
    }
    ensure(
        length(&prize.reward.extra) <= LONGEST_DETAIL,
        format!("The extra parameters are too long (up to {LONGEST_DETAIL} characters)"),
    )
}

fn check_texts(track: &str, texts: &BTreeMap<String, String>) -> Check {
    check_id(track, "track id")?;
    for (name, text) in texts {
        ensure(
            !name.trim().is_empty() && length(name) <= LONGEST_NAME,
            format!("A text key is required (up to {LONGEST_NAME} characters)"),
        )?;
        ensure(
            is_plain(name),
            format!("The text key {name} may only use letters, digits, '_', '-' and '.'"),
        )?;
        ensure(
            length(text) <= LONGEST_TEXT,
            format!("The text {name} is too long (up to {LONGEST_TEXT} characters)"),
        )?;
    }
    Ok(())
}
