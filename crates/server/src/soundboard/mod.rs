//! The soundboard: pads that somebody presses for everybody in the room to hear something.
//!
//! Which pads there are is for the hotel to know, in what order, from which rank on, and how long somebody has to wait
//! before they press the same one again. What is heard is a file the client finds by the name of the pad in its own list,
//! or at an address. How long people wait between any two pads goes by their rank, and whether there are pads in a room at
//! all is for its owner to say.

mod address;
pub(crate) mod folder;
mod manifest;
pub mod packet;
pub(crate) mod table;

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use polaris_game::Pad;
use polaris_protocol::{Packet, WriteError};

pub use address::is_address;
pub use folder::{Added, FolderCare, Report, SyncError, name_for, sync, title_for};

use crate::account::Rank;

/// How many pads there may be.
pub const MOST: usize = 500;
/// For how many seconds a pad may have people wait at most.
pub const LONGEST_PAUSE: i32 = 3600;
/// For how many seconds a rank has people wait that does not say.
pub const USUAL_PAUSE: i32 = 60;
/// The pause of a draft that leaves it as it is.
pub const SAME_PAUSE: i32 = -1;
/// How long what a pad is called may be, and what its sound is called.
const LONGEST_NAME: usize = 64;
/// When those who have to wait no more are forgotten.
const MANY: usize = 10_000;

/// A pad.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sound {
    /// Which pad.
    pub id: i32,
    /// What is on it.
    pub name: String,
    /// What the client knows the sound by, or nothing.
    pub classname: String,
    /// Where the sound is, or nothing.
    pub url: String,
    /// Whether it can be pressed.
    pub is_on: bool,
    /// What the pads are sorted by.
    pub place: i32,
    /// The lowest rank that may press it.
    pub rank: i32,
    /// How many seconds somebody waits before they press it again.
    pub pause: i32,
}

impl Sound {
    /// Whether somebody of this rank may press it.
    #[must_use]
    pub const fn is_for(&self, rank: i32) -> bool {
        self.is_on && rank >= self.rank
    }
}

/// How a pad is to be from now on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PadDraft {
    /// Which pad, or 0 for a new one.
    pub id: i32,
    /// What is to be on it.
    pub name: String,
    /// What the client knows the sound by.
    pub classname: String,
    /// Where the sound is.
    pub url: String,
    /// The lowest rank that may press it.
    pub rank: i32,
    /// Whether it can be pressed.
    pub is_on: bool,
    /// How many seconds somebody waits before they press it again, or [`SAME_PAUSE`].
    pub pause: i32,
}

/// Why a pad is not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadRefusal {
    /// It is not for them to say.
    Forbidden,
    /// It would be called nothing, or too much.
    Name,
    /// There would be nothing to hear.
    Address,
    /// There is no such rank.
    Rank,
    /// These are not all pads, each once.
    Order,
    /// There is no such pad.
    Unknown,
    /// The database did not take it.
    Failed,
    /// There are as many as there may be.
    Full,
    /// Nobody waits that long.
    Pause,
}

/// What came of changing pads: the pad it was about, or 0.
pub type PadVerdict = Result<i32, PadRefusal>;

impl PadDraft {
    /// The same as it is written down, if it can be. Whether there is such a rank is for the hotel to know.
    ///
    /// # Errors
    ///
    /// [`PadRefusal`] when it cannot.
    pub fn checked(self, has_rank: impl FnOnce(i32) -> bool) -> Result<Self, PadRefusal> {
        let name = trim(&self.name).to_owned();
        if name.is_empty() || name.encode_utf16().count() > LONGEST_NAME {
            return Err(PadRefusal::Name);
        }
        let classname = trim(&self.classname).to_lowercase();
        let url = trim(&self.url).to_owned();
        let can_be_heard = (classname.is_empty() || is_classname(&classname))
            && (url.is_empty() || is_address(&url))
            && !(classname.is_empty() && url.is_empty());
        if !can_be_heard {
            return Err(PadRefusal::Address);
        }
        if self.rank < 1 || !has_rank(self.rank) {
            return Err(PadRefusal::Rank);
        }
        if !(SAME_PAUSE..=LONGEST_PAUSE).contains(&self.pause) {
            return Err(PadRefusal::Pause);
        }
        if self.id < 0 {
            return Err(PadRefusal::Unknown);
        }
        Ok(Self {
            name,
            classname,
            url,
            ..self
        })
    }
}

/// Whether a client can know a sound by this.
#[must_use]
pub fn is_classname(text: &str) -> bool {
    let is_sign = |sign| matches!(sign, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
    let text = trim(text);
    (1..=LONGEST_NAME).contains(&text.len()) && text.bytes().all(is_sign)
}

/// Who may press the pads in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pressers {
    /// Nobody.
    #[default]
    Off,
    /// Everybody.
    Everybody,
    /// Those with rights.
    WithRights,
}

impl Pressers {
    /// By the number of the client and the database. One that is none of them is nobody.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Everybody,
            2 => Self::WithRights,
            _ => Self::Off,
        }
    }

    /// The number of the client and the database.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Everybody => 1,
            Self::WithRights => 2,
        }
    }

    /// Why somebody may not press one, if they may not.
    #[must_use]
    pub const fn objection(self, has_rights: bool) -> Option<Silence> {
        match self {
            Self::Off => Some(Silence::Off),
            Self::WithRights if !has_rights => Some(Silence::NoRights),
            Self::WithRights | Self::Everybody => None,
        }
    }
}

/// Why nothing is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    /// They have pressed another so many seconds too short a while ago.
    TooSoon(i32),
    /// There are no pads in the room.
    Off,
    /// There is no such pad for them, or they may say nothing.
    Unavailable,
    /// The pads are for those with rights.
    NoRights,
    /// They have pressed the same so many seconds too short a while ago.
    SameTooSoon(i32),
}

/// Who has to wait until when, in milliseconds since 1970.
#[derive(Debug, Default)]
struct Pauses<K>(HashMap<K, i64>);

impl<K: Eq + Hash> Pauses<K> {
    /// For how many seconds more somebody has to wait, begun ones included.
    fn left(&self, who: &K, now: i64) -> Option<i32> {
        let left = self.0.get(who)?.saturating_sub(now);
        let seconds = left.saturating_add(999).div_euclid(1000);
        (left > 0).then(|| i32::try_from(seconds).unwrap_or(i32::MAX))
    }

    /// Has somebody wait for so many seconds, if that is any.
    fn begin(&mut self, who: K, now: i64, seconds: i32) {
        if seconds <= 0 {
            self.0.remove(&who);
            return;
        }
        let until = now.saturating_add(i64::from(seconds).saturating_mul(1000));
        self.0.insert(who, until);
        if self.0.len() > MANY {
            self.0.retain(|_, until| *until > now);
        }
    }
}

/// The pads of the hotel, and who has to wait before they press another.
#[derive(Debug, Default)]
pub struct Soundboard {
    sounds: Vec<Sound>,
    people: Pauses<i32>,
    pads: Pauses<(i32, i32)>,
}

impl Soundboard {
    /// These pads, in this order.
    #[must_use]
    pub fn new(sounds: Vec<Sound>) -> Self {
        Self {
            sounds,
            ..Self::default()
        }
    }

    /// There are these from now on. Whoever has to wait still has to.
    pub fn replace(&mut self, sounds: Vec<Sound>) {
        self.sounds = sounds;
    }

    /// Every pad, those that are off as well.
    #[must_use]
    pub fn all(&self) -> &[Sound] {
        &self.sounds
    }

    /// The pads somebody of this rank may press.
    pub fn of(&self, rank: i32) -> impl Iterator<Item = &Sound> {
        self.sounds.iter().filter(move |sound| sound.is_for(rank))
    }

    /// What somebody of this rank is told of the pads in a room where these may press them.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when it is too much to send.
    pub fn settings_for(&self, rank: &Rank, openness: Pressers) -> Result<Packet, WriteError> {
        packet::settings(
            openness,
            pause_of(rank),
            &self.of(rank.id).collect::<Vec<_>>(),
        )
    }

    /// Whether these are all pads, each of them once.
    #[must_use]
    pub fn are_all(&self, ids: &[i32]) -> bool {
        let wanted: HashSet<i32> = ids.iter().copied().collect();
        let there: HashSet<i32> = self.sounds.iter().map(|sound| sound.id).collect();
        wanted.len() == ids.len() && wanted == there
    }

    /// Somebody presses a pad at a time in milliseconds since 1970. If it can be heard they have to wait after that.
    ///
    /// # Errors
    ///
    /// [`Silence`] when it cannot.
    pub fn press(&mut self, user: i32, rank: &Rank, pad: i32, now: i64) -> Result<&Sound, Silence> {
        let found = self.sounds.iter().find(|sound| sound.id == pad);
        let Some(sound) = found.filter(|sound| sound.is_for(rank.id)) else {
            return Err(Silence::Unavailable);
        };
        // Whoever is turned away by the pad does not wait any longer for others because of that.
        let same = (user, pad);
        if sound.pause > 0
            && let Some(left) = self.pads.left(&same, now)
        {
            return Err(Silence::SameTooSoon(left));
        }
        let pause = pause_of(rank);
        if pause > 0
            && let Some(left) = self.people.left(&user, now)
        {
            return Err(Silence::TooSoon(left));
        }
        self.people.begin(user, now, pause);
        self.pads.begin(same, now, sound.pause);
        Ok(sound)
    }
}

impl From<&Sound> for Pad {
    fn from(sound: &Sound) -> Self {
        Self {
            id: sound.id,
            name: sound.name.clone(),
            classname: sound.classname.clone(),
            url: sound.url.clone(),
        }
    }
}

/// How many seconds somebody of this rank waits between two pads.
#[must_use]
pub const fn pause_of(rank: &Rank) -> i32 {
    if rank.sound_pause < 0 {
        USUAL_PAUSE
    } else {
        rank.sound_pause
    }
}

/// A text without the blanks and control characters around it.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(|sign| sign <= ' ')
}

#[cfg(test)]
mod tests {
    use super::{PadDraft, PadRefusal, Pressers, Silence, Sound, Soundboard};
    use crate::account::Rank;

    fn draft() -> PadDraft {
        PadDraft {
            name: " Bell ".to_owned(),
            classname: " BELL ".to_owned(),
            rank: 1,
            ..PadDraft::default()
        }
    }

    fn refused(draft: PadDraft) -> Option<PadRefusal> {
        draft.checked(|rank| rank < 8).err()
    }

    #[test]
    fn a_pad_has_a_name_and_something_to_hear() {
        let checked = draft().checked(|_| true);
        let checked = checked.map(|pad| (pad.name, pad.classname));
        assert_eq!(checked, Ok(("Bell".to_owned(), "bell".to_owned())));

        let without = |classname: &str, url: &str| PadDraft {
            classname: classname.to_owned(),
            url: url.to_owned(),
            ..draft()
        };
        assert_eq!(refused(without("", "https://a.b/c.mp3")), None);
        assert_eq!(refused(without("", " ")), Some(PadRefusal::Address));
        assert_eq!(refused(without("a b", "/c.mp3")), Some(PadRefusal::Address));
        assert_eq!(
            refused(without("bell", "ftp://a")),
            Some(PadRefusal::Address)
        );
        let name = "x".repeat(65);
        assert_eq!(
            refused(PadDraft { name, ..draft() }),
            Some(PadRefusal::Name)
        );
    }

    #[test]
    fn what_is_wrong_is_looked_for_in_order() {
        let mut wrong = PadDraft {
            id: -1,
            rank: 8,
            pause: 3601,
            ..draft()
        };
        assert_eq!(refused(wrong.clone()), Some(PadRefusal::Rank));
        wrong.rank = 7;
        assert_eq!(refused(wrong.clone()), Some(PadRefusal::Pause));
        wrong.pause = -2;
        assert_eq!(refused(wrong.clone()), Some(PadRefusal::Pause));
        wrong.pause = -1;
        assert_eq!(refused(wrong), Some(PadRefusal::Unknown));
    }

    #[test]
    fn a_room_that_is_for_some_is_not_for_others() {
        assert_eq!(Pressers::of(3), Pressers::Off);
        assert_eq!(Pressers::Off.objection(true), Some(Silence::Off));
        let some = Pressers::WithRights;
        assert_eq!(some.objection(false), Some(Silence::NoRights));
        assert_eq!(some.objection(true), None);
        assert_eq!(Pressers::Everybody.objection(false), None);
    }

    #[test]
    fn a_pad_that_turns_somebody_away_costs_them_no_other() {
        let sound = |id, pause| Sound {
            id,
            pause,
            rank: 1,
            is_on: true,
            ..Sound::default()
        };
        let mut board = Soundboard::new(vec![sound(1, 10), sound(2, 0)]);
        let rank = Rank {
            id: 1,
            sound_pause: 2,
            ..Rank::default()
        };
        let mut press = |pad, now| board.press(5, &rank, pad, now).map(|sound| sound.id);
        assert_eq!(press(3, 0), Err(Silence::Unavailable));
        assert_eq!(press(1, 0), Ok(1));
        assert_eq!(press(2, 1), Err(Silence::TooSoon(2)));
        assert_eq!(press(2, 2000), Ok(2));
        assert_eq!(press(1, 9001), Err(Silence::SameTooSoon(1)));
        assert_eq!(press(2, 9001), Ok(2));
        assert_eq!(press(1, 10_000), Err(Silence::TooSoon(2)));
        assert_eq!(press(1, 11_001), Ok(1));
    }

    #[test]
    fn an_order_has_every_pad_once() {
        let sound = |id| Sound {
            id,
            ..Sound::default()
        };
        let board = Soundboard::new(vec![sound(1), sound(2)]);
        assert!(board.are_all(&[2, 1]));
        assert!(!board.are_all(&[1]));
        assert!(!board.are_all(&[1, 2, 2]));
        assert!(!board.are_all(&[1, 3]));
    }
}
