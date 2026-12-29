//! Talking.
//!
//! By the time a [`Line`] reaches the room it is one that may be said: whether somebody is muted,
//! says too much at once or uses a word the hotel does not allow is settled before
//! [`Command::Say`](super::Command::Say) is sent. The room decides who hears it, which only it can,
//! knowing where everybody stands.
//!
//! # Who hears a line
//!
//! Something said is heard as far as the room's [hearing distance](ChatRules::distance), and all over
//! the room by those with rights in it. Something shouted is heard by everybody, and something
//! whispered by the two it is between. What is said or shouted in a tent stays there. Nobody hears somebody they ignore or have blocked.
//!
//! Whoever hears somebody else say something aloud looks their way for a moment. So does everybody
//! when a [bot](super::bot) speaks, which is heard all over the room, but for those who ignore bots.

mod delivery;
mod emotion;
mod furniture;
mod mask;

use std::collections::HashSet;

pub(super) use delivery::Glance;
pub use emotion::Emotion;
pub use furniture::{Echoes, Talker};

/// Something somebody says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// How it is said, and to whom.
    pub voice: Voice,
    /// The words.
    pub text: String,
    /// The face they make.
    pub emotion: Emotion,
    /// The speech bubble it is shown in, by its number.
    pub bubble: i32,
    /// The colour it is written in, as their client gave it. Empty for the bubble's own.
    pub colour: String,
    /// The bubble they have chosen, if furniture that hears this line is to say something as well.
    pub stirs: Option<i32>,
}

/// How something is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    /// To whoever is near enough.
    Talk,
    /// To the whole room.
    Shout,
    /// To one user, by their id.
    Whisper(i32),
}

/// What somebody hears of what the others say.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and any goes with any"
)]
pub struct Ears {
    /// Whom they ignore. Their client is told, so that it can offer to stop.
    pub ignored: HashSet<i32>,
    /// Whom they have blocked, which their client knows of already.
    pub blocked: HashSet<i32>,
    /// Words they do not want to read. They are masked in what the others say, not in their own.
    pub masked: Vec<String>,
    /// Whether they are shown what others whisper to each other.
    pub hears_whispers: bool,
    /// Whether they are shown what is said in a tent they are not in.
    pub hears_tents: bool,
    /// Whether their client draws the chat the old way, which has no place for a rank before a name.
    pub draws_old_chat: bool,
    /// Whether they want to hear nothing of what bots say.
    pub ignores_bots: bool,
    /// Whether they want to hear nothing of what pets say.
    pub ignores_pets: bool,
    /// Whether they do not want to be shown the messages of wired.
    pub ignores_wired: bool,
}

impl Ears {
    fn are_shut_to(&self, user: i32) -> bool {
        self.ignored.contains(&user) || self.blocked.contains(&user)
    }
}

/// How somebody comes across when they say something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Presence {
    /// Their name with their rank before it, if theirs is shown. The clients are given it for the
    /// length of a line.
    pub titled_name: Option<String>,
    /// Whether what they say is heard all over the room.
    pub carries: bool,
    /// Whether the room's filter leaves what they say alone.
    pub is_unfiltered: bool,
    /// Whether they are heard where nobody else is.
    pub is_always_heard: bool,
}

/// What holds for all chat in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRules {
    /// How many squares away something said is heard. Below zero, only by whoever says it and those
    /// with rights in the room.
    pub distance: i32,
    /// Words the room does not allow. They are masked for everybody.
    pub banned_words: Vec<String>,
    /// What is read in the place of a word somebody has [masked](Ears::masked) for themselves.
    pub mask: String,
    /// Whether people may whisper where nobody is heard.
    pub whispers_pass_silence: bool,
    /// Whether only those with rights in the room may say something. The hotel looks after that for what people say
    /// themselves, and the room for what boxes have them say.
    pub is_quiet: bool,
}

impl Default for ChatRules {
    fn default() -> Self {
        Self {
            distance: 50,
            banned_words: Vec::new(),
            mask: mask::MASK.to_owned(),
            whispers_pass_silence: false,
            is_quiet: false,
        }
    }
}
