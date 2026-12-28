//! Guardians and what they judge.

use std::fmt::Debug;

use super::{Alarm, Effect, Effects, Guides, News, Refusal, Resolution, Who, seconds};
use crate::moderation::Line;

/// How many guardians judge a case.
const JUDGES: usize = 5;
/// How long the first round takes, in milliseconds.
const FIRST_ROUND: i64 = 120_000;
/// How long any other one does.
const NEXT_ROUND: i64 = 30_000;
/// How long until more guardians are looked for, in milliseconds.
const NEXT_SEARCH: i64 = 3000;
/// How long a case is remembered, in seconds.
const REMEMBERED: i64 = 15 * 60;

/// How a guardian stands to a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vote {
    /// There was no majority, so that others look at it.
    Forwarded,
    /// They are reading.
    Reading,
    /// There is nothing wrong.
    Fine,
    /// It is bad.
    Bad,
    /// It is very bad.
    Awful,
    /// They do not vote.
    None,
    /// They have not taken it yet.
    Called,
}

impl Vote {
    /// Its number among those of the others.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Forwarded => -1,
            Self::Reading => 0,
            Self::Fine => 1,
            Self::Bad => 2,
            Self::Awful => 3,
            Self::None => 4,
            Self::Called => 5,
        }
    }

    /// Its number as a verdict.
    #[must_use]
    pub const fn verdict(self) -> i32 {
        match self {
            Self::Fine => 0,
            Self::Bad => 1,
            Self::Awful => 2,
            _ => -1,
        }
    }

    /// The vote a client gives this number.
    #[must_use]
    pub const fn given(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Fine,
            1 => Self::Bad,
            2 => Self::Awful,
            _ => return None,
        })
    }

    const fn is_cast(self) -> bool {
        self.verdict() >= 0
    }

    const fn is_open(self) -> bool {
        matches!(self, Self::Called | Self::Reading)
    }
}

/// Whom somebody reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suspect<K> {
    /// Who.
    pub who: Who<K>,
    /// What they are called.
    pub name: String,
    /// How they look.
    pub figure: String,
    /// What the room is called they are in.
    pub room: String,
}

#[derive(Debug)]
struct Guardian<K> {
    key: K,
    vote: Vote,
    /// They have closed the window.
    is_gone: bool,
}

/// A report that guardians look at.
#[derive(Debug)]
pub struct Case<K> {
    number: u64,
    by: Who<K>,
    by_name: String,
    whom: Suspect<K>,
    /// When it was made, in milliseconds since 1970.
    made: i64,
    lines: Vec<Line>,
    votes: Vec<Guardian<K>>,
    round: u32,
    /// When the round ends.
    until: i64,
    resends: i32,
    is_decided: bool,
}

/// A report of somebody that is not decided yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// Whom it is about.
    pub name: String,
    /// How they look.
    pub figure: String,
    /// In which room.
    pub room: String,
    /// How many seconds ago.
    pub age: i32,
}

/// The guardians, and the cases there are.
#[derive(Debug)]
pub(super) struct Panel<K> {
    /// Those on duty, and what each is at.
    pub(super) guardians: Vec<(Who<K>, Option<u64>)>,
    cases: Vec<Case<K>>,
}

impl<K> Default for Panel<K> {
    fn default() -> Self {
        Self {
            guardians: Vec::new(),
            cases: Vec::new(),
        }
    }
}

impl<K: Copy + Eq> Panel<K> {
    pub(super) fn set_case(&mut self, who: Who<K>, case: Option<u64>) {
        let mut guardians = self.guardians.iter_mut();
        match guardians.find(|(guardian, _)| guardian.key == who.key) {
            Some((_, at)) => *at = case,
            None => self.guardians.push((who, case)),
        }
    }

    fn case_of(&self, key: K) -> Option<u64> {
        let mut guardians = self.guardians.iter();
        guardians.find(|(guardian, _)| guardian.key == key)?.1
    }

    fn case(&mut self, number: u64) -> Option<&mut Case<K>> {
        self.cases.iter_mut().find(|case| case.number == number)
    }

    pub(super) fn tidy(&mut self, now: i64) {
        self.cases.retain(|case| {
            !case.is_decided || seconds(now).saturating_sub(seconds(case.made)) <= REMEMBERED
        });
    }
}

impl<K: Copy + Eq> Case<K> {
    fn guardian(&mut self, key: K) -> Option<&mut Guardian<K>> {
        self.votes.iter_mut().find(|guardian| guardian.key == key)
    }

    fn cast(&self) -> usize {
        let votes = self.votes.iter();
        votes.filter(|guardian| guardian.vote.is_cast()).count()
    }

    fn others(&self, key: K) -> Vec<Vote> {
        let others = self.votes.iter().filter(|other| other.key != key);
        others.map(|other| other.vote).collect()
    }

    /// Tells those who have voted how the others stand.
    fn show_votes(&self, effects: &mut Effects<K>) {
        for guardian in &self.votes {
            if guardian.vote.is_cast() && !guardian.is_gone {
                let votes = News::Votes(self.others(guardian.key));
                effects.push(Effect::Tell(guardian.key, votes));
            }
        }
    }

    /// What most of them think. Without a majority it is for others to say.
    fn majority(&self) -> Vote {
        let times = |vote: Vote| {
            let votes = self.votes.iter();
            votes.filter(|guardian| guardian.vote == vote).count()
        };
        let all = [Vote::Fine, Vote::Bad, Vote::Awful].map(|vote| (vote, times(vote)));
        let most = all.iter().map(|(_, times)| *times).max().unwrap_or(0);
        let mut first = all.iter().filter(|(_, times)| *times == most);
        match (first.next(), first.next()) {
            (Some((vote, _)), None) => *vote,
            _ => Vote::Forwarded,
        }
    }

    fn show_verdict(&self, verdict: Vote, effects: &mut Effects<K>) {
        for guardian in &self.votes {
            let news = if guardian.vote.is_cast() && !guardian.is_gone {
                News::Verdict(verdict, guardian.vote, self.others(guardian.key))
            } else if guardian.vote.is_open() {
                News::Dismissed
            } else {
                continue;
            };
            effects.push(Effect::Tell(guardian.key, news));
        }
    }

    /// What was said, by numbers instead of names. Whoever it is about is number 0.
    fn read_out(&self) -> Vec<(i32, String)> {
        let mut people = vec![self.whom.who.user];
        let lines = self.lines.iter().map(|line| {
            let place = people.iter().position(|&user| user == line.user);
            let place = place.unwrap_or_else(|| {
                people.push(line.user);
                people.len().saturating_sub(1)
            });
            let place = i32::try_from(place).unwrap_or(i32::MAX);
            (place, line.text.clone())
        });
        lines.collect()
    }

    fn forward(&self) -> Effect<K> {
        Effect::Forward {
            by: (self.by.user, self.by_name.clone()),
            whom: (self.whom.who.user, self.whom.name.clone()),
        }
    }
}

impl<K: Copy + Eq + Debug> Guides<K> {
    /// Whether there is any guardian on duty.
    #[must_use]
    pub fn has_guardians(&self) -> bool {
        !self.panel.guardians.is_empty()
    }

    /// Whether guardians look at somebody now.
    #[must_use]
    pub fn is_on_trial(&self, key: K) -> bool {
        let mut cases = self.panel.cases.iter();
        cases.any(|case| !case.is_decided && case.whom.who.key == key)
    }

    /// What somebody has reported that is not decided, or else whether it is too soon for them to report again. `now` is
    /// milliseconds since 1970.
    ///
    /// # Errors
    ///
    /// [`TooSoon`] when they have to wait.
    pub fn reported_by(&self, key: K, now: i64) -> Result<Option<Pending>, TooSoon> {
        let own = || self.panel.cases.iter().filter(|case| case.by.key == key);
        let age = |case: &Case<K>| now.saturating_sub(case.made).div_euclid(1000);
        if let Some(case) = own().find(|case| !case.is_decided) {
            return Ok(Some(Pending {
                name: case.whom.name.clone(),
                figure: case.whom.figure.clone(),
                room: case.whom.room.clone(),
                age: i32::try_from(age(case).max(0)).unwrap_or(i32::MAX),
            }));
        }
        let last = own().max_by_key(|case| seconds(case.made));
        if last.is_some_and(|case| age(case) < i64::from(self.care.pause)) {
            return Err(TooSoon);
        }
        Ok(None)
    }

    /// Somebody reports somebody, with what was said in the room, the last line first.
    pub fn accuse(
        &mut self,
        by: (Who<K>, String),
        whom: Suspect<K>,
        mut lines: Vec<Line>,
        now: i64,
    ) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        lines.sort_by_key(|line| std::cmp::Reverse(line.at));
        let number = self.number();
        self.panel.cases.push(Case {
            number,
            by: by.0,
            by_name: by.1,
            whom,
            made: now,
            lines,
            votes: Vec::new(),
            round: 0,
            until: now,
            resends: 0,
            is_decided: false,
        });
        self.begin_round(number, FIRST_ROUND, now);
        self.find_guardians(number, now, &mut effects);
        effects
    }

    fn begin_round(&mut self, number: u64, takes: i64, now: i64) {
        let until = now.saturating_add(takes);
        if let Some(case) = self.panel.case(number) {
            case.round = case.round.saturating_add(1);
            case.until = until;
            let alarm = Alarm::Round(number, case.round);
            self.wake_at(until, alarm);
        }
    }

    /// Asks guardians who are free, until there are enough, and looks again later when there are not.
    pub(super) fn find_guardians(&mut self, number: u64, now: i64, effects: &mut Effects<K>) {
        let to_accept = self.care.to_accept;
        let Some(place) = self
            .panel
            .cases
            .iter()
            .position(|case| case.number == number && !case.is_decided)
        else {
            return;
        };
        let Some(case) = self.panel.cases.get_mut(place) else {
            return;
        };
        let mut count = case.cast();
        let mut called = Vec::new();
        for (guardian, at) in &mut self.panel.guardians {
            if count == JUDGES {
                break;
            }
            if guardian.key == case.by.key || guardian.key == case.whom.who.key {
                continue;
            }
            // Those who are busy count as well, as in the reference implementation.
            count = count.saturating_add(1);
            if at.is_some() || case.votes.iter().any(|other| other.key == guardian.key) {
                continue;
            }
            *at = Some(number);
            effects.push(Effect::Tell(guardian.key, News::Called(to_accept)));
            case.votes.push(Guardian {
                key: guardian.key,
                vote: Vote::Called,
                is_gone: false,
            });
            called.push(guardian.key);
        }
        let until = now.saturating_add(i64::from(to_accept).saturating_mul(1000));
        for guardian in called {
            self.wake_at(until, Alarm::Call(number, guardian));
        }
        if count < JUDGES {
            self.wake_at(now.saturating_add(NEXT_SEARCH), Alarm::Search(number));
        }
    }

    /// Somebody is no longer asked about a case. A vote they have given stays.
    fn dismiss(&mut self, number: u64, key: K, is_told: bool, effects: &mut Effects<K>) {
        let Some(case) = self.panel.case(number) else {
            return;
        };
        let Some(guardian) = case.guardian(key) else {
            return;
        };
        if guardian.vote.is_open() {
            guardian.vote = Vote::None;
        }
        guardian.is_gone = true;
        if is_told {
            effects.push(Effect::Tell(key, News::Dismissed));
        }
        case.show_votes(effects);
    }

    /// A guardian takes the case they are called for, or does not.
    pub fn answer_call(&mut self, who: Who<K>, accepts: bool, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        self.answer_case(who, accepts, now, &mut effects);
        effects
    }

    fn answer_case(&mut self, who: Who<K>, accepts: bool, now: i64, effects: &mut Effects<K>) {
        let Some(number) = self.panel.case_of(who.key) else {
            return;
        };
        if !accepts {
            self.dismiss(number, who.key, true, effects);
            self.find_guardians(number, now, effects);
            self.panel.set_case(who, None);
            return;
        }
        let Some(case) = self.panel.case(number) else {
            return;
        };
        let left = case.until.saturating_sub(now).saturating_add(999);
        let left = i32::try_from(seconds(left).max(0)).unwrap_or(i32::MAX);
        let news = News::Case(left, case.made, case.read_out());
        if let Some(guardian) = case.guardian(who.key)
            && guardian.vote == Vote::Called
        {
            guardian.vote = Vote::Reading;
            effects.push(Effect::Tell(who.key, news));
            case.show_votes(effects);
        }
    }

    pub(super) fn call_runs_out(
        &mut self,
        number: u64,
        key: K,
        now: i64,
        effects: &mut Effects<K>,
    ) {
        let case = self.panel.case(number);
        let vote = case.and_then(|case| case.guardian(key).map(|guardian| guardian.vote));
        let mut guardians = self.panel.guardians.iter();
        let who = guardians.find(|(guardian, _)| guardian.key == key);
        if vote == Some(Vote::Called)
            && let Some(&(who, _)) = who
        {
            // This may by now be another case, as in the reference implementation.
            self.answer_case(who, false, now, effects);
        }
    }

    /// A guardian has closed the window. They are free for the next case.
    pub fn close_case(&mut self, who: Who<K>) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        if let Some(number) = self.panel.case_of(who.key) {
            self.dismiss(number, who.key, false, &mut effects);
            self.panel.set_case(who, None);
        }
        effects
    }

    /// Somebody is no guardian any more.
    pub(super) fn leave_panel(&mut self, who: Who<K>, effects: &mut Effects<K>) {
        if let Some(number) = self.panel.case_of(who.key) {
            self.dismiss(number, who.key, true, effects);
        }
        let guardians = &mut self.panel.guardians;
        guardians.retain(|(guardian, _)| guardian.key != who.key);
    }

    /// A guardian votes. With enough votes it is decided.
    pub fn vote(&mut self, who: Who<K>, vote: Vote, now: i64) -> Vec<Effect<K>> {
        let mut effects = Vec::new();
        let enough = usize::try_from(self.care.votes).unwrap_or(0);
        let Some(number) = self.panel.case_of(who.key) else {
            return effects;
        };
        let Some(case) = self.panel.case(number).filter(|case| !case.is_decided) else {
            return effects;
        };
        let Some(guardian) = case.guardian(who.key) else {
            return effects;
        };
        if guardian.vote != Vote::Reading {
            return effects;
        }
        guardian.vote = vote;
        case.show_votes(&mut effects);
        effects.push(Effect::Counts(who, "GuideChatReviewer"));
        if case.cast() >= enough {
            self.decide(number, now, &mut effects);
        }
        effects
    }

    pub(super) fn round_ends(
        &mut self,
        number: u64,
        round: u32,
        now: i64,
        effects: &mut Effects<K>,
    ) {
        if self
            .panel
            .case(number)
            .is_some_and(|case| case.round == round)
        {
            self.decide(number, now, effects);
        }
    }

    /// Decides a case, or looks for more guardians, or leaves it to moderators.
    fn decide(&mut self, number: u64, now: i64, effects: &mut Effects<K>) {
        let as_size = |number: i32| usize::try_from(number).unwrap_or(0);
        let needed = as_size(self.care.votes);
        let most = as_size(self.care.most);
        let resends = self.care.resends;
        let Some(case) = self.panel.case(number).filter(|case| !case.is_decided) else {
            return;
        };
        let has_enough = case.cast() >= needed;
        if !has_enough && case.votes.len() < most && case.resends < resends {
            case.resends = case.resends.saturating_add(1);
            self.begin_round(number, NEXT_ROUND, now);
            self.find_guardians(number, now, effects);
            return;
        }
        let verdict = if has_enough {
            case.majority()
        } else {
            Vote::Forwarded
        };
        case.is_decided = true;
        case.show_verdict(verdict, effects);
        let news = match verdict {
            _ if !has_enough => News::Refused(Refusal::NoGuardians),
            Vote::Fine => News::Decided(Resolution::Misuse),
            Vote::Bad | Vote::Awful => News::Decided(Resolution::ActedOn),
            _ => News::Decided(Resolution::Forwarded),
        };
        if verdict == Vote::Forwarded {
            effects.push(case.forward());
        }
        effects.push(Effect::Tell(case.by.key, news));
        for (_, at) in &mut self.panel.guardians {
            if *at == Some(number) {
                *at = None;
            }
        }
    }
}

/// Somebody has reported somebody not long ago.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooSoon;
