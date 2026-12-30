//! What the hotel does for people who are new: a tour, a gift, a look and a room to begin with, and an address for
//! their mail.

pub mod packet;
pub mod records;
mod table;

use crate::house::Settings;
use crate::navigator::trim;

/// How many seconds a day has.
const DAY: i64 = 86_400;
/// How long an address can be, as clients count.
const LONGEST_ADDRESS: usize = 48;
/// How many rooms to begin with are held out at once.
pub const MOST_TEMPLATES: usize = 50;

/// The link that has a client hold out the rooms where new people meet.
pub const LOBBIES: &str = "nux/lobbyoffer/show";

/// What the tour points at, one after another.
const SIGHTS: [&str; 11] = [
    "BOTTOM_BAR_RECEPTION",
    "BOTTOM_BAR_NAVIGATOR",
    "CHAT_INPUT",
    "CHAT_HISTORY_BUTTON",
    "MEMENU_CLOTHES",
    "BOTTOM_BAR_CATALOGUE",
    "CREDITS_BUTTON",
    "DUCKETS_BUTTON",
    "DIAMONDS_BUTTON",
    "FRIENDS_BAR_ALL_FRIENDS",
    "BOTTOM_BAR_NAVIGATOR",
];

/// What is settled about people who are new.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewcomerCare {
    /// For how many days somebody is new. Below 0 everybody always is.
    pub days: i64,
    /// Whether they choose a gift after the tour.
    pub gives_gifts: bool,
    /// Whether somebody whose account a website made is asked how they look and where they live.
    pub asks_at_first: bool,
    /// What is settled about addresses.
    pub mail: MailCare,
}

/// What is settled about the addresses people have their mail sent to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailCare {
    /// Whether anybody can say theirs in the client.
    pub can_change: bool,
    /// Whether only somebody who has none can, for the client does not ask for a password.
    pub needs_password: bool,
}

impl Default for NewcomerCare {
    fn default() -> Self {
        Self {
            days: 7,
            gives_gifts: false,
            asks_at_first: true,
            mail: MailCare {
                can_change: true,
                needs_password: true,
            },
        }
    }
}

impl NewcomerCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        Self {
            days: settings.number("hotel.new_identity.days", 7),
            gives_gifts: settings.flag("hotel.nux.gifts.enabled", false),
            asks_at_first: settings.flag("hotel.first_login.setup.enabled", true),
            mail: MailCare {
                can_change: settings.flag("hotel.email.change.enabled", true),
                needs_password: settings.flag("hotel.email.change.requires_password", true),
            },
        }
    }

    /// How new somebody is, as clients number it: not, new, or new and not through with the tour and its gift.
    #[must_use]
    pub const fn novelty(&self, joined: i64, now: i64, is_through: bool) -> i32 {
        if self.days < 0 {
            return 1;
        }
        let is_new = self.days > 0
            && joined > 0
            && now.saturating_sub(joined) < self.days.saturating_mul(DAY);
        match (is_new, is_through) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        }
    }
}

/// How far somebody is with the tour that a new user gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is so or not whatever the others are"
)]
pub struct Tour {
    /// Whether they are through with it.
    pub is_over: bool,
    /// What comes next, from 1.
    pub step: i32,
    /// Whether their client has something of it on the screen.
    pub is_shown: bool,
    /// Whether they have had the gift that comes after it, or never will.
    pub is_rewarded: bool,
    /// Whether they have chosen that gift. It is made a moment later, and until then nothing else can be chosen.
    pub has_chosen: bool,
}

impl Default for Tour {
    fn default() -> Self {
        Self {
            is_over: false,
            step: 1,
            is_shown: false,
            has_chosen: false,
            is_rewarded: false,
        }
    }
}

impl Tour {
    /// How it was left. Before the gift was written down, whoever was through had it, except for those who are in
    /// the middle of it by what is written.
    #[must_use]
    pub const fn left(is_over: bool, step: i32, is_rewarded: bool) -> Self {
        let step = if step < 1 { 1 } else { step };
        Self {
            is_over,
            step,
            is_shown: false,
            has_chosen: false,
            is_rewarded: is_rewarded || (is_over && step == 1),
        }
    }

    /// Whether nothing is left of it.
    #[must_use]
    pub const fn is_through(self) -> bool {
        self.is_over && self.is_rewarded
    }

    fn sight(self) -> Option<&'static str> {
        let place = usize::try_from(self.step).ok()?.checked_sub(1)?;
        SIGHTS.get(place).copied()
    }

    /// Goes on, to what the client is to point at and the number of the step. Once there is nothing left to point at it is over.
    pub fn go_on(&mut self) -> Option<(&'static str, i32)> {
        let step = self.step;
        let sight = self.sight().filter(|_| !self.is_over);
        if sight.is_some() {
            self.is_shown = true;
            self.step = step.saturating_add(1);
        } else {
            self.end();
        }
        sight.map(|sight| (sight, step))
    }

    /// Begins or goes on, now that they are in a room where it can be, unless something of it is on their screen.
    pub fn take_up(&mut self) -> Option<(&'static str, i32)> {
        if self.is_over || self.is_shown {
            return None;
        }
        if self.sight().is_none() {
            self.step = 1;
        }
        self.go_on()
    }

    /// It is over. Its gift is another matter.
    pub const fn end(&mut self) {
        self.is_over = true;
        self.is_shown = false;
    }

    /// Where to begin the next time: what was on the screen and not answered comes again.
    #[must_use]
    pub fn unfinished(self) -> i32 {
        if self.is_shown && !self.is_over {
            self.step.saturating_sub(1).max(1)
        } else {
            self.step
        }
    }
}

/// The link that has a client point at something, with these words beside it.
#[must_use]
pub fn pointer(sight: &str, words: &str) -> String {
    format!("helpBubble/add/{sight}/{words}")
}

/// One of the gifts that a new user chooses from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarterGift {
    /// What it is.
    pub what: Starter,
    /// A picture of it.
    pub picture: String,
}

/// What such a gift is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Starter {
    /// A piece of furniture, by its name.
    Piece(String),
    /// A room like another, by what is written of its number.
    Room(String),
}

/// Why an address is not taken, as clients number it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Mistake {
    /// It is none.
    Malformed = 1,
    /// It is too long.
    TooLong = 2,
    /// Somebody else has it, or it cannot be written down.
    Taken = 3,
}

/// The address that somebody means by this.
///
/// # Errors
///
/// The [`Mistake`] in it.
pub fn address(text: &str) -> Result<String, Mistake> {
    let text = trim(text);
    if text.encode_utf16().count() > LONGEST_ADDRESS {
        return Err(Mistake::TooLong);
    }
    let is_space = |letter: char| matches!(letter, ' ' | '\t'..='\r');
    let is_address = text.split_once('@').is_some_and(|(name, host)| {
        !name.is_empty()
            && !host.contains('@')
            && host.contains('.')
            && host.split('.').all(|part| !part.is_empty())
    });
    if is_address && !text.contains(is_space) {
        Ok(text.to_lowercase())
    } else {
        Err(Mistake::Malformed)
    }
}

#[cfg(test)]
mod tests {
    use super::Tour;

    #[test]
    fn what_was_not_answered_comes_again() {
        let mut tour = Tour::left(false, 0, false);
        assert_eq!(tour.take_up(), Some(("BOTTOM_BAR_RECEPTION", 1)));
        assert_eq!(tour.take_up(), None);
        assert_eq!(tour.go_on(), Some(("BOTTOM_BAR_NAVIGATOR", 2)));
        assert_eq!((tour.step, tour.unfinished()), (3, 2));
        tour.step = 12;
        assert_eq!(tour.go_on(), None);
        assert!(tour.is_over && !tour.is_through());
        assert!(Tour::left(true, 1, false).is_through());
        assert!(!Tour::left(true, 12, false).is_through());
    }
}
