//! Keeping raids out of a room.
//!
//! A room notices when many people it does not know come at once, or say a lot at once. With its protection on it shows
//! them out or bans them for a while, and may keep people like them out for as long. With it off its owner is told, so that
//! they can turn it on.

mod detector;
pub mod packet;
pub mod records;
mod table;

use detector::{Detector, Sign};
pub use detector::{Summary, Trigger};

use crate::house::Settings;

const DAY: i64 = 86_400;
/// For how many seconds somebody can be banned.
const BANS: [i32; 10] = [
    300, 900, 1800, 3600, 10_800, 21_600, 43_200, 86_400, 259_200, 604_800,
];
/// For how many seconds people can be kept out.
const WATCHES: [i32; 5] = [300, 900, 1800, 3600, 10_800];

/// What is settled about it for the whole hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaidCare {
    /// Whether rooms look out for raids at all.
    pub is_on: bool,
    /// How many days old an account has to be for a room to know it.
    pub new_days: i32,
    /// After how many milliseconds without a sign of it a raid is over.
    pub quiet: i64,
}

impl Default for RaidCare {
    fn default() -> Self {
        Self {
            is_on: false,
            new_days: 7,
            quiet: 120_000,
        }
    }
}

impl RaidCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let quiet: i64 = settings.number("hotel.raid.protection.quiet_seconds", 120);
        Self {
            is_on: settings.flag("hotel.raid.protection.enabled", true),
            new_days: settings.number("hotel.raid.protection.new_account_days", 7),
            quiet: quiet.max(10).saturating_mul(1000),
        }
    }
}

/// How the owner of a room has it protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    /// Whether it is.
    pub is_on: bool,
    /// How soon it takes something for a raid, from 0 to 2.
    pub sensitivity: i32,
    /// Whether raiders are banned for a while, and not only shown out.
    pub bans: bool,
    /// For how many seconds.
    pub bans_for: i32,
    /// Whether people like them are kept out.
    pub keeps_out: bool,
    /// For how many seconds.
    pub keeps_out_for: i32,
    /// How soon it takes somebody for one of them, from 0 to 2.
    pub keeps_out_from: i32,
}

impl Default for Guard {
    fn default() -> Self {
        Self {
            is_on: false,
            sensitivity: 1,
            bans: false,
            bans_for: 3600,
            keeps_out: false,
            keeps_out_for: 900,
            keeps_out_from: 1,
        }
    }
}

/// How a room is protected as a client or the database says it, which may be anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wish {
    /// All that cannot be wrong.
    pub guard: Guard,
    /// What becomes of raiders: 0 to show them out, 1 to ban them.
    pub action: i32,
}

impl Wish {
    /// How it is to be protected, if that is one of the ways there are.
    #[must_use]
    pub fn granted(self) -> Option<Guard> {
        let guard = self.guard;
        let is_level = |level: i32| (0..=2).contains(&level);
        let is_one = is_level(guard.sensitivity)
            && is_level(guard.keeps_out_from)
            && (0..=1).contains(&self.action)
            && BANS.contains(&guard.bans_for)
            && WATCHES.contains(&guard.keeps_out_for);
        is_one.then_some(Guard {
            bans: self.action == 1,
            ..guard
        })
    }
}

/// Somebody at the door of a room, or in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visitor {
    /// Who.
    pub user: i32,
    /// Whether they have rights there, are a friend of its owner, or cannot be shown out.
    pub is_trusted: bool,
    /// How old their account is, in seconds.
    pub age: i64,
}

/// How far a room knows somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Suspicion {
    Trusted,
    Known,
    Unknown,
    New,
}

impl Visitor {
    fn suspicion(self, is_first: bool, care: &RaidCare) -> Suspicion {
        if self.is_trusted {
            return Suspicion::Trusted;
        }
        if self.age < DAY {
            return Suspicion::New;
        }
        if is_first || self.age < i64::from(care.new_days.max(1)).saturating_mul(DAY) {
            return Suspicion::Unknown;
        }
        Suspicion::Known
    }
}

impl Guard {
    /// Whether somebody like that is kept out during a raid.
    const fn stops(&self, suspicion: Suspicion) -> bool {
        match suspicion {
            Suspicion::Trusted => false,
            Suspicion::Known => self.keeps_out_from >= 2,
            Suspicion::Unknown => self.keeps_out_from >= 1,
            Suspicion::New => true,
        }
    }
}

/// What becomes of somebody at the door.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fate {
    /// They come in.
    #[default]
    Admitted,
    /// They are kept out for now.
    KeptOut,
    /// They are taken for a raider, and shown out or banned.
    ShownOut,
}

/// What comes of somebody who comes in or says something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Upshot {
    /// A raid that was over by then.
    pub ended: Option<Summary>,
    /// One that begins, and what it was noticed by.
    pub began: Option<Trigger>,
    /// What becomes of whoever is at the door.
    pub fate: Fate,
    /// Who else is shown out of the room.
    pub shown_out: Vec<i32>,
}

/// What a client is shown of the protection of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    /// How it is set.
    pub guard: Guard,
    /// Whether there is a raid.
    pub is_raided: bool,
    /// When the last one was, in seconds since 1970, or 0.
    pub last_raid: i32,
}

/// The watch over a room.
#[derive(Debug, Default)]
pub struct Watch {
    /// How it is protected.
    pub guard: Guard,
    last_raid: i32,
    detector: Detector,
    /// Whether the raid there is has been written down.
    is_noted: bool,
}

impl Watch {
    /// One over a room that is protected like this, and was last raided then.
    #[must_use]
    pub fn new(guard: Guard, last_raid: i32) -> Self {
        Self {
            guard,
            last_raid,
            ..Self::default()
        }
    }

    /// How things are, and the raid that was over by then.
    pub fn look(&mut self, now: i64, care: &RaidCare) -> (Look, Option<Summary>) {
        let ended = self.calm_down(now, care);
        (self.shown(now, care), ended)
    }

    /// The same without looking whether a raid is over.
    #[must_use]
    pub fn shown(&self, now: i64, care: &RaidCare) -> Look {
        Look {
            guard: self.guard,
            is_raided: self.detector.is_raided(now, care.quiet),
            last_raid: self.last_raid,
        }
    }

    fn calm_down(&mut self, now: i64, care: &RaidCare) -> Option<Summary> {
        let ended = self.detector.calm_down(now, care.quiet)?;
        std::mem::take(&mut self.is_noted).then_some(ended)
    }

    /// The room closes, and with it the raid there is.
    #[must_use]
    pub fn close(mut self, now: i64) -> Option<Summary> {
        let ended = self.detector.close(now);
        ended.filter(|_| self.is_noted)
    }

    /// Somebody is at the door, for the first time or not. `inside` knows who is in the room.
    pub fn enter(
        &mut self,
        (visitor, is_first): (Visitor, bool),
        inside: impl Fn(i32) -> Option<Visitor>,
        now: i64,
        care: &RaidCare,
    ) -> Upshot {
        let suspicion = visitor.suspicion(is_first, care);
        if suspicion == Suspicion::Trusted {
            return Upshot::default();
        }
        let ended = self.calm_down(now, care);
        let upshot = |fate| Upshot {
            ended,
            fate,
            ..Upshot::default()
        };
        let user = visitor.user;
        if self.detector.is_barred(user, now) {
            self.detector.count_kept_out();
            return upshot(Fate::KeptOut);
        }
        let is_raided = self.detector.is_raided(now, care.quiet);
        let guard = self.guard;
        if guard.is_on && guard.keeps_out && is_raided && guard.stops(suspicion) {
            self.bar(user, now);
            self.detector.count_kept_out();
            return upshot(Fate::KeptOut);
        }
        let takes_part = is_raided && self.detector.takes_part(user);
        if suspicion < Suspicion::Unknown && !takes_part {
            return upshot(Fate::Admitted);
        }
        let sign = self
            .detector
            .enter(user, guard.sensitivity, now, care.quiet);
        let mut upshot = upshot(Fate::Admitted);
        for user in self.answer(sign, user, now, &mut upshot) {
            if user == visitor.user {
                self.show_out(visitor, now, care);
                upshot.fate = Fate::ShownOut;
            } else if self.is_shown_out(inside(user), now, care) {
                upshot.shown_out.push(user);
            }
        }
        upshot
    }

    /// Somebody in the room says something. Nobody hears it if they are shown out for it.
    pub fn say(
        &mut self,
        speaker: Visitor,
        inside: impl Fn(i32) -> Option<Visitor>,
        now: i64,
        care: &RaidCare,
    ) -> Upshot {
        let mut upshot = Upshot {
            ended: self.calm_down(now, care),
            ..Upshot::default()
        };
        let user = speaker.user;
        let sign = self
            .detector
            .say(user, self.guard.sensitivity, now, care.quiet);
        if speaker.is_trusted {
            return upshot;
        }
        for user in self.answer(sign, user, now, &mut upshot) {
            if self.is_shown_out(inside(user), now, care) {
                upshot.shown_out.push(user);
            }
        }
        upshot
    }

    /// Notes what a sign means, and says who is to be shown out for it.
    fn answer(&mut self, sign: Sign, user: i32, now: i64, upshot: &mut Upshot) -> Vec<i32> {
        let all = match sign {
            Sign::Nothing => Vec::new(),
            Sign::Begins(trigger, all) => {
                self.last_raid = i32::try_from(now.div_euclid(1000)).unwrap_or(i32::MAX);
                self.is_noted = true;
                upshot.began = Some(trigger);
                all
            }
            Sign::GoesOn => vec![user],
        };
        if self.guard.is_on { all } else { Vec::new() }
    }

    /// Shows somebody in the room out, unless they are trusted.
    fn is_shown_out(&mut self, visitor: Option<Visitor>, now: i64, care: &RaidCare) -> bool {
        let Some(visitor) = visitor.filter(|visitor| !visitor.is_trusted) else {
            return false;
        };
        self.show_out(visitor, now, care);
        true
    }

    fn show_out(&mut self, visitor: Visitor, now: i64, care: &RaidCare) {
        self.detector.count_shown_out();
        if self.guard.keeps_out && self.guard.stops(visitor.suspicion(true, care)) {
            self.bar(visitor.user, now);
        }
    }

    fn bar(&mut self, user: i32, now: i64) {
        let lasts = i64::from(self.guard.keeps_out_for).saturating_mul(1000);
        self.detector.bar(user, now, now.saturating_add(lasts));
    }
}

/// What comes of saving how a room is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// It is protected like that.
    Done = 0,
    /// Rooms here do not look out for raids.
    Off = 1,
    /// They are not in that room.
    Elsewhere = 2,
    /// It is not theirs.
    NotTheirs = 3,
    /// There is no such protection.
    Invalid = 4,
    /// They have to say first that they mean it.
    Unconfirmed = 5,
    /// It could not be written down.
    Failed = 6,
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARE: RaidCare = RaidCare {
        is_on: true,
        new_days: 7,
        quiet: 120_000,
    };

    fn stranger(user: i32) -> Visitor {
        Visitor {
            user,
            is_trusted: false,
            age: 60,
        }
    }

    #[test]
    fn a_room_that_is_not_protected_only_notices() {
        let guard = Guard {
            sensitivity: 2,
            ..Guard::default()
        };
        let mut watch = Watch::new(guard, 0);
        let come = |watch: &mut Watch, user| {
            watch.enter(
                (stranger(user), true),
                |other| Some(stranger(other)),
                0,
                &CARE,
            )
        };
        for user in 1..6 {
            assert_eq!(come(&mut watch, user), Upshot::default());
        }
        let sixth = come(&mut watch, 6);
        assert_eq!(sixth.began, Some(Trigger::Entry));
        assert_eq!((sixth.fate, sixth.shown_out.len()), (Fate::Admitted, 0));
    }

    #[test]
    fn a_protected_room_shows_all_of_them_out() {
        let guard = Guard {
            is_on: true,
            sensitivity: 2,
            keeps_out: true,
            ..Guard::default()
        };
        let mut watch = Watch::new(guard, 0);
        let come = |watch: &mut Watch, user, now| {
            watch.enter(
                (stranger(user), true),
                |other| (other != 2).then(|| stranger(other)),
                now,
                &CARE,
            )
        };
        for user in 1..6 {
            come(&mut watch, user, 0);
        }
        let sixth = come(&mut watch, 6, 1);
        assert_eq!(
            (sixth.fate, sixth.shown_out),
            (Fate::ShownOut, vec![1, 3, 4, 5])
        );
        assert_eq!(come(&mut watch, 6, 2).fate, Fate::KeptOut);
        assert_eq!(come(&mut watch, 7, 2).fate, Fate::KeptOut);
        let ended = come(&mut watch, 8, 500_000).ended;
        let ended = ended.map(|ended| (ended.participants, ended.shown_out, ended.kept_out));
        assert_eq!(ended, Some((6, 5, 2)));
    }

    #[test]
    fn a_room_is_only_protected_in_ways_there_are() {
        let wish = |bans_for, action| Wish {
            guard: Guard {
                bans_for,
                ..Guard::default()
            },
            action,
        };
        assert!(wish(300, 1).granted().is_some_and(|guard| guard.bans));
        assert_eq!(wish(301, 1).granted(), None);
        assert_eq!(wish(300, 2).granted(), None);
    }
}
