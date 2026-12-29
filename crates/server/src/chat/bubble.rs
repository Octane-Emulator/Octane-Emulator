//! Which speech bubbles there are, and who may wear them.
//!
//! The client draws a bubble by its number. It has some of its own, a hotel may sell others and list
//! them in its database, and those it has added to its client without listing them are let through
//! up to a number: only the client can know them.

use std::collections::HashMap;

use crate::account::Account;

/// The bubble of somebody who has not chosen one, or may not wear the one they have.
const PLAIN: i32 = 0;
/// The one the hotel warns people in.
const WARNS: i32 = 1;

/// The last bubble that is let through without being listed.
const LAST_UNLISTED: i32 = 1000;
/// The bubbles of teams in a game, which only the hotel puts anybody in.
const TEAMS: std::ops::RangeInclusive<i32> = 130..=133;

/// The bubbles everybody may choose.
const FOR_EVERYBODY: [i32; 7] = [PLAIN, 3, 4, 5, 6, 7, 23];
/// The bubbles of the club.
const FOR_THE_CLUB: [i32; 18] = [
    9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 20, 21, 22, 24, 25, 26, 27, 29,
];
/// The client's own bubbles in which furniture does not hear what is said, besides those from [`FIRST_UNHEARD`] on.
const UNHEARD: [i32; 13] = [8, 9, 10, 24, 25, 26, 28, 29, 32, 33, 35, 36, 38];
/// Of the client's own bubbles these are the last ones, and furniture hears nothing that is said in any from here on.
const FIRST_UNHEARD: i32 = 39;
/// The client's own bubbles that stay as they are, whatever somebody has chosen.
const STAYS: [i32; 6] = [8, 23, 28, 29, 34, 37];
/// The bubble of ambassadors.
const FOR_AMBASSADORS: i32 = 37;

/// What the client's own bubbles are called, from the plain one on.
const NAMES: [&str; 39] = [
    "normal",
    "alert",
    "bot",
    "red",
    "blue",
    "yellow",
    "green",
    "black",
    "fortune teller",
    "zombie arm",
    "skeleton",
    "light blue",
    "pink",
    "purple",
    "dark yellow",
    "dark blue",
    "hearts",
    "roses",
    "unused",
    "pig",
    "dog",
    "blaze it",
    "dragon",
    "staff",
    "bats",
    "messenger",
    "steampunk",
    "thunder",
    "parrot",
    "pirate",
    "bot guide",
    "bot rentable",
    "scary thing",
    "frank",
    "wired",
    "goat",
    "santa",
    "ambassador",
    "radio",
];

const AMBASSADOR: &str = "acc_ambassador";
const ANY_BUBBLE: &str = "acc_anychatcolor";

/// A bubble a hotel has listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bubble {
    /// Its number.
    pub number: i32,
    /// The permission it takes to be seen in it, or nothing.
    pub permission: String,
    /// The offer in the shop that it is, or 0 when it is not sold.
    pub sold_by: i32,
    /// Whether furniture that has something to say answers what is said in it.
    pub stirs_furniture: bool,
    /// Whether whoever is to speak in it does so in the one they have chosen, if they have.
    pub gives_way: bool,
}

/// Every bubble there is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bubbles {
    listed: HashMap<i32, Bubble>,
    pub(super) banned: Vec<i32>,
}

impl Bubbles {
    /// The client's own bubbles and these, of which some are banned.
    #[must_use]
    pub fn new(listed: impl IntoIterator<Item = Bubble>, banned: Vec<i32>) -> Self {
        Self {
            listed: listed
                .into_iter()
                .map(|bubble| (bubble.number, bubble))
                .collect(),
            banned,
        }
    }

    /// The same, but for the hotel having listed these.
    #[must_use]
    pub fn with_listed(&self, listed: impl IntoIterator<Item = Bubble>) -> Self {
        Self::new(listed, self.banned.clone())
    }

    /// What people call a bubble. The hotel's own are only known by their numbers.
    #[must_use]
    pub fn name(&self, bubble: i32) -> String {
        let known = self.known(bubble);
        let named = usize::try_from(known).ok().and_then(|at| NAMES.get(at));
        named.map_or_else(|| known.to_string(), |name| (*name).to_owned())
    }

    /// Whether a bubble is sold.
    #[must_use]
    pub fn is_sold(&self, bubble: i32) -> bool {
        let listed = self.listed.get(&bubble);
        listed.is_some_and(|bubble| bubble.sold_by > 0)
    }

    /// Which bubble an offer in the shop is, or 0 when it is none.
    #[must_use]
    pub fn sold_as(&self, offer: i32) -> i32 {
        let sold = self
            .listed
            .values()
            .filter(|bubble| bubble.sold_by == offer);
        sold.map(|bubble| bubble.number).max().unwrap_or(0)
    }

    /// Whether somebody may choose a bubble to talk in.
    #[must_use]
    pub fn may_choose(&self, bubble: i32, account: &Account, now: i64) -> bool {
        if account.rank.holds(ANY_BUBBLE) {
            return true;
        }
        if self.banned.contains(&bubble) {
            return false;
        }
        if self.listed.get(&bubble).is_some_and(|b| b.sold_by > 0) {
            return account.chat.owned_bubbles.contains(&bubble);
        }
        FOR_EVERYBODY.contains(&bubble)
            || FOR_THE_CLUB.contains(&bubble) && account.is_in_club(now)
            || bubble == FOR_AMBASSADORS && account.rank.holds(AMBASSADOR)
    }

    /// Whether furniture that has something to say answers what is said in a bubble.
    #[must_use]
    pub fn stirs_furniture(&self, bubble: i32) -> bool {
        match self.listed.get(&bubble) {
            Some(listed) => listed.stirs_furniture,
            None => {
                TEAMS.contains(&bubble)
                    || (PLAIN..FIRST_UNHEARD).contains(&bubble) && !UNHEARD.contains(&bubble)
            }
        }
    }

    /// Whether somebody who is to speak in a bubble does so in the one they have chosen, if they have.
    #[must_use]
    pub fn gives_way(&self, bubble: i32) -> bool {
        match self.listed.get(&bubble) {
            Some(listed) => listed.gives_way,
            None => !TEAMS.contains(&bubble) && !STAYS.contains(&bubble),
        }
    }

    /// The bubble somebody is warned in as if they had said it themselves.
    #[must_use]
    pub fn warns_in(&self, account: &Account) -> i32 {
        let chosen = account.preferences.chat_bubble;
        let is_open = self.gives_way(WARNS);
        let bubble = if is_open && chosen != PLAIN {
            chosen
        } else {
            WARNS
        };
        let may_have_any = account.rank.holds(ANY_BUBBLE);
        let is_banned = self.banned.contains(&bubble) && !may_have_any;
        let listed = self.listed.get(&bubble);
        let takes = listed.map_or("", |listed| listed.permission.as_str());
        if is_banned && self.gives_way(bubble) || !takes.is_empty() && !account.rank.holds(takes) {
            PLAIN
        } else {
            bubble
        }
    }

    /// The bubble somebody is seen in who asks for this one.
    #[must_use]
    pub fn shown(&self, asked: i32, account: &Account, now: i64) -> i32 {
        let bubble = self.known(asked);
        if !TEAMS.contains(&bubble) && self.may_use(bubble, account, now) {
            bubble
        } else {
            PLAIN
        }
    }

    /// Whether there is this bubble, and somebody may have something said in it.
    #[must_use]
    pub fn may_use(&self, bubble: i32, account: &Account, now: i64) -> bool {
        let takes = match self.listed.get(&bubble) {
            Some(listed) => listed.permission.as_str(),
            None if bubble == FOR_AMBASSADORS => AMBASSADOR,
            None => "",
        };
        self.known(bubble) == bubble
            && self.may_choose(bubble, account, now)
            && (takes.is_empty() || account.rank.holds(takes))
    }

    /// This bubble if there may be one with its number, and otherwise the plain one.
    #[must_use]
    pub fn known(&self, bubble: i32) -> i32 {
        let is_known =
            (PLAIN..=LAST_UNLISTED).contains(&bubble) || self.listed.contains_key(&bubble);
        if is_known { bubble } else { PLAIN }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bubble, Bubbles};

    #[test]
    fn furniture_hears_what_is_said_in_some_bubbles() {
        let listed = |number, stirs_furniture| Bubble {
            number,
            permission: String::new(),
            sold_by: 0,
            stirs_furniture,
            gives_way: !stirs_furniture,
        };
        let bubbles = Bubbles::new([listed(3, false), listed(200, true)], Vec::new());
        let heard: Vec<i32> = (0..300).filter(|&b| bubbles.stirs_furniture(b)).collect();
        let right = [
            0, 1, 2, 4, 5, 6, 7, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 27, 30, 31,
            34, 37, 130, 131, 132, 133, 200,
        ];
        assert_eq!(heard, right);
        let stays: Vec<i32> = (0..300).filter(|&b| !bubbles.gives_way(b)).collect();
        assert_eq!(stays, [8, 23, 28, 29, 34, 37, 130, 131, 132, 133, 200]);
    }
}
