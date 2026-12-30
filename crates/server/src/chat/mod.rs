//! The hotel's side of chat: what may be said, and what is kept of it.
//!
//! Who hears a line is for [the room](octane_game::room::chat) to say. Whether it is said at all is
//! settled here, before the room hears of it: a client that sends a hundred lines at once has the
//! hundredth refused as surely as if the room had been asked about each.
//!
//! - [`Editor`] makes what somebody writes fit to be said: [`WordFilter`] takes out what nobody
//!   should read, and [`Bubbles`] says who may wear which speech bubble.
//! - [`settle`] and [`without_markup`] leave of a text what is not meant for a browser.
//! - [`Pace`] notices when somebody says too much.
//! - [`ChatRecord`] is what stays with an account: whom they ignore, and until when they are muted.

pub mod packet;
pub mod records;
pub mod words;

mod bubble;
mod editor;
mod filter;
mod markup;
mod pace;
mod record;
pub(crate) mod table;

pub use bubble::{Bubble, Bubbles};
pub(crate) use editor::shorten;
pub use editor::{
    UNFILTERED, {Editor, Wording},
};
pub use filter::{Judgement, Word, WordFilter, plain};
pub use markup::{settle, without_markup};
pub use pace::{FloodRules, OnFlood, Pace, Verdict};
pub use record::{ChatRecord, Ignored};

use crate::account::Account;
use octane_game::{Ears, Presence};

/// The hotel's rules for chat.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and named after what it does"
)]
pub struct Etiquette {
    /// How long a line may be, in the client's way of counting: letters most of the time, and two
    /// for what is no letter, such as a smiley. What is over is cut off.
    pub max_length: usize,
    /// Whether what is said in rooms is written down.
    pub keeps_log: bool,
    /// What counts as saying too much, and what comes of it.
    pub flood: FloodRules,
    /// Whether the word filter looks at what is said in rooms.
    pub filters_rooms: bool,
    /// Whether it sees through words written with other signs than letters.
    pub sees_through: bool,
    /// How long somebody is muted for a word that is to be reported, in seconds.
    pub mute_for_reported: i32,
    /// What is read in the place of a word somebody does not want to see.
    pub mask: String,
    /// Whether those who are out of sight may say nothing.
    pub mutes_unseen: bool,
    /// Whether people may whisper where furniture has nobody heard.
    pub whispers_pass_silence: bool,
    /// How a rank is written before a name, with `%prefix%` and `%color%` in it.
    pub rank_format: String,
    /// Whether staff may be ignored like anybody else.
    pub staff_may_be_ignored: bool,
    /// Bubbles nobody may wear but those who may wear any.
    pub banned_bubbles: Vec<i32>,
}

/// Something a client says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// How, and to whom.
    pub tone: Tone,
    /// The words.
    pub text: String,
    /// The bubble it is to be shown in.
    pub bubble: i32,
    /// The colour it is to be written in, or nothing.
    pub colour: String,
}

/// How a client says something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tone {
    /// To whoever is near.
    Talk,
    /// To the whole room.
    Shout,
    /// To somebody of this name.
    Whisper(String),
}

/// Something that was said in a room, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The room it was said in. The reference implementation asks where they are when it writes the
    /// log, which is a moment later: no room at all if they have left by then.
    pub room: i32,
    /// Who said it.
    pub from: i32,
    /// Whom they whispered it to, if they did.
    pub to: Option<i32>,
    /// What they wrote, before anything was taken out of it.
    pub text: String,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// How somebody comes across in a room.
#[must_use]
pub fn presence(account: &Account, etiquette: &Etiquette) -> Presence {
    let rank = &account.rank;
    Presence {
        titled_name: (!rank.prefix.is_empty()).then(|| {
            let title = etiquette
                .rank_format
                .replace("%color%", &rank.prefix_colour)
                .replace("%prefix%", &rank.prefix);
            title + &account.name
        }),
        carries: rank.holds("acc_chat_no_limit"),
        is_unfiltered: rank.holds("acc_chat_no_filter"),
        is_always_heard: rank.holds("acc_nomute"),
    }
}

/// What somebody hears in a room.
#[must_use]
pub fn ears(account: &Account) -> Ears {
    let record = &account.chat;
    Ears {
        ignored: record.ignored.iter().copied().collect(),
        blocked: record.blocked.iter().copied().collect(),
        masked: record.masked_words.clone(),
        hears_whispers: account.rank.holds("acc_see_whispers"),
        hears_tents: account.rank.holds("acc_see_tentchat"),
        draws_old_chat: account.preferences.old_chat,
        ignores_bots: account.preferences.ignores_bots,
        ignores_pets: account.preferences.ignores_pets,
        ignores_wired: account.preferences.no_wired_whispers,
    }
}

#[cfg(test)]
mod tests {
    use super::{Etiquette, ears, presence};
    use crate::account::Grant;
    use crate::{House, sample};

    #[test]
    fn a_rank_with_a_prefix_is_written_before_the_name() {
        let etiquette: Etiquette = House::default().chat;
        let mut account = sample::account(7);
        assert_eq!(presence(&account, &etiquette).titled_name, None);

        account.rank.prefix = "ADM".to_owned();
        account.rank.prefix_colour = "#A1A1A1".to_owned();
        assert_eq!(
            presence(&account, &etiquette).titled_name.as_deref(),
            Some("[<font color=\"#A1A1A1\">ADM</font>] user-7")
        );
    }

    #[test]
    fn what_a_rank_may_do_in_chat_is_its_own_permission_each() {
        let mut account = sample::account(7);
        let etiquette = House::default().chat;
        let plain = (presence(&account, &etiquette), ears(&account));
        let mut with = |permission: &str| {
            account.rank.permissions = [(permission.to_owned(), Grant::Held)].into();
            let presence = presence(&account, &etiquette);
            [
                presence.carries,
                presence.is_unfiltered,
                ears(&account).hears_whispers,
            ]
        };

        assert_eq!(with("acc_chat_no_limit"), [true, false, false]);
        assert_eq!(with("acc_chat_no_filter"), [false, true, false]);
        assert_eq!(with("acc_see_whispers"), [false, false, true]);
        assert_eq!(plain, Default::default());
    }
}
