//! What a client may ask of those who look after the hotel, and what those may ask.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::moderation::Drawer;
use crate::navigator::trimmed;

const PICK: Header = Header::new(15);
const MOVE_WINDOW: Header = Header::new(31);
const EVIDENCE: Header = Header::new(211);
const WARN: Header = Header::new(229);
const REPORT_THREAD: Header = Header::new(534);
const ROOM: Header = Header::new(707);
const CLASSES_EVERYWHERE: Header = Header::new(1160);
const USER_LOG: Header = Header::new(1391);
const CHANGE_TOPIC: Header = Header::new(1392);
const REPORT_POST: Header = Header::new(1412);
const RELEASE: Header = Header::new(1572);
const USUAL: Header = Header::new(1681);
const REPORT_PHOTO: Header = Header::new(2492);
const REPORT: Header = Header::new(1691);
const ALERT: Header = Header::new(1840);
const MUTE: Header = Header::new(1945);
const CLOSE: Header = Header::new(2067);
const CLASSES_HERE: Header = Header::new(2285);
const KICK: Header = Header::new(2582);
const ROOM_LOG: Header = Header::new(2587);
const USUAL_FOR_TICKET: Header = Header::new(2717);
const STANDING: Header = Header::new(2746);
const BAN: Header = Header::new(2766);
const CALLS: Header = Header::new(2935);
const REPORT_LETTERS: Header = Header::new(2950);
const REPORT_BULLY: Header = Header::new(3060);
const APPEAL: Header = Header::new(3063);
const SET_ROOM: Header = Header::new(3260);
const OPEN_CALLS: Header = Header::new(3267);
const DOSSIER: Header = Header::new(3295);
const VISITS: Header = Header::new(3526);
const WITHDRAW: Header = Header::new(3605);
const LOCK_TRADING: Header = Header::new(3742);
const MAY_REPORT: Header = Header::new(3786);
const ALERT_ROOM: Header = Header::new(3842);
const RECORDS: Header = Header::new(9481);

/// How many tickets somebody may do something with at once.
const MOST_TICKETS: i32 = 50;
/// How many lines of chat somebody may pick.
const MOST_LINES: i32 = 100;
/// The longest of them in a letter, in the client's way of counting.
const LONGEST_LINE: usize = 500;
/// How much of a name or an address somebody leaves is kept.
const LONGEST_CONTACT: usize = 255;
/// The furthest a window may be from the corner, and the largest it may be.
const FURTHEST: i32 = 10_000;

const HOUR: i32 = 3600;
const DAY: i32 = 24 * HOUR;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        WARN | MUTE | BAN | LOCK_TRADING | KICK | USUAL | USUAL_FOR_TICKET | REPORT_THREAD
        | REPORT_POST | REPORT_LETTERS | REPORT_BULLY | REPORT_PHOTO | APPEAL => {
            Some(Duration::from_secs(2))
        }
        WITHDRAW | CALLS => Some(Duration::from_secs(1)),
        RECORDS | MOVE_WINDOW => Some(Duration::from_millis(500)),
        _ => None,
    }
}

/// How long somebody is banned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Term {
    /// For so many seconds.
    Seconds(i32),
    /// For as long as it is since 1970, which is as good as for ever.
    ForEver,
}

/// What a moderator picks to do to somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// To warn them.
    Warning,
    /// To mute them.
    Mute,
    /// To ban them.
    Ban(Term),
    /// To ban them for ever, and everybody who is at the same computer.
    BanComputer,
    /// To keep them from trading, for so many seconds.
    TradeLock(i32),
}

/// What is to be done about somebody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// Who that is.
    pub user: i32,
    /// What they are told.
    pub text: String,
    /// What it is about.
    pub topic: i32,
    /// The ticket it comes from, or 0.
    pub ticket: i32,
}

/// What a call for help is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum About {
    /// What somebody did in a room, or the room itself where there is nobody.
    Room {
        /// Who, or `None`.
        user: Option<i32>,
        /// Which room.
        room: i32,
    },
    /// What somebody writes to a friend.
    Letters(i32),
    /// A photo on a wall.
    Photo {
        /// In which room.
        room: i32,
        /// Which one.
        item: i32,
    },
    /// A thread of the forum of a group.
    Thread {
        /// Which group.
        guild: i32,
        /// Which thread.
        thread: i32,
        /// Which post, or `None` for all of it.
        post: Option<i32>,
    },
}

/// A call for help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// What it is about.
    pub about: About,
    /// What sort of thing it is.
    pub topic: i32,
    /// What there is to say.
    pub text: String,
    /// The lines of chat they have picked: who said what.
    pub picked: Vec<(i32, String)>,
}

/// Something a client asks of those who look after the hotel, or one of those asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModerationRequest {
    /// Somebody is to be told something.
    Alert(i32, String),
    /// The room is to be told something, which may be a warning.
    AlertRoom {
        /// Whether it is one.
        is_warning: bool,
        /// What.
        text: String,
    },
    /// Somebody is to leave the room they are in.
    Kick(Order),
    /// What there is to know of somebody.
    Dossier(i32),
    /// The records on somebody.
    Records(i32, Drawer),
    /// What there is to know of a room.
    Room(i32),
    /// What was said in a room.
    RoomLog(i32),
    /// What somebody said, and where.
    UserLog(i32),
    /// Where somebody was.
    Visits(i32),
    /// What was said when somebody called for help.
    Evidence(i32),
    /// A room is to be locked, to be called something else, or to be empty.
    SetRoom {
        /// Which room.
        room: i32,
        /// Whether it is to be locked.
        locks: bool,
        /// Whether it is to have another name.
        renames: bool,
        /// Whether everybody is to leave.
        clears: bool,
    },
    /// Somebody takes these tickets.
    Pick(Vec<i32>),
    /// Somebody lets go of these.
    Release(Vec<i32>),
    /// Somebody is done with these, with what came of them.
    Close(i32, Vec<i32>),
    /// A ticket is about something else. Without a ticket somebody asks what is due for something.
    ChangeTopic {
        /// Which ticket, or none above 0.
        ticket: i32,
        /// Which user, as the client has it.
        user: i32,
        /// What it is about, or none above 0 for what it is about now.
        topic: i32,
    },
    /// Something is to be done to somebody.
    Punish(Pick, Order),
    /// What is usual is to be done to somebody.
    PunishAsUsual(Order),
    /// What is usual is to be done to whoever a ticket is about.
    Settle {
        /// Which ticket.
        ticket: i32,
        /// The others that are closed with it.
        with: Vec<i32>,
        /// What it is about, or none above 0 for what the ticket says.
        topic: i32,
    },
    /// Somebody has moved the window with the tickets, or made it larger or smaller.
    MoveWindow([i32; 4]),
    /// Somebody calls for help.
    Call(Box<Call>),
    /// Somebody says that somebody bullies them, in this room.
    ReportBully(i32, i32),
    /// Whether somebody may say so.
    MayReport,
    /// What somebody has called for help about that nobody has seen to.
    OpenCalls,
    /// Somebody needs no help any more.
    Withdraw,
    /// What has become of the calls somebody made.
    Calls,
    /// Somebody does not agree with what became of one.
    Appeal(i32),
    /// What was done to whoever asks.
    Standing,
    /// Who the people are, in the room or everywhere.
    Classes {
        /// Whether it is everywhere.
        everywhere: bool,
        /// Which of them, or everybody.
        which: String,
    },
    /// Something that makes no sense.
    Nonsense,
}

/// A text without what is around it.
fn text(body: &mut PacketReader<'_>) -> Result<String, ReadError> {
    Ok(trimmed(&body.read_string()?).to_owned())
}

/// How long the client thinks a text is.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Whether something can be sent, or stand in a call for help.
fn is_sound(text: &str) -> bool {
    !text.is_empty() && length(text) <= crate::moderation::LONGEST_MESSAGE
}

/// A number that older clients leave out.
fn number_at_end(body: &mut PacketReader<'_>) -> Result<i32, ReadError> {
    if body.is_empty() {
        Ok(0)
    } else {
        body.read_i32()
    }
}

/// As many tickets as it says there are. `None` when that is not a number of tickets.
fn tickets(body: &mut PacketReader<'_>, least: i32) -> Result<Option<Vec<i32>>, ReadError> {
    let count = body.read_i32()?;
    if !(least..=MOST_TICKETS).contains(&count) {
        return Ok(None);
    }
    (0..count)
        .map(|_| body.read_i32())
        .collect::<Result<_, _>>()
        .map(Some)
}

/// What somebody has to say, with how they can be reached if they have said so.
fn with_contact(said: String, body: &mut PacketReader<'_>) -> Result<String, ReadError> {
    let mut contact = || -> Result<String, ReadError> {
        if body.is_empty() {
            return Ok(String::new());
        }
        Ok(clamped(&text(body)?, LONGEST_CONTACT))
    };
    let (name, mail) = (contact()?, contact()?);
    if name.is_empty() && mail.is_empty() {
        return Ok(said);
    }
    let gap = if said.is_empty() { "" } else { "\n\n" };
    let mail = if mail.is_empty() {
        String::new()
    } else {
        format!(" <{mail}>")
    };
    Ok(format!("{said}{gap}Reporter: {name}{mail}"))
}

/// As much of a text as this many of the client's characters are.
fn clamped(text: &str, most: usize) -> String {
    let mut left = most;
    text.chars()
        .take_while(|letter| {
            let fits = letter.len_utf16() <= left;
            left = left.saturating_sub(letter.len_utf16());
            fits
        })
        .collect()
}

fn call(body: &mut PacketReader<'_>) -> Result<ModerationRequest, ReadError> {
    let said = text(body)?;
    let (topic, user, room) = (body.read_i32()?, body.read_i32()?, body.read_i32()?);
    let count = body.read_i32()?;
    let mut picked = Vec::new();
    for nth in 0..count {
        if body.is_empty() {
            break;
        }
        let user = body.read_i32()?;
        let line = if body.is_empty() {
            String::new()
        } else {
            text(body)?
        };
        if nth < MOST_LINES {
            picked.push((user, line));
        }
    }
    let is_sound = is_sound(&said) && topic > 0 && (user == -1 || user > 0) && room > 0;
    let text = with_contact(said, body)?;
    if !is_sound {
        return Ok(ModerationRequest::Nonsense);
    }
    Ok(ModerationRequest::Call(Box::new(Call {
        about: About::Room {
            user: (user != -1).then_some(user),
            room,
        },
        topic,
        text,
        picked,
    })))
}

/// A call about what somebody writes. Who else there is in the conversation is whoever calls.
fn call_about_letters(body: &mut PacketReader<'_>) -> Result<ModerationRequest, ReadError> {
    let said = text(body)?;
    let (topic, user, count) = (body.read_i32()?, body.read_i32()?, body.read_i32()?);
    if !is_sound(&said) || topic <= 0 || user <= 0 || !(1..=MOST_LINES).contains(&count) {
        return Ok(ModerationRequest::Nonsense);
    }
    let mut picked = Vec::new();
    for _ in 0..count {
        let (by, line) = (body.read_i32()?, text(body)?);
        if by <= 0 || length(&line) > LONGEST_LINE {
            return Ok(ModerationRequest::Nonsense);
        }
        picked.push((by, line));
    }
    Ok(ModerationRequest::Call(Box::new(Call {
        about: About::Letters(user),
        topic,
        text: with_contact(said, body)?,
        picked,
    })))
}

fn call_about_forum(
    body: &mut PacketReader<'_>,
    is_about_a_post: bool,
) -> Result<ModerationRequest, ReadError> {
    let (guild, thread) = (body.read_i32()?, body.read_i32()?);
    let post = is_about_a_post.then(|| body.read_i32()).transpose()?;
    let topic = body.read_i32()?;
    let said = text(body)?;
    let is_sound = is_sound(&said)
        && [guild, thread, topic, post.unwrap_or(1)]
            .iter()
            .all(|&id| id > 0);
    let text = with_contact(said, body)?;
    if !is_sound {
        return Ok(ModerationRequest::Nonsense);
    }
    Ok(ModerationRequest::Call(Box::new(Call {
        about: About::Thread {
            guild,
            thread,
            post,
        },
        topic,
        text,
        picked: Vec::new(),
    })))
}

fn call_about_photo(body: &mut PacketReader<'_>) -> Result<ModerationRequest, ReadError> {
    // Some clients say first which photo it is, in words nobody needs.
    if !body.peek_rest().starts_with(&[0, 0]) {
        body.read_string()?;
    }
    let room = body.read_i32()?;
    body.read_i32()?;
    let (topic, item) = (body.read_i32()?, body.read_i32()?);
    let text = with_contact(String::new(), body)?;
    if room <= 0 || topic <= 0 || item <= 0 {
        return Ok(ModerationRequest::Nonsense);
    }
    Ok(ModerationRequest::Call(Box::new(Call {
        about: About::Photo { room, item },
        topic,
        text,
        picked: Vec::new(),
    })))
}

/// How long the ban with this number is.
const fn term(number: i32) -> Option<Term> {
    Some(match number {
        3 => Term::Seconds(18 * HOUR),
        4 => Term::Seconds(7 * DAY),
        5 | 7 => Term::Seconds(30 * DAY),
        WITH_COMPUTER | 106 => Term::ForEver,
        _ => return None,
    })
}

/// The ban that is for ever and for the computer as well.
const WITH_COMPUTER: i32 = 6;

fn punish(header: Header, body: &mut PacketReader<'_>) -> Result<ModerationRequest, ReadError> {
    let user = body.read_i32()?;
    let text = text(body)?;
    let lasts = if header == LOCK_TRADING {
        body.read_i32()?
    } else {
        1
    };
    let topic = body.read_i32()?;
    let pick = match header {
        WARN => Some(Pick::Warning),
        MUTE => Some(Pick::Mute),
        LOCK_TRADING => Some(Pick::TradeLock(lasts)),
        _ => {
            let number = body.read_i32()?;
            // Whether it is only for this one user, which it always is.
            body.read_bool()?;
            if number == WITH_COMPUTER {
                Some(Pick::BanComputer)
            } else {
                term(number).map(Pick::Ban)
            }
        }
    };
    let ticket = number_at_end(body)?;
    match pick {
        Some(pick) if user > 0 && topic > 0 && lasts > 0 && is_sound(&text) => {
            Ok(ModerationRequest::Punish(
                pick,
                Order {
                    user,
                    text,
                    topic,
                    ticket,
                },
            ))
        }
        _ => Ok(ModerationRequest::Nonsense),
    }
}

fn kick(body: &mut PacketReader<'_>) -> Result<ModerationRequest, ReadError> {
    let (user, text) = (body.read_i32()?, text(body)?);
    // Under which heading, which nobody looks at.
    body.read_i32()?;
    let ticket = number_at_end(body)?;
    if user <= 0 || !is_sound(&text) {
        return Ok(ModerationRequest::Nonsense);
    }
    Ok(ModerationRequest::Kick(Order {
        user,
        text,
        topic: 0,
        ticket,
    }))
}

impl ModerationRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            ALERT => {
                let (user, text) = (body.read_i32()?, text(body)?);
                if user > 0 && is_sound(&text) {
                    Self::Alert(user, text)
                } else {
                    Self::Nonsense
                }
            }
            ALERT_ROOM => {
                let (kind, text) = (body.read_i32()?, text(body)?);
                if is_sound(&text) {
                    Self::AlertRoom {
                        is_warning: matches!(kind, 0 | 1),
                        text,
                    }
                } else {
                    Self::Nonsense
                }
            }
            KICK => kick(body)?,
            WARN | MUTE | BAN | LOCK_TRADING => punish(header, body)?,
            USUAL => {
                let (user, topic) = (body.read_i32()?, body.read_i32()?);
                let text = text(body)?;
                let ticket = number_at_end(body)?;
                if user > 0 && topic > 0 {
                    Self::PunishAsUsual(Order {
                        user,
                        text: if is_sound(&text) { text } else { String::new() },
                        topic,
                        ticket,
                    })
                } else {
                    Self::Nonsense
                }
            }
            USUAL_FOR_TICKET => {
                let ticket = body.read_i32()?;
                match tickets(body, 0)? {
                    Some(with) => {
                        let topic = body.read_i32()?;
                        if ticket > 0 {
                            Self::Settle {
                                ticket,
                                with,
                                topic,
                            }
                        } else {
                            Self::Nonsense
                        }
                    }
                    None => Self::Nonsense,
                }
            }
            DOSSIER => Self::Dossier(body.read_i32()?),
            RECORDS => {
                let (user, drawer) = (body.read_i32()?, body.read_i32()?);
                Drawer::numbered(drawer)
                    .map_or(Self::Nonsense, |drawer| Self::Records(user, drawer))
            }
            ROOM => Self::Room(body.read_i32()?),
            ROOM_LOG => {
                body.read_i32()?;
                Self::RoomLog(body.read_i32()?)
            }
            USER_LOG => Self::UserLog(body.read_i32()?),
            VISITS => Self::Visits(body.read_i32()?),
            EVIDENCE => Self::Evidence(body.read_i32()?),
            SET_ROOM => Self::SetRoom {
                room: body.read_i32()?,
                locks: body.read_i32()? == 1,
                renames: body.read_i32()? == 1,
                clears: body.read_i32()? == 1,
            },
            PICK => tickets(body, 1)?.map_or(Self::Nonsense, Self::Pick),
            RELEASE => tickets(body, 1)?.map_or(Self::Nonsense, Self::Release),
            CLOSE => {
                let how = body.read_i32()?;
                match tickets(body, 1)? {
                    Some(tickets) if (1..=3).contains(&how) => Self::Close(how, tickets),
                    _ => Self::Nonsense,
                }
            }
            CHANGE_TOPIC => Self::ChangeTopic {
                ticket: body.read_i32()?,
                user: body.read_i32()?,
                topic: body.read_i32()?,
            },
            _ => return Self::read_call(header, body),
        }))
    }

    /// Reads what whoever needs help asks, and the little there is besides.
    fn read_call(header: Header, body: &mut PacketReader<'_>) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            MOVE_WINDOW => {
                let place = [
                    body.read_i32()?,
                    body.read_i32()?,
                    body.read_i32()?,
                    body.read_i32()?,
                ];
                let [x, y, width, height] = place;
                let is_in_sight = [x, y].iter().all(|at| (-FURTHEST..=FURTHEST).contains(at))
                    && [width, height]
                        .iter()
                        .all(|size| (0..=FURTHEST).contains(size));
                if is_in_sight {
                    Self::MoveWindow(place)
                } else {
                    Self::Nonsense
                }
            }
            REPORT => call(body)?,
            REPORT_LETTERS => call_about_letters(body)?,
            REPORT_THREAD => call_about_forum(body, false)?,
            REPORT_POST => call_about_forum(body, true)?,
            REPORT_PHOTO => call_about_photo(body)?,
            REPORT_BULLY => Self::ReportBully(body.read_i32()?, body.read_i32()?),
            MAY_REPORT => Self::MayReport,
            OPEN_CALLS => Self::OpenCalls,
            WITHDRAW => Self::Withdraw,
            CALLS => Self::Calls,
            APPEAL => Self::Appeal(body.read_i32()?),
            STANDING => Self::Standing,
            CLASSES_HERE | CLASSES_EVERYWHERE => Self::Classes {
                everywhere: header == CLASSES_EVERYWHERE,
                which: text(body)?.to_lowercase(),
            },
            _ => return Ok(None),
        }))
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, clippy::panic, reason = "these are tests")]
mod tests {
    use polaris_protocol::{Header, PacketReader, PacketWriter};

    use super::{About, ModerationRequest, Pick, Term, clamped};

    fn read(header: u16, write: impl FnOnce(&mut PacketWriter)) -> ModerationRequest {
        let header = Header::new(header);
        let mut body = PacketWriter::new(header);
        write(&mut body);
        let bytes = body.finish().unwrap();
        // Behind the length and the header.
        let mut body = PacketReader::new(bytes.get(6..).unwrap());
        ModerationRequest::read(header, &mut body).unwrap().unwrap()
    }

    #[test]
    fn the_lines_somebody_picks_come_before_how_to_reach_them() {
        let request = read(1691, |body| {
            body.write_string(" Help ").unwrap();
            for number in [9, -1, 5, 2, 7] {
                body.write_i32(number);
            }
            body.write_string("one").unwrap();
            body.write_i32(8);
            body.write_string(" two ").unwrap();
            body.write_string("Ada").unwrap();
            body.write_string("ada@example.com").unwrap();
        });
        let ModerationRequest::Call(call) = request else {
            panic!("{request:?} is no call for help");
        };
        assert_eq!(call.text, "Help\n\nReporter: Ada <ada@example.com>");
        assert_eq!(call.picked, [(7, "one".to_owned()), (8, "two".to_owned())]);
        assert_eq!(
            call.about,
            About::Room {
                user: None,
                room: 5
            }
        );
    }

    #[test]
    fn a_ban_of_no_kind_there_is_makes_no_sense() {
        let ban = |kind| {
            read(2766, |body| {
                body.write_i32(7);
                body.write_string("Out").unwrap();
                body.write_i32(1);
                body.write_i32(kind);
                body.write_bool(false);
            })
        };
        let picked = |kind| match ban(kind) {
            ModerationRequest::Punish(pick, _) => Some(pick),
            _ => None,
        };
        assert_eq!(picked(3), Some(Pick::Ban(Term::Seconds(64_800))));
        assert_eq!(picked(106), Some(Pick::Ban(Term::ForEver)));
        assert_eq!(picked(6), Some(Pick::BanComputer));
        assert_eq!(picked(1), None);
    }

    #[test]
    fn nobody_does_something_with_more_than_fifty_tickets_at_once() {
        let pick = |count| {
            read(15, |body| {
                body.write_i32(count);
                for ticket in 1..=count {
                    body.write_i32(ticket);
                }
            })
        };
        assert_eq!(pick(2), ModerationRequest::Pick(vec![1, 2]));
        assert_eq!(pick(0), ModerationRequest::Nonsense);
        assert_eq!(pick(51), ModerationRequest::Nonsense);
    }

    #[test]
    fn a_letter_is_never_cut_in_two() {
        assert_eq!(clamped("ab😀", 3), "ab");
        assert_eq!(clamped("ab😀", 4), "ab😀");
    }
}
