//! Guides and those they help.

use std::fmt::Debug;

use super::{
    Alarm, Effect, Effects, FIRST_WAIT, Guides, News, Past, REMEMBERED, Refusal, Who, seconds,
};

/// How long somebody has to wait after saying something, in milliseconds.
const BETWEEN_LINES: i64 = 500;
/// How many lines are counted.
const MOST_LINES: i32 = 500;
/// How long a guide has to take somebody, in seconds.
const TO_ACCEPT: i32 = 60;
/// Somebody wants to be told how something is done, rather than shown around.
const INSTRUCTIONS: i32 = 1;

/// Somebody asks for help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// What kind: 0 and 2 are to be shown around, and anything else is to be told something.
    pub kind: i32,
    /// What they say.
    pub text: String,
}

/// Somebody who gets help, or waits for it, or has had it and has not said yet what they think of it.
#[derive(Debug)]
pub(super) struct Tour<K> {
    number: u64,
    newcomer: Who<K>,
    guide: Option<Who<K>>,
    kind: i32,
    text: String,
    declined: Vec<i32>,
    /// Goes up whenever somebody else is asked.
    offer: u32,
    has_begun: bool,
    since: i64,
    /// When it ended, in milliseconds.
    ended: Option<i64>,
    lines: i32,
    /// When each has last said something.
    said: Vec<(i32, i64)>,
}

impl<K: Copy + Eq> Tour<K> {
    fn is_with(&self, key: K) -> bool {
        self.newcomer.key == key || self.guide.is_some_and(|guide| guide.key == key)
    }

    /// The end of it. What counts for whom.
    fn end(&mut self, now: i64, effects: &mut Effects<K>) {
        if self.ended.is_some() {
            return;
        }
        self.ended = Some(now);
        if !self.has_begun {
            return;
        }
        if let Some(guide) = self.guide {
            effects.push(Effect::Counts(guide, "GuideEnrollmentLifetime"));
            effects.push(Effect::Counts(guide, "GuideRequestHandler"));
        }
        effects.push(Effect::Counts(self.newcomer, "GuideRequester"));
    }

    fn remembered(self, recommends: Option<bool>) -> Effect<K> {
        Effect::Remember(Past {
            guide: self.guide.map_or(0, |guide| guide.user),
            newcomer: self.newcomer.user,
            text: self.text,
            recommends,
            since: self.since,
            until: self.ended.map_or(0, seconds),
            messages: self.lines,
        })
    }
}

impl<K: Copy + Eq + Debug> Guides<K> {
    /// The session somebody is in, that is not over.
    pub(super) fn session_of(&self, key: K) -> Option<usize> {
        self.tours
            .iter()
            .position(|tour| tour.ended.is_none() && tour.is_with(key))
    }

    /// The session somebody is offered or gives.
    fn session_by(&self, guide: K) -> Option<usize> {
        self.tours.iter().position(|tour| {
            tour.ended.is_none() && tour.guide.is_some_and(|other| other.key == guide)
        })
    }

    fn tour(&self, number: u64) -> Option<usize> {
        self.tours.iter().position(|tour| tour.number == number)
    }

    fn take_out(&mut self, place: usize, recommends: Option<bool>, effects: &mut Effects<K>) {
        if place < self.tours.len() {
            effects.push(self.tours.remove(place).remembered(recommends));
        }
    }

    /// Whether somebody is being helped, or helps.
    #[must_use]
    pub fn is_occupied(&self, key: K) -> bool {
        self.session_of(key).is_some()
    }

    /// Somebody asks for help. `now` is milliseconds since 1970.
    pub fn ask_for_help(&mut self, who: Who<K>, request: Request, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        if self.is_occupied(who.key) {
            effects.push(Effect::Tell(who.key, News::Refused(Refusal::Busy)));
            return effects;
        }
        // What they have not said about the last time they never will.
        while let Some(old) = self
            .tours
            .iter()
            .position(|tour| tour.newcomer.key == who.key)
        {
            self.take_out(old, None, &mut effects);
        }
        let number = self.number();
        let place = self.tours.len();
        self.tours.push(Tour {
            number,
            newcomer: who,
            guide: None,
            kind: match request.kind {
                0 | 2 => request.kind,
                _ => INSTRUCTIONS,
            },
            text: request.text,
            declined: Vec::new(),
            offer: 0,
            has_begun: false,
            since: seconds(now),
            ended: None,
            lines: 0,
            said: Vec::new(),
        });
        self.find_guide(place, now, &mut effects);
        effects
    }

    /// How long it takes to get help, in seconds.
    fn usual_wait(&self) -> i32 {
        let times = i64::try_from(self.waits.len()).unwrap_or(i64::MAX);
        let all: i64 = self.waits.iter().map(|(asked, got)| got - asked).sum();
        i32::try_from(all.checked_div(times).unwrap_or(FIRST_WAIT)).unwrap_or(i32::MAX)
    }

    /// Offers somebody to the next guide who is free. Without one it is over.
    fn find_guide(&mut self, place: usize, now: i64, effects: &mut Effects<K>) {
        let Some(tour) = self.tours.get(place) else {
            return;
        };
        let newcomer = tour.newcomer;
        let is_free = |&&(guide, is_busy): &&(Who<K>, bool)| {
            !is_busy
                && guide.key != newcomer.key
                && guide.user != newcomer.user
                && (tour.kind != INSTRUCTIONS || !self.only_tours.contains(&guide.key))
                && self.session_of(guide.key).is_none()
                && !tour.declined.contains(&guide.user)
        };
        let guide = self.on_duty.iter().find(is_free).map(|(guide, _)| *guide);
        let wait = self.usual_wait();
        let Some(guide) = guide else {
            if let Some(tour) = self.tours.get_mut(place) {
                tour.end(now, effects);
            }
            self.take_out(place, None, effects);
            effects.push(Effect::Tell(newcomer.key, News::Refused(Refusal::NoGuides)));
            return;
        };
        let Some(tour) = self.tours.get_mut(place) else {
            return;
        };
        tour.offer = tour.offer.saturating_add(1);
        tour.guide = Some(guide);
        for (key, is_guide, wait) in [(guide.key, true, TO_ACCEPT), (newcomer.key, false, wait)] {
            effects.push(Effect::Tell(
                key,
                News::Offered {
                    is_guide,
                    kind: tour.kind,
                    text: tour.text.clone(),
                    wait,
                },
            ));
        }
        let alarm = Alarm::Offer(tour.number, guide.key, tour.offer);
        let until = i64::from(TO_ACCEPT).saturating_mul(1000);
        self.wake_at(now.saturating_add(until), alarm);
    }

    pub(super) fn offer_runs_out(
        &mut self,
        tour: u64,
        guide: K,
        offer: u32,
        now: i64,
        effects: &mut Effects<K>,
    ) {
        let Some(place) = self.tour(tour) else { return };
        let is_still = self.tours.get(place).is_some_and(|tour| {
            tour.offer == offer && tour.guide.is_some_and(|other| other.key == guide)
        });
        if is_still {
            self.decline(place, now, effects);
        }
    }

    /// The guide who is asked does not take somebody.
    fn decline(&mut self, place: usize, now: i64, effects: &mut Effects<K>) {
        let Some(tour) = self.tours.get_mut(place) else {
            return;
        };
        if tour.has_begun || tour.ended.is_some() {
            return;
        }
        let Some(guide) = tour.guide.take() else {
            return;
        };
        tour.declined.push(guide.user);
        effects.push(Effect::Tell(guide.key, News::Ended(true)));
        effects.push(Effect::Tell(guide.key, News::Detached));
        self.find_guide(place, now, effects);
    }

    /// A guide takes whoever they are offered, or does not.
    pub fn answer_newcomer(&mut self, who: Who<K>, accepts: bool, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        let Some(place) = self.session_by(who.key) else {
            return effects;
        };
        if !accepts {
            self.decline(place, now, &mut effects);
            return effects;
        }
        let Some(tour) = self.tours.get_mut(place).filter(|tour| !tour.has_begun) else {
            return effects;
        };
        tour.has_begun = true;
        tour.offer = tour.offer.saturating_add(1);
        let (newcomer, since) = (tour.newcomer, tour.since);
        self.set_guide(who, true);
        effects.push(Effect::Counts(newcomer, "GuideAdvertisementReader"));
        for key in [newcomer.key, who.key] {
            let guide = who;
            effects.push(Effect::Tell(key, News::Begun { newcomer, guide }));
        }
        self.waits.insert(since, seconds(now));
        effects
    }

    /// Lets go of a guide, who is free for the next.
    fn release(&mut self, guide: Who<K>, is_well: bool, effects: &mut Effects<K>) {
        if let Some((_, is_busy)) = self
            .on_duty
            .iter_mut()
            .find(|(other, _)| other.key == guide.key)
        {
            *is_busy = false;
        }
        effects.push(Effect::Tell(guide.key, News::Ended(is_well)));
        effects.push(Effect::Tell(guide.key, News::Detached));
        self.tell_duty(guide.key, true, effects);
    }

    fn end_session(&mut self, place: usize, is_well: bool, now: i64, effects: &mut Effects<K>) {
        let Some(tour) = self.tours.get_mut(place) else {
            return;
        };
        effects.push(Effect::Tell(tour.newcomer.key, News::Ended(is_well)));
        tour.end(now, effects);
        if let Some(guide) = tour.guide {
            self.release(guide, is_well, effects);
        }
    }

    /// A newcomer needs no help any more.
    pub fn cancel(&mut self, who: Who<K>, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        if let Some(place) = self.session_of(who.key)
            && self
                .tours
                .get(place)
                .is_some_and(|tour| tour.newcomer.key == who.key)
        {
            self.cancel_session(place, now, &mut effects);
        }
        effects
    }

    fn cancel_session(&mut self, place: usize, now: i64, effects: &mut Effects<K>) {
        let Some(tour) = self.tours.get_mut(place) else {
            return;
        };
        if tour.has_begun {
            self.end_session(place, true, now, effects);
            return;
        }
        let (newcomer, guide) = (tour.newcomer, tour.guide);
        tour.end(now, effects);
        self.take_out(place, None, effects);
        effects.push(Effect::Tell(newcomer.key, News::Detached));
        if let Some(guide) = guide {
            self.release(guide, true, effects);
        }
    }

    /// Either has had enough.
    pub fn close(&mut self, who: Who<K>, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        if let Some(place) = self.session_of(who.key)
            && self.tours.get(place).is_some_and(|tour| tour.has_begun)
        {
            self.end_session(place, true, now, &mut effects);
        }
        effects
    }

    /// Somebody leaves the hotel in the middle of it.
    pub(super) fn leave_session(&mut self, who: Who<K>, now: i64, effects: &mut Effects<K>) {
        let Some(place) = self.session_of(who.key) else {
            return;
        };
        let Some(tour) = self.tours.get(place) else {
            return;
        };
        if tour.has_begun {
            self.end_session(place, false, now, effects);
        } else if tour.newcomer.key == who.key {
            self.cancel_session(place, now, effects);
        } else {
            self.on_duty.retain(|(guide, _)| guide.key != who.key);
            self.decline(place, now, effects);
        }
    }

    /// A newcomer says whether they would recommend the guide they have had.
    pub fn recommend(&mut self, who: Who<K>, recommends: bool) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        let is_theirs = |tour: &Tour<K>| tour.newcomer.key == who.key;
        let Some(place) = self.tours.iter().position(is_theirs) else {
            return effects;
        };
        let Some(tour) = self.tours.get(place).filter(|tour| tour.ended.is_some()) else {
            return effects;
        };
        if let Some(guide) = tour.guide.filter(|_| recommends) {
            effects.push(Effect::Counts(guide, "GuideRecommendation"));
        }
        effects.push(Effect::Tell(who.key, News::Detached));
        effects.push(Effect::Counts(who, "GuideFeedbackGiver"));
        self.take_out(place, Some(recommends), &mut effects);
        effects
    }

    /// Whether somebody can say something to the other one now, which they then have.
    pub fn may_say(&mut self, who: Who<K>, now: i64) -> bool {
        let place = self.session_of(who.key);
        let Some(tour) = place.and_then(|place| self.tours.get_mut(place)) else {
            return false;
        };
        match tour.said.iter_mut().find(|(user, _)| *user == who.user) {
            Some((_, last)) if now.saturating_sub(*last) < BETWEEN_LINES => return false,
            Some((_, last)) => *last = now,
            None => tour.said.push((who.user, now)),
        }
        true
    }

    /// Somebody says something to the other one, and both hear it.
    pub fn say(&mut self, who: Who<K>, text: &str) -> Vec<Effect<K>> {
        let place = self.session_of(who.key);
        let Some(tour) = place.and_then(|place| self.tours.get_mut(place)) else {
            return Vec::new();
        };
        tour.lines = tour.lines.saturating_add(1).min(MOST_LINES);
        let both = tour.guide.into_iter().chain([tour.newcomer]);
        both.map(|one| Effect::Tell(one.key, News::Said(who.user, text.to_owned())))
            .collect()
    }

    /// Somebody types, or no longer does.
    #[must_use]
    pub fn types(&self, who: Who<K>, is_typing: bool) -> Vec<Effect<K>> {
        let other = self.other(who.key).into_iter();
        other
            .map(|other| Effect::Tell(other.key, News::Types(is_typing)))
            .collect()
    }

    /// Whom somebody is with.
    fn other(&self, key: K) -> Option<Who<K>> {
        let tour = self.tours.get(self.session_of(key)?)?;
        if tour.guide.is_some_and(|guide| guide.key == key) {
            return Some(tour.newcomer);
        }
        tour.guide
    }

    /// The newcomer a guide is helping, whom they may go to.
    #[must_use]
    pub fn newcomer_of(&self, guide: K) -> Option<Who<K>> {
        let tour = self.tours.get(self.session_by(guide)?)?;
        tour.has_begun.then_some(tour.newcomer)
    }

    /// Both of a session somebody is asked or gives help in, whether they have taken it or not: those a guide invites.
    #[must_use]
    pub fn both(&self, guide: K) -> Option<[Who<K>; 2]> {
        let tour = self.tours.get(self.session_by(guide)?)?;
        Some([tour.newcomer, tour.guide?])
    }

    /// Somebody reports the other one, which ends it. Whom, if there was anybody. They have not heard that it is over.
    pub fn report(&mut self, who: Who<K>, now: i64) -> (Option<Who<K>>, Vec<Effect<K>>) {
        let mut effects = Vec::new();
        let Some(other) = self.other(who.key) else {
            return (None, effects);
        };
        let place = self.session_of(who.key);
        if let Some(tour) = place.and_then(|place| self.tours.get_mut(place)) {
            tour.end(now, &mut effects);
            if let Some(guide) = tour.guide {
                self.set_guide(guide, false);
            }
        }
        (Some(other), effects)
    }

    pub(super) fn forget_sessions(&mut self, now: i64, effects: &mut Effects<K>) {
        let is_old = |tour: &Tour<K>| {
            let ended = tour.ended.map(seconds);
            ended.is_some_and(|ended| seconds(now).saturating_sub(ended) > seconds(REMEMBERED))
        };
        while let Some(place) = self.tours.iter().position(is_old) {
            self.take_out(place, None, effects);
        }
    }
}
