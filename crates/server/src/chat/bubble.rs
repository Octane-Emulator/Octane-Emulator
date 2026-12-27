//! Which speech bubbles there are, and who may wear them.
//!
//! The client draws a bubble by its number. It has some of its own, a hotel may sell others and list
//! them in its database, and those it has added to its client without listing them are let through
//! up to a number: only the client can know them.

use std::collections::HashMap;

use crate::account::Account;

/// The bubble of somebody who has not chosen one, or may not wear the one they have.
const PLAIN: i32 = 0;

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
}

/// Every bubble there is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bubbles {
    listed: HashMap<i32, Bubble>,
    banned: Vec<i32>,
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
