//! Reward tracks: things to do that earn points, and prizes on the way for so many of them.
//!
//! A track is there for a while or for ever. Each of its tasks has levels, and each level earns points once. Whoever pays
//! for more of a track, where that is for sale, earns more with each level from then on, gets what is left of those
//! they have been at already, and can take the prizes that are kept for them. When a track is over its prizes can still be
//! taken for some days.
//!
//! Which there are is in `reward_tracks` and the tables with names like it, and how far people are in
//! `users_reward_tracks` and those like it.

pub mod edit;
pub mod packet;
pub(crate) mod table;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use polaris_game::Goal;
use sha2::{Digest as _, Sha256};

use crate::campaign::{Campaign, Window};
use crate::prize::Reward;
use crate::purse::{Booked, Booking, Currency, Name};

/// How long a name in the books may be.
const LONGEST_NAME: usize = 96;

/// One track.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Track {
    /// What it goes by.
    pub id: String,
    /// What clients draw it with.
    pub theme: String,
    /// The lower, the sooner it comes.
    pub order: i32,
    /// From when it is there, in seconds since 1970, or 0.
    pub starts_at: i64,
    /// From when it no longer is, or 0.
    pub ends_at: i64,
    /// The campaign it belongs to, if that has a row. See [`campaign`](crate::campaign).
    pub campaign: Option<Campaign>,
    /// Whether more of it is for sale.
    pub has_premium: bool,
    /// What that costs and what it does.
    pub premium: Premium,
    /// When it was made, in thousandths of a second since 1970, or 0 where nobody knows.
    pub made_at: i64,
    /// Whether it is there at all.
    pub is_on: bool,
    /// What there is to do.
    pub tasks: Vec<Task>,
    /// What there is to get.
    pub prizes: Vec<Prize>,
    /// What clients say of it, by the names of the words.
    pub texts: BTreeMap<String, String>,
}

/// What there is for those who pay for more of a track.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Premium {
    /// How many times the points they earn. It counts when it is more than one.
    pub boost: f64,
    /// How many points they get at once.
    pub at_once: i32,
    /// What it costs in diamonds.
    pub diamonds: i32,
    /// And in credits.
    pub credits: i32,
}

/// Something to do on a track.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Task {
    /// What it goes by on its track.
    pub id: String,
    /// What there is to do, as it is written down. Clients choose the picture by it.
    pub action: String,
    /// What that means, if anybody knows.
    pub goal: Option<Goal>,
    /// Something more about it, which nobody looks at.
    pub detail: String,
    /// Whether it is only for those who have paid.
    pub is_premium: bool,
    /// The lower, the sooner it comes.
    pub order: i32,
    /// Its levels, by how many times it takes to get to each.
    pub levels: Vec<Level>,
}

/// A level of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Level {
    /// How many times it takes.
    pub needed: i32,
    /// How many points it earns.
    pub points: i32,
    /// Whether only those who have paid earn them.
    pub is_premium: bool,
}

/// Something to get on a track.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prize {
    /// What it goes by on its track.
    pub id: String,
    /// How many points it takes.
    pub needed: i32,
    /// Which picture clients draw of it, unless what it is says that.
    pub picture: i32,
    /// What it is.
    pub reward: Reward,
    /// Whether it is only for those who have paid.
    pub is_premium: bool,
    /// The lower, the sooner it comes among those for as many points.
    pub order: i32,
}

/// The nearest whole number.
#[expect(
    clippy::cast_possible_truncation,
    reason = "nothing is behind the point any more, and what is too large is to be as large as can be"
)]
pub(crate) fn nearest(number: f64) -> i32 {
    (number + 0.5).floor() as i32
}

impl Task {
    /// Whether there is nothing left to do for somebody who has done it this many times.
    fn is_done(&self, times: i32) -> bool {
        self.levels.iter().all(|level| times >= level.needed)
    }
}

impl Track {
    /// This track with its time limited to that of its campaign. `None` while that is off.
    fn scheduled(self) -> Option<Self> {
        let Some(campaign) = self.campaign else {
            return Some(self);
        };
        let window = campaign.limit(Window {
            starts_at: self.starts_at,
            ends_at: self.ends_at,
        })?;
        Some(Self {
            starts_at: window.starts_at,
            ends_at: window.ends_at,
            ..self
        })
    }

    /// Puts its tasks, their levels and its prizes in their places.
    #[must_use]
    pub fn sorted(mut self) -> Self {
        for task in &mut self.tasks {
            task.levels.sort_by_key(|level| level.needed);
        }
        self.tasks
            .sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
        self.prizes.sort_by(|a, b| {
            let place = |prize: &Prize| (prize.needed, prize.order);
            place(a).cmp(&place(b)).then_with(|| a.id.cmp(&b.id))
        });
        self
    }

    /// Whether people can do something for it.
    #[must_use]
    pub const fn is_running(&self, now: i64) -> bool {
        self.has_started(now) && (self.ends_at <= 0 || now < self.ends_at)
    }

    const fn has_started(&self, now: i64) -> bool {
        self.starts_at <= 0 || self.starts_at <= now
    }

    /// Until when its prizes can be taken, or 0 when it does not end.
    const fn closes_at(&self, grace: i64) -> i64 {
        if self.ends_at <= 0 {
            0
        } else {
            self.ends_at.saturating_add(grace)
        }
    }

    /// Whether its prizes can be taken, which is for so many seconds after it is over as well.
    #[must_use]
    pub const fn is_open(&self, now: i64, grace: i64) -> bool {
        self.has_started(now) && (self.ends_at <= 0 || now < self.closes_at(grace))
    }

    fn boosted(&self, points: i32) -> i32 {
        if self.premium.boost > 1.0 {
            nearest(f64::from(points) * self.premium.boost)
        } else {
            points
        }
    }

    /// What it earns to have done a task this many times, when so many times were already paid for.
    fn points_for(&self, task: &Task, paid: i32, times: i32, has_paid: bool) -> i32 {
        let reached = |level: &&Level| paid < level.needed && times >= level.needed;
        let levels = task.levels.iter().filter(reached);
        let levels = levels.filter(|level| has_paid || !level.is_premium);
        let points = sum(levels);
        if has_paid {
            self.boosted(points)
        } else {
            points
        }
    }

    /// What somebody gets who pays for more of it: what there is at once, and what they have missed until now.
    #[must_use]
    pub fn makes_up_for(&self, journey: &Journey) -> i32 {
        let missed = self.tasks.iter().map(|task| {
            let times = journey.of(&task.id).most;
            let levels = task.levels.iter();
            let levels = levels.filter(|level| level.is_premium && times >= level.needed);
            self.boosted(sum(levels))
        });
        missed.fold(self.premium.at_once, i32::saturating_add)
    }

    /// What is taken from somebody who pays for more of it. Each is booked once, unless the track is taken away and made
    /// again.
    #[must_use]
    pub fn price(&self, user: i32) -> Vec<Booking> {
        let mut key = self.id.clone();
        if self.starts_at != 0 || self.ends_at != 0 {
            key = format!("{key}@{}-{}", self.starts_at, self.ends_at);
        }
        if self.made_at > 0 {
            key = format!("{key}#{}", self.made_at);
        }
        let parts = [
            (Currency::CREDITS, self.premium.credits, ":credits"),
            (Currency::DIAMONDS, self.premium.diamonds, ":diamonds"),
        ];
        let parts = parts.into_iter().filter(|(_, price, _)| *price > 0);
        let booking = |(currency, price, behind): (_, i32, _)| Booking {
            name: Name::Only(name(&format!("reward_track_premium:{user}:"), &key, behind)),
            note: self.id.clone(),
            ..Booking::grant(
                user,
                currency,
                price.saturating_neg(),
                "reward_track.premium",
            )
        };
        parts.map(booking).collect()
    }
}

fn sum<'a>(levels: impl Iterator<Item = &'a Level>) -> i32 {
    levels
        .map(|level| level.points)
        .fold(0, i32::saturating_add)
}

/// A name for the books. The middle of one that is too long for them is told by its mark.
fn name(before: &str, key: &str, behind: &str) -> String {
    let name = format!("{before}{key}{behind}");
    if name.encode_utf16().count() <= LONGEST_NAME {
        return name;
    }
    let mark = Sha256::digest(key);
    let mark = mark.iter().take(20).map(|byte| format!("{byte:02x}"));
    format!("{before}{}{behind}", mark.collect::<String>())
}

/// What a prize is in the books as that somebody takes at this second.
#[must_use]
pub fn name_of_prize(user: i32, track: &str, prize: &str, now: i64) -> String {
    let (before, behind) = (format!("reward_track:{user}:"), format!("@{now}"));
    name(&before, &format!("{track}:{prize}"), &behind)
}

/// How often somebody has done a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Times {
    /// How often it says they have.
    pub now: i32,
    /// The most it ever said. The levels up to there are paid for.
    pub most: i32,
}

/// How far somebody is on a track.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Journey {
    /// Their points.
    pub points: i32,
    /// Whether they have paid for more of it.
    pub has_paid: bool,
    /// How often they have done each task.
    pub times: BTreeMap<String, Times>,
    /// The prizes they have taken.
    pub taken: BTreeSet<String>,
}

impl Journey {
    /// How often they have done this task.
    #[must_use]
    pub fn of(&self, task: &str) -> Times {
        self.times.get(task).copied().unwrap_or_default()
    }

    /// Gives them points, or takes them. They never have less than none.
    pub fn add(&mut self, points: i32) {
        self.points = self.points.saturating_add(points).max(0);
    }

    /// Whether they are far enough for this one.
    #[must_use]
    pub const fn is_within_reach(&self, prize: &Prize) -> bool {
        (self.has_paid || !prize.is_premium) && self.points >= prize.needed
    }

    /// Has them have done a task so many times, be it more or less than they had, and gives them the points for each level
    /// they have never been at. Says how often they have done it, the most of that included, and how many points they have
    /// then, unless nothing is new.
    pub fn come_to(&mut self, track: &Track, task: &Task, now: i32) -> Option<(Times, i32)> {
        let before = self.of(&task.id);
        if before.now == now {
            return None;
        }
        let points = track.points_for(task, before.most, now, self.has_paid);
        let times = Times {
            now,
            most: before.most.max(now),
        };
        self.times.insert(task.id.clone(), times);
        self.add(points);
        Some((times, self.points))
    }

    /// Counts that they have done something once more. Says for each task that asks for it which it is, how often they have
    /// done it, and how many points they have then.
    pub fn stride(&mut self, track: &Track, goal: Goal) -> Vec<(String, Times, i32)> {
        let mut moved = Vec::new();
        let asked = track.tasks.iter().filter(|task| task.goal == Some(goal));
        for task in asked {
            let before = self.of(&task.id);
            if (task.is_premium && !self.has_paid) || task.is_done(before.now) {
                continue;
            }
            let now = before.now.saturating_add(1);
            let points = track.points_for(task, before.most, now, self.has_paid);
            let times = Times {
                now,
                most: before.most.max(now),
            };
            self.times.insert(task.id.clone(), times);
            self.add(points);
            moved.push((task.id.clone(), times, self.points));
        }
        moved
    }
}

/// How far somebody is on all tracks, by the names of those.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Journeys(pub BTreeMap<String, Journey>);

impl Journeys {
    /// How far they are on this one.
    #[must_use]
    pub fn on(&self, track: &str) -> Option<&Journey> {
        self.0.get(track)
    }

    /// The same, to be changed.
    pub fn on_mut(&mut self, track: &str) -> &mut Journey {
        self.0.entry(track.to_owned()).or_default()
    }
}

/// The tracks that are on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tracks(Vec<Arc<Track>>);

impl FromIterator<Track> for Tracks {
    /// Leaves out what is not on or belongs to a campaign that is not, and tasks nobody could do. When a track is there is
    /// limited by its campaign.
    fn from_iter<I: IntoIterator<Item = Track>>(tracks: I) -> Self {
        let tracks = tracks.into_iter().filter(|track| track.is_on);
        let tracks = tracks.filter_map(Track::scheduled);
        let mut tracks: Vec<Arc<Track>> = tracks
            .map(|mut track| {
                track.tasks.retain(|task| {
                    if task.goal.is_none() {
                        tracing::warn!(
                            track = track.id,
                            task = task.id,
                            "nobody can do this task of a track: its action is not known"
                        );
                    }
                    task.goal.is_some()
                });
                Arc::new(track.sorted())
            })
            .collect();
        tracks.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
        Self(tracks)
    }
}

impl Tracks {
    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The one that goes by this.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Arc<Track>> {
        self.0.iter().find(|track| track.id == id)
    }

    /// Those people can do something for.
    pub fn running(&self, now: i64) -> impl Iterator<Item = &Arc<Track>> {
        self.0.iter().filter(move |track| track.is_running(now))
    }

    /// Those with prizes that can be taken.
    pub fn open(&self, now: i64, grace: i64) -> impl Iterator<Item = &Arc<Track>> {
        self.0.iter().filter(move |track| track.is_open(now, grace))
    }
}

/// Why somebody does not get a prize, or that they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// They get it.
    Done,
    /// There is no such track.
    NoTrack,
    /// There is no such prize on it.
    NoPrize,
    /// They have too few points.
    TooFar,
    /// They have taken it already.
    Taken,
    /// It cannot be given.
    Failed,
    /// They have not paid for more.
    NotPaid,
}

impl Claim {
    const fn code(self) -> i32 {
        match self {
            Self::Done => 0,
            Self::NoTrack => 2,
            Self::NoPrize => 3,
            Self::TooFar => 5,
            Self::Taken => 6,
            Self::Failed => 7,
            Self::NotPaid => 8,
        }
    }
}

/// Why somebody does not get more of a track, or that they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upgrade {
    /// They get it.
    Done,
    /// There is no such track.
    NoTrack,
    /// There is no more of it.
    NotForSale,
    /// They have it already.
    Had,
    /// They have too few credits.
    NoCredits,
    /// They have too few diamonds.
    NoDiamonds,
    /// It does not work.
    Failed,
}

impl Upgrade {
    const fn code(self) -> i32 {
        match self {
            Self::Done => 0,
            Self::NoTrack => 2,
            Self::NotForSale => 4,
            Self::Had => 5,
            Self::NoCredits => 7,
            Self::NoDiamonds => 8,
            Self::Failed => 9,
        }
    }
}

/// What came of paying for more of a track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Paid {
    /// This much of each currency was taken, and that is what the books say.
    Done(Vec<(Currency, i32, Booked)>),
    /// They had it already.
    Had,
    /// They have too little.
    TooPoor,
}

#[cfg(test)]
mod tests {
    use polaris_game::Goal;

    use super::{Journey, Level, Premium, Task, Track, name_of_prize};
    use crate::purse::{Booking, Name};

    fn track() -> Track {
        let level = |needed, points, is_premium| Level {
            needed,
            points,
            is_premium,
        };
        Track {
            id: "summer".to_owned(),
            has_premium: true,
            premium: Premium {
                boost: 1.5,
                at_once: 25,
                diamonds: 3,
                credits: 0,
            },
            tasks: vec![Task {
                id: "talk".to_owned(),
                goal: Some(Goal::Talk),
                levels: vec![level(1, 5, false), level(2, 11, true), level(3, 7, false)],
                ..Task::default()
            }],
            is_on: true,
            ..Track::default()
        }
    }

    #[test]
    fn whoever_pays_gets_what_they_have_missed_and_more_from_then_on() {
        let track = track();
        let mut journey = Journey::default();
        for _ in 0..2 {
            journey.stride(&track, Goal::Talk);
        }
        assert_eq!(journey.points, 5);
        // Half as much more than eleven, and half a point is a whole one.
        assert_eq!(track.makes_up_for(&journey), 25 + 17);
        journey.has_paid = true;
        assert_eq!(journey.stride(&track, Goal::Talk).len(), 1);
        assert_eq!(journey.points, 5 + 11);
        assert_eq!(journey.stride(&track, Goal::Talk), []);
    }

    #[test]
    fn what_wired_sets_back_is_not_paid_for_again() {
        let track = track();
        let [task, ..] = &track.tasks[..] else {
            return;
        };
        let mut journey = Journey::default();
        let mut come_to = |now| journey.come_to(&track, task, now);
        let times = |now, most| super::Times { now, most };
        assert_eq!(come_to(1), Some((times(1, 1), 5)));
        assert_eq!(come_to(1), None);
        assert_eq!(come_to(0), Some((times(0, 1), 5)));
        // The second level is for those who pay, and it goes on beyond the last.
        assert_eq!(come_to(9), Some((times(9, 9), 12)));
        assert_eq!(come_to(3), Some((times(3, 9), 12)));
    }

    #[test]
    fn a_level_is_paid_for_once() {
        let track = track();
        let mut journey = Journey::default();
        journey.stride(&track, Goal::Talk);
        journey.times.entry("talk".to_owned()).or_default().now = 0;
        journey.stride(&track, Goal::Talk);
        assert_eq!((journey.points, journey.of("talk").now), (5, 1));
    }

    #[test]
    fn the_books_tell_one_track_from_another_of_the_same_name() {
        let named = |track: &Track| {
            let name = |booking: &Booking| match &booking.name {
                Name::Only(name) => name.clone(),
                Name::New(..) => String::new(),
            };
            track.price(7).iter().map(name).collect::<Vec<_>>()
        };
        let mut track = track();
        assert_eq!(named(&track), ["reward_track_premium:7:summer:diamonds"]);
        (track.ends_at, track.made_at, track.premium.credits) = (9, 4, 1);
        assert_eq!(
            named(&track),
            [
                "reward_track_premium:7:summer@0-9#4:credits",
                "reward_track_premium:7:summer@0-9#4:diamonds"
            ]
        );
        let long = name_of_prize(7, &"a".repeat(64), &"b".repeat(20), 5);
        assert_eq!(long.len(), "reward_track:7:".len() + 40 + 2);
    }

    #[test]
    fn prizes_can_be_taken_for_a_while_after_the_end() {
        let track = Track {
            starts_at: 10,
            ends_at: 20,
            ..track()
        };
        let is_running = [9, 10, 19, 20].map(|now| track.is_running(now));
        assert_eq!(is_running, [false, true, true, false]);
        let is_open = [9, 10, 24, 25].map(|now| track.is_open(now, 5));
        assert_eq!(is_open, [false, true, true, false]);
        assert!(!track.is_open(20, 0));
    }
}
