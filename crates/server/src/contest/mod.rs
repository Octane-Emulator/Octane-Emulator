//! Competitions between rooms.
//!
//! For a while people enter a room of theirs, and after that everybody else votes for the ones they visit. There is one
//! competition at a time. What it asks of a room and when it runs is in the database.

pub mod packet;
pub mod records;
mod table;

use std::collections::HashSet;

use records::ContestRecords;

use crate::store::StoreError;

/// How many rooms there are on a page.
const ON_A_PAGE: i32 = 20;
const SECONDS_IN_A_DAY: i64 = 86_400;

/// A competition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contest {
    /// Its number.
    pub id: i32,
    /// What clients know it by.
    pub code: String,
    /// The furniture there has to be in a room.
    pub needs: Vec<String>,
    /// For how many rooms somebody can vote in a day.
    pub votes: i32,
    /// From when until when rooms are entered, in seconds since 1970.
    pub entering: (i64, i64),
    /// From when until when people vote.
    pub voting: (i64, i64),
    /// Rooms made until this moment cannot be entered, unless it is 0.
    pub made_after: i64,
}

fn is_within((from, to): (i64, i64), now: i64) -> bool {
    from <= now && now < to
}

/// What counts of a room.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidate {
    /// Whose it is.
    pub owner: i32,
    /// Whether anybody can go in.
    pub is_open: bool,
    /// When it was made, in seconds since 1970, or 0 when nobody knows.
    pub made: i64,
    /// What the furniture in it is called, in small letters.
    pub furniture: HashSet<String>,
}

/// How things stand with a room somebody may enter, by the numbers clients know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// It has been entered.
    Entered,
    /// It can be, and this furniture was asked for.
    Ready(Vec<String>),
    /// Whether they are sure.
    Confirm,
    /// Of the furniture that is asked for, some is not there.
    Lacking(Vec<String>, Vec<String>),
    /// Not everybody can go in.
    Closed,
    /// It cannot be entered.
    Unfit,
    /// They are to accept the rules first.
    Rules,
}

/// Something somebody asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// A page of the rooms in the competition of this number, or of the one there is.
    List {
        /// Which, or 0.
        contest: i32,
        /// Which page, from 0.
        page: i32,
    },
    /// To go to this room if it is in it, or to the one that this user has entered.
    GoTo(String, i32),
    /// To go to a room of theirs that can be entered.
    GoToOwn,
    /// To go to any room in it.
    GoToAny(String),
    /// Which room they have entered.
    IsIn(String),
    /// What there is to say of the room they are in.
    Look,
    /// To enter the room they are in; how far they have got with that.
    Enter(String, i32),
    /// To vote for it.
    Vote(String),
}

impl Question {
    /// The competition it is about, if it says so.
    fn contest(&self) -> &str {
        match self {
            Self::GoTo(code, _)
            | Self::GoToAny(code)
            | Self::IsIn(code)
            | Self::Enter(code, _)
            | Self::Vote(code) => code,
            Self::List { .. } | Self::GoToOwn | Self::Look => "",
        }
    }
}

/// What they hear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Nothing.
    Silence,
    /// Some rooms, and which page of how many it is.
    Rooms {
        /// The competition.
        contest: Contest,
        /// The rooms.
        rooms: Vec<i32>,
        /// Which page, from 0.
        page: i32,
        /// How many there are.
        pages: i32,
    },
    /// They are taken to this room.
    Go(i32),
    /// They have no room, and are to make one.
    MakeRoom,
    /// The room they have entered, if they have.
    IsIn(Option<i32>),
    /// How things stand with their room.
    Standing(Contest, Standing),
    /// How often they can still vote, and whether they have voted for this room.
    Voting(Contest, i32, bool),
}

/// Whoever asks: who, in which room, and when, in seconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asker {
    /// Who.
    pub user: i32,
    /// The room they are in.
    pub room: Option<i32>,
    /// When.
    pub now: i64,
}

/// Answers a question.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn answer<R: ContestRecords + ?Sized>(
    records: &R,
    asker: Asker,
    question: &Question,
) -> Result<Answer, StoreError> {
    let Asker { user, room, now } = asker;
    let contest = records.contest(now)?.filter(|contest| {
        let code = question.contest();
        let is_on = is_within(contest.entering, now) || is_within(contest.voting, now);
        is_on && (code.is_empty() || contest.code == code)
    });
    let Some(contest) = contest else {
        return Ok(match question {
            Question::IsIn(_) => Answer::IsIn(None),
            _ => Answer::Silence,
        });
    };
    let gone_to = |room: Option<i32>| room.map_or(Answer::Silence, Answer::Go);
    Ok(match question {
        Question::List {
            contest: wanted, ..
        } if *wanted > 0 && *wanted != contest.id => Answer::Silence,
        Question::List { page, .. } => {
            let page = (*page).max(0);
            let rooms = records.entered_rooms(contest.id, page, ON_A_PAGE)?;
            let all = records.count_entries(contest.id)?;
            let pages = all.saturating_add(ON_A_PAGE - 1).div_euclid(ON_A_PAGE);
            Answer::Rooms {
                contest,
                rooms,
                page,
                pages: pages.max(1),
            }
        }
        Question::GoTo(_, room) if *room <= 0 => Answer::Silence,
        Question::GoTo(_, room) => {
            if records.entry(contest.id, *room)?.is_some() {
                Answer::Go(*room)
            } else {
                gone_to(records.room_entered(contest.id, *room)?)
            }
        }
        Question::GoToAny(_) => gone_to(records.any_entered(contest.id, room.unwrap_or(0))?),
        Question::GoToOwn => {
            let rooms = records.own_rooms(user)?;
            let Some(&last) = rooms.first() else {
                return Ok(Answer::MakeRoom);
            };
            for room in rooms {
                let standing = standing(records, &contest, user, room)?;
                if matches!(standing, Some(Standing::Ready(_))) {
                    return Ok(Answer::Go(room));
                }
            }
            Answer::Go(last)
        }
        Question::IsIn(_) => Answer::IsIn(records.room_entered(contest.id, user)?),
        Question::Look => look(records, contest, asker)?,
        Question::Enter(_, step) => enter(records, contest, asker, *step)?,
        Question::Vote(_) => vote(records, contest, asker)?,
    })
}

/// How things stand with a room. `None` is nothing to speak of: it is somebody else's, or they have entered another one.
fn standing<R: ContestRecords + ?Sized>(
    records: &R,
    contest: &Contest,
    user: i32,
    room: i32,
) -> Result<Option<Standing>, StoreError> {
    let Some(candidate) = records.candidate(room)?.filter(|room| room.owner == user) else {
        return Ok(None);
    };
    match records.room_entered(contest.id, user)? {
        Some(entered) if entered == room => return Ok(Some(Standing::Entered)),
        Some(_) => return Ok(None),
        None => {}
    }
    if !candidate.is_open {
        return Ok(Some(Standing::Closed));
    }
    if contest.made_after > 0 && candidate.made <= contest.made_after {
        return Ok(Some(Standing::Unfit));
    }
    let needs = contest.needs.iter();
    let lacking = needs.filter(|&name| !candidate.furniture.contains(&name.to_lowercase()));
    let lacking: Vec<String> = lacking.cloned().collect();
    let needs = contest.needs.clone();
    Ok(Some(if lacking.is_empty() {
        Standing::Ready(needs)
    } else {
        Standing::Lacking(needs, lacking)
    }))
}

/// Somebody has come into a room.
fn look<R: ContestRecords + ?Sized>(
    records: &R,
    contest: Contest,
    asker: Asker,
) -> Result<Answer, StoreError> {
    let Asker { user, room, now } = asker;
    let Some(room) = room else {
        return Ok(Answer::Silence);
    };
    let Some(candidate) = records.candidate(room)? else {
        return Ok(Answer::Silence);
    };
    if candidate.owner == user {
        if !is_within(contest.entering, now) {
            return Ok(Answer::Silence);
        }
        return Ok(match standing(records, &contest, user, room)? {
            None => Answer::Silence,
            Some(Standing::Ready(_)) => Answer::Standing(contest, Standing::Rules),
            Some(standing) => Answer::Standing(contest, standing),
        });
    }
    let entry = records.entry(contest.id, room)?;
    let Some(entry) = entry.filter(|_| is_within(contest.voting, now)) else {
        return Ok(Answer::Silence);
    };
    if records.has_voted(contest.id, entry, user)? {
        return Ok(Answer::Silence);
    }
    let left = votes_left(records, &contest, user, now)?;
    Ok(Answer::Voting(contest, left, false))
}

/// Somebody goes a step further in entering the room they are in. Only the last step does it.
fn enter<R: ContestRecords + ?Sized>(
    records: &R,
    contest: Contest,
    asker: Asker,
    step: i32,
) -> Result<Answer, StoreError> {
    let Asker { user, room, now } = asker;
    let Some(room) = room.filter(|_| is_within(contest.entering, now)) else {
        return Ok(Answer::Silence);
    };
    let Some(standing) = standing(records, &contest, user, room)? else {
        return Ok(Answer::Silence);
    };
    let standing = match (standing, step) {
        (ready @ Standing::Ready(_), 0 | 1) => ready,
        (Standing::Ready(_), 2) => Standing::Confirm,
        (Standing::Ready(_), 3) => {
            if records.enter_contest(contest.id, room, user, now)? {
                Standing::Entered
            } else {
                Standing::Unfit
            }
        }
        (Standing::Ready(_), _) => return Ok(Answer::Silence),
        (other, _) => other,
    };
    Ok(Answer::Standing(contest, standing))
}

fn vote<R: ContestRecords + ?Sized>(
    records: &R,
    contest: Contest,
    asker: Asker,
) -> Result<Answer, StoreError> {
    let Asker { user, room, now } = asker;
    let Some(room) = room.filter(|_| is_within(contest.voting, now)) else {
        return Ok(Answer::Silence);
    };
    let is_own = |room: Candidate| room.owner == user;
    if records.candidate(room)?.is_none_or(is_own) {
        return Ok(Answer::Silence);
    }
    let Some(entry) = records.entry(contest.id, room)? else {
        return Ok(Answer::Silence);
    };
    let mut left = votes_left(records, &contest, user, now)?;
    if left > 0 {
        records.vote_for_room(contest.id, entry, user, now)?;
        left = votes_left(records, &contest, user, now)?;
    }
    let has_voted = records.has_voted(contest.id, entry, user)?;
    Ok(Answer::Voting(contest, left, has_voted))
}

fn votes_left<R: ContestRecords + ?Sized>(
    records: &R,
    contest: &Contest,
    user: i32,
    now: i64,
) -> Result<i32, StoreError> {
    let since = now.saturating_sub(SECONDS_IN_A_DAY);
    let cast = records.votes_since(contest.id, user, since)?;
    Ok(contest.votes.saturating_sub(cast).max(0))
}
