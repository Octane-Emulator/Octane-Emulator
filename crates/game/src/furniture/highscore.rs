//! Boards for the best scores: what is written on them, and which of it they show.
//!
//! Whatever a team has scored in a round is a [`Mark`] on every board in the room. A board shows those of its [`Span`], the
//! best by its [`Measure`] first. The marks go with the board wherever it goes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use jiff::tz::TimeZone;
use jiff::{Span as Time, Timestamp};
use polaris_protocol::{PacketWriter, WriteError};

use super::packet::length;

/// What says that a state is that of such a board.
const SCORES: i32 = 6;

/// How many lines a board has.
const SHOWN: usize = 50;

/// What somebody is called whom nobody knows.
const UNKNOWN: &str = "Unknown";

/// What a board goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// The best score of each team.
    PerTeam,
    /// How often each team has won.
    MostWins,
    /// Every score.
    Classic,
    /// The shortest time of each team.
    Fastest,
    /// The longest time of each team.
    Longest,
}

impl Measure {
    const fn named(name: &str) -> Option<Self> {
        Some(match name.as_bytes() {
            b"PERTEAM" => Self::PerTeam,
            b"MOSTWIN" => Self::MostWins,
            b"CLASSIC" => Self::Classic,
            b"FASTESTTIME" => Self::Fastest,
            b"LONGESTTIME" => Self::Longest,
            _ => return None,
        })
    }

    const fn number(self) -> i32 {
        match self {
            Self::PerTeam => 0,
            Self::MostWins => 1,
            Self::Classic => 2,
            Self::Fastest => 3,
            Self::Longest => 4,
        }
    }

    /// Whether what counts is how long a round was, and not what was scored in it.
    #[must_use]
    pub const fn is_of_time(self) -> bool {
        matches!(self, Self::Fastest | Self::Longest)
    }
}

/// For how long something counts on a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// For ever.
    Always,
    /// Until midnight.
    Day,
    /// Until the end of Saturday.
    Week,
    /// Until the end of the month.
    Month,
}

impl Span {
    const fn number(self) -> i32 {
        match self {
            Self::Always => 0,
            Self::Day => 1,
            Self::Week => 2,
            Self::Month => 3,
        }
    }

    /// From when until when something counts that is scored now, in seconds since 1970. `None` when it does for ever.
    #[must_use]
    pub fn around(self, now: i64, zone: &TimeZone) -> Option<Range<i64>> {
        let today = Timestamp::from_second(now).ok()?;
        let today = today.to_zoned_datetime(zone.clone()).date();
        let (first, lasts) = match self {
            Self::Always => return None,
            Self::Day => (today, Time::new().days(1)),
            Self::Week => {
                let since = today.weekday().to_sunday_zero_offset();
                let first = today.checked_sub(Time::new().days(since)).ok()?;
                (first, Time::new().weeks(1))
            }
            Self::Month => (today.first_of_month(), Time::new().months(1)),
        };
        let midnight = |date: jiff::civil::Date| {
            let midnight = date.to_zoned_datetime(zone.clone()).ok()?;
            Some(midnight.timestamp().as_second())
        };
        Some(midnight(first)?..midnight(first.checked_add(lasts).ok()?)?)
    }
}

/// What sort of board something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    /// What it goes by.
    pub measure: Measure,
    /// For how long something counts on it.
    pub span: Span,
}

impl Sort {
    /// The sort of the board of a name, such as `highscore_perteam*2`. One of whose name nothing can be made shows every
    /// score there ever was.
    #[must_use]
    pub fn named(name: &str) -> Self {
        let plain = Self {
            measure: Measure::Classic,
            span: Span::Always,
        };
        let number = name.split('*').nth(1).and_then(|n| n.parse::<i32>().ok());
        let measure = name.split('_').nth(1).map(str::to_uppercase);
        let measure = measure.and_then(|name| Measure::named(name.split('*').next()?));
        let (Some(number), Some(measure)) = (number, measure) else {
            return plain;
        };
        let span = match number {
            2 => Span::Day,
            3 => Span::Week,
            4 => Span::Month,
            _ => Span::Always,
        };
        Self { measure, span }
    }
}

/// What a team has scored in a round, or what wired has given it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Mark {
    /// The users who were in the team.
    pub users: Vec<i32>,
    /// What they have scored, or how many seconds the round was long.
    pub score: i32,
    /// Whether they have won.
    pub has_won: bool,
    /// When it was, in seconds since 1970.
    pub at: i32,
}

impl Mark {
    /// The team, whoever of it is named first or twice.
    fn team(&self) -> Vec<i32> {
        team(&self.users)
    }

    fn is_of(&self, users: &[i32]) -> bool {
        self.users == users || (self.users.len().max(users.len()) > 1 && self.team() == team(users))
    }
}

/// Some users in the order of their numbers, and each of them once.
fn team(users: &[i32]) -> Vec<i32> {
    let mut team = users.to_vec();
    team.sort_unstable();
    team.dedup();
    team
}

/// What is written on a board, and what those are called who are on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Marks {
    /// In the order they were written.
    pub all: Vec<Mark>,
    /// The names of those users, by their numbers. Who is not among them is unknown.
    pub names: BTreeMap<i32, Arc<str>>,
}

/// How the marks on a board have changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marking {
    /// There is one more.
    Added(Mark),
    /// The one of these users with this score is another now.
    Raised {
        /// The users, in the order they were written down.
        users: Vec<i32>,
        /// What they had scored.
        from: i32,
        /// What it is now.
        to: Mark,
    },
    /// These are not there any more, in the order they were written.
    Dropped(Vec<Mark>),
    /// Nothing is.
    Wiped,
}

/// A line on a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The score, how many wins there are, or how many seconds.
    pub value: i32,
    /// Who are in the team, by the alphabet.
    pub names: Vec<Arc<str>>,
}

/// What is on a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighScores {
    /// What sort of board it is.
    pub sort: Sort,
    marks: Marks,
    /// What it shows since it was last [drawn](Self::draw).
    lines: Vec<Line>,
}

impl HighScores {
    /// A board of some sort with these marks on it, of which it does not show any yet.
    #[must_use]
    pub const fn new(sort: Sort, marks: Marks) -> Self {
        Self {
            sort,
            marks,
            lines: Vec::new(),
        }
    }

    /// What is written on it.
    #[must_use]
    pub fn marks(&self) -> &[Mark] {
        &self.marks.all
    }

    /// What it shows.
    #[must_use]
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The best score of any team that somebody was in, however long ago that was, and nothing at least.
    #[must_use]
    pub fn best_of(&self, user: i32) -> i32 {
        let theirs = self.marks.all.iter();
        let theirs = theirs.filter(|mark| mark.users.contains(&user));
        theirs.map(|mark| mark.score).max().unwrap_or(0).max(0)
    }

    /// What some people are called who are about to be on it.
    pub fn name(&mut self, people: &[(i32, Arc<str>)]) {
        self.marks.names.extend(people.iter().cloned());
    }

    /// Writes down one more.
    pub fn add(&mut self, mark: Mark) -> Marking {
        self.marks.all.push(mark.clone());
        Marking::Added(mark)
    }

    /// Gives a team points. They are added to the first score it has, whenever and however it came by that.
    pub fn raise(&mut self, users: Vec<i32>, points: i32, at: i32) -> Marking {
        let mark = Mark {
            users,
            score: points,
            has_won: true,
            at,
        };
        let mut all = self.marks.all.iter_mut();
        let Some(theirs) = all.find(|other| other.is_of(&mark.users)) else {
            return self.add(mark);
        };
        let from = theirs.score;
        *theirs = Mark {
            users: theirs.users.clone(),
            score: from.saturating_add(points),
            ..mark
        };
        Marking::Raised {
            users: theirs.users.clone(),
            from,
            to: theirs.clone(),
        }
    }

    /// Wipes it.
    pub fn wipe(&mut self) -> Marking {
        self.marks.all.clear();
        Marking::Wiped
    }

    /// Has it show what counts now. Whatever will never be shown or asked for again is dropped, and it says so if there
    /// was any.
    pub fn draw(&mut self, now: i64, zone: &TimeZone) -> Option<Marking> {
        let span = self.sort.span.around(now, zone);
        let counts = |mark: &Mark| counts_in(span.as_ref(), mark);
        let dropped = dropped(&self.marks.all, self.sort, counts);
        let marking = (!dropped.is_empty()).then(|| {
            let marks = std::mem::take(&mut self.marks.all).into_iter().enumerate();
            let (gone, left): (Vec<_>, Vec<_>) =
                marks.partition(|(place, _)| dropped.binary_search(place).is_ok());
            let marks = |of: Vec<(usize, Mark)>| of.into_iter().map(|(_, mark)| mark).collect();
            self.marks.all = marks(left);
            Marking::Dropped(marks(gone))
        });
        self.show(now, zone);
        marking
    }

    /// Has it show what counts now, and nothing else.
    pub fn show(&mut self, now: i64, zone: &TimeZone) {
        let span = self.sort.span.around(now, zone);
        let counts = |mark: &Mark| counts_in(span.as_ref(), mark);
        let only_wins = self.sort.measure == Measure::MostWins;
        let shown = self.marks.all.iter().filter(|&mark| counts(mark));
        let shown: Vec<&Mark> = shown.filter(|mark| !only_wins || mark.has_won).collect();
        self.lines = lines(&shown, self.sort.measure, &self.marks.names);
    }

    /// Has it show nothing until it is [drawn](Self::draw) again.
    pub fn go_blank(&mut self) {
        self.lines.clear();
    }

    /// Writes how clients see it in some state, of which `1` has it show anything.
    pub(super) fn write(
        &self,
        packet: &mut PacketWriter,
        state: &str,
        limited: i32,
    ) -> Result<(), WriteError> {
        packet.write_i32(SCORES | limited);
        packet.write_string(state)?;
        packet.write_i32(self.sort.measure.number());
        packet.write_i32(self.sort.span.number());
        packet.write_i32(length(self.lines.len()));
        for line in &self.lines {
            packet.write_i32(line.value);
            packet.write_i32(length(line.names.len()));
            for name in &line.names {
                packet.write_string(name)?;
            }
        }
        Ok(())
    }
}

/// Whether something was in some span of time, which everything was if there is none.
fn counts_in(span: Option<&Range<i64>>, mark: &Mark) -> bool {
    span.is_none_or(|span| span.contains(&i64::from(mark.at)))
}

/// Marks by the teams they are of, those first that come first.
fn by_team<'a>(marks: &[&'a Mark]) -> Vec<Vec<&'a Mark>> {
    let mut places: HashMap<Vec<i32>, usize> = HashMap::new();
    let mut teams: Vec<Vec<&Mark>> = Vec::new();
    for mark in marks {
        let place = *places.entry(mark.team()).or_insert(teams.len());
        if let Some(theirs) = teams.get_mut(place) {
            theirs.push(mark);
        } else {
            teams.push(vec![mark]);
        }
    }
    teams
}

/// The first of those with the highest score, and of those with the lowest.
fn extremes<'a>(marks: &[&'a Mark]) -> Option<(&'a Mark, &'a Mark)> {
    let (first, others) = marks.split_first()?;
    Some(others.iter().fold((first, first), |(best, worst), mark| {
        (
            if mark.score > best.score { mark } else { best },
            if mark.score < worst.score {
                mark
            } else {
                worst
            },
        )
    }))
}

/// The places of the marks that a board does not have to keep, in order. It keeps those that count now, and of all others the
/// best and the worst of each team, which is enough for whoever asks for the best there was. One that shows all there ever
/// was has to keep it.
fn dropped(marks: &[Mark], sort: Sort, counts: impl Fn(&Mark) -> bool) -> Vec<usize> {
    let is_for_ever = sort.span == Span::Always;
    if is_for_ever && matches!(sort.measure, Measure::Classic | Measure::MostWins) {
        return Vec::new();
    }
    let is_past = |mark: &Mark| is_for_ever || !counts(mark);
    let past: Vec<&Mark> = marks.iter().filter(|&mark| is_past(mark)).collect();
    let teams = by_team(&past);
    let extremes = teams.iter().filter_map(|team| extremes(team));
    let stay = extremes.flat_map(|(best, worst)| [best, worst].map(std::ptr::from_ref));
    let stay: HashSet<*const Mark> = stay.collect();
    let marks = marks.iter().enumerate();
    let gone =
        marks.filter(|(_, mark)| is_past(mark) && !stay.contains(&std::ptr::from_ref(*mark)));
    gone.map(|(place, _)| place).collect()
}

/// The first lines for some marks. Of those with the same value the first stays first.
fn lines(marks: &[&Mark], measure: Measure, names: &BTreeMap<i32, Arc<str>>) -> Vec<Line> {
    let mut values: Vec<(i32, &Mark)> = match measure {
        Measure::Classic => marks.iter().map(|&mark| (mark.score, mark)).collect(),
        _ => by_team(marks)
            .iter()
            .filter_map(|team| {
                let &first = team.first()?;
                let (best, worst) = extremes(team)?;
                Some(match measure {
                    Measure::MostWins => (length(team.len()), first),
                    Measure::Fastest => (worst.score, worst),
                    _ => (best.score, best),
                })
            })
            .collect(),
    };
    if measure == Measure::Fastest {
        values.sort_by_key(|&(value, _)| value);
    } else {
        values.sort_by_key(|&(value, _)| std::cmp::Reverse(value));
    }
    let called = |user: &i32| names.get(user).cloned().unwrap_or_else(|| UNKNOWN.into());
    let lines = values.into_iter().take(SHOWN).map(|(value, mark)| {
        let mut names: Vec<Arc<str>> = mark.users.iter().map(called).collect();
        names.sort_by(|one, other| one.encode_utf16().cmp(other.encode_utf16()));
        Line { value, names }
    });
    lines.collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use jiff::tz::TimeZone;

    use super::{HighScores, Mark, Marking, Marks, Measure, Sort, Span};

    /// Wednesday, the 14th of January 2026, ten in the morning.
    const NOW: i64 = 1_768_384_800;
    const DAY: i64 = 86_400;

    fn mark(users: &[i32], score: i32, at: i64) -> Mark {
        Mark {
            users: users.to_vec(),
            score,
            has_won: true,
            at: i32::try_from(at).unwrap(),
        }
    }

    fn board(name: &str, all: Vec<Mark>) -> HighScores {
        let called = |number: i32| (number, format!("user {number}").into());
        let names = (1..=3).map(called).collect();
        HighScores::new(Sort::named(name), Marks { all, names })
    }

    fn shown(board: &mut HighScores) -> Vec<(i32, String)> {
        board.draw(NOW, &TimeZone::UTC);
        let lines = board.lines().iter();
        lines
            .map(|line| (line.value, line.names.join("+")))
            .collect()
    }

    #[test]
    fn the_name_of_a_board_says_what_it_shows() {
        let sort = |name| {
            let sort = Sort::named(name);
            (sort.measure, sort.span)
        };
        assert_eq!(sort("highscore_perteam*2"), (Measure::PerTeam, Span::Day));
        assert_eq!(sort("highscore_MostWin*3"), (Measure::MostWins, Span::Week));
        assert_eq!(
            sort("highscore_fastesttime*4"),
            (Measure::Fastest, Span::Month)
        );
        assert_eq!(
            sort("highscore_mostwin*9"),
            (Measure::MostWins, Span::Always)
        );
        for plain in ["highscore_mostwin", "highscore_best*2", "highscore*2", ""] {
            assert_eq!(sort(plain), (Measure::Classic, Span::Always), "{plain}");
        }
    }

    #[test]
    fn a_span_is_from_midnight_to_midnight_where_the_hotel_is() {
        let midnight = NOW - 10 * 3_600;
        let around = |span: Span| span.around(NOW, &TimeZone::UTC);
        assert_eq!(around(Span::Always), None);
        assert_eq!(around(Span::Day), Some(midnight..midnight + DAY));
        let sunday = midnight - 3 * DAY;
        assert_eq!(around(Span::Week), Some(sunday..sunday + 7 * DAY));
        let first = midnight - 13 * DAY;
        assert_eq!(around(Span::Month), Some(first..first + 31 * DAY));

        // On the last Sunday of March there is an hour less.
        let rome = TimeZone::get("Europe/Rome").unwrap();
        let spring = Span::Day.around(1_774_774_800, &rome).unwrap();
        assert_eq!(spring.end - spring.start, DAY - 3_600);
    }

    #[test]
    fn a_team_is_the_same_whoever_is_named_first() {
        let marks = vec![
            mark(&[1, 2], 5, NOW),
            mark(&[3], 7, NOW),
            mark(&[2, 1], 9, NOW),
            mark(&[8], 7, NOW),
        ];
        let line = |value, names: &str| (value, names.to_owned());
        let both = "user 1+user 2";
        assert_eq!(
            shown(&mut board("highscore_perteam*1", marks.clone())),
            [line(9, both), line(7, "user 3"), line(7, "Unknown")]
        );
        assert_eq!(
            shown(&mut board("highscore_mostwin*1", marks.clone())),
            [line(2, both), line(1, "user 3"), line(1, "Unknown")]
        );
        assert_eq!(
            shown(&mut board("highscore_fastesttime*1", marks.clone())),
            [line(5, both), line(7, "user 3"), line(7, "Unknown")]
        );
        let classic = [
            line(9, both),
            line(7, "user 3"),
            line(7, "Unknown"),
            line(5, both),
        ];
        assert_eq!(shown(&mut board("highscore_classic*1", marks)), classic);
    }

    #[test]
    fn a_board_forgets_what_nobody_will_ask_for() {
        let past = NOW - 40 * DAY;
        let marks = vec![
            mark(&[1], 3, past),
            mark(&[1], 9, past),
            mark(&[1], 5, past),
            mark(&[1], 1, past),
            mark(&[1], 2, NOW),
            mark(&[1], 2, NOW),
        ];
        let mut daily = board("highscore_classic*2", marks);
        let dropped = daily.draw(NOW, &TimeZone::UTC);
        let gone = Marking::Dropped(vec![mark(&[1], 3, past), mark(&[1], 5, past)]);
        assert_eq!(dropped, Some(gone));
        let scores: Vec<i32> = daily.marks().iter().map(|mark| mark.score).collect();
        assert_eq!(scores, [9, 1, 2, 2], "the best and the worst are left");
        assert_eq!(daily.lines().len(), 2);
        assert_eq!(daily.best_of(1), 9, "though it does not show it");
        assert_eq!(daily.best_of(2), 0);
        assert_eq!(daily.draw(NOW, &TimeZone::UTC), None);
    }

    #[test]
    fn points_are_added_to_what_a_team_has() {
        let mut board = board("highscore_classic*1", vec![mark(&[2, 1], 5, NOW - DAY)]);
        let raised = board.raise(vec![1, 2], 10, i32::try_from(NOW).unwrap());
        let to = mark(&[2, 1], 15, NOW);
        let expected = Marking::Raised {
            users: vec![2, 1],
            from: 5,
            to: to.clone(),
        };
        assert_eq!(raised, expected);
        assert_eq!(board.marks(), [to]);
        let another = mark(&[1], 10, NOW);
        let added = board.raise(vec![1], 10, another.at);
        assert_eq!(added, Marking::Added(another));
        assert_eq!(board.wipe(), Marking::Wiped);
        assert_eq!(board.marks(), []);
    }
}
