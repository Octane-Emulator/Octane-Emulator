//! What moderators are told, and those who call for help.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::records::Sanction;
use super::{Dossier, Drawer, Handbook, Kind, Line, Measure, Outcome, Record, Ticket, Visit};
use crate::account::Rank;
use crate::date::DateFormat;
use crate::room::RoomRecord;

const CALLS_WITHDRAWN: Header = Header::new(77);
const TOPICS: Header = Header::new(325);
const EVIDENCE: Header = Header::new(607);
const DONE: Header = Header::new(934);
const CLASSES: Header = Header::new(966);
const OPEN_CALLS: Header = Header::new(1121);
const ROOM: Header = Header::new(1333);
const WINDOW: Header = Header::new(1576);
const NOT_LISTENED_TO: Header = Header::new(1651);
const WARNING: Header = Header::new(1683);
const VISITS: Header = Header::new(1752);
const CAUTION: Header = Header::new(1890);
const STANDING: Header = Header::new(2221);
const TOOL: Header = Header::new(2696);
const DUE: Header = Header::new(2782);
const DOSSIER: Header = Header::new(2866);
const CALLS: Header = Header::new(2981);
const PICKED_BY_ANOTHER: Header = Header::new(3150);
const TICKET_GONE: Header = Header::new(3192);
const USER_LOG: Header = Header::new(3377);
const ROOM_LOG: Header = Header::new(3434);
const MAY_REPORT: Header = Header::new(3463);
const TICKET: Header = Header::new(3609);
const CALL_TAKEN: Header = Header::new(3635);
const ANSWER: Header = Header::new(3796);
const RESULT: Header = Header::new(2335);
const RECORDS: Header = Header::new(9482);

/// Most tickets the tool is opened with.
const MOST_TICKETS: usize = 200;

/// Whoever holds this sees the calls for help.
pub const SEES_TICKETS: &str = "acc_modtool_ticket_q";

/// What the tool has a button for, in the order it asks whether somebody may press it.
const BUTTONS: [&str; 7] = [
    SEES_TICKETS,
    "acc_modtool_user_logs",
    "acc_modtool_user_alert",
    "acc_modtool_user_kick",
    "acc_modtool_user_ban",
    "acc_modtool_room_info",
    "acc_modtool_room_logs",
];

/// How many of something there are.
fn count(packet: &mut PacketWriter, length: usize) {
    packet.write_i32(i32::try_from(length).unwrap_or(i32::MAX));
}

/// How many lines there are, as far as two bytes hold that.
fn short_count(packet: &mut PacketWriter, length: usize) {
    packet.write_i16(i16::try_from(length).unwrap_or(i16::MAX));
}

fn texts(packet: &mut PacketWriter, texts: &[String]) -> Result<(), WriteError> {
    count(packet, texts.len());
    texts.iter().try_for_each(|text| packet.write_string(text))
}

/// When something was: the time alone when it was today.
fn clock(at: i64, now: i64, timezone: &str) -> String {
    let day = |at| DateFormat::new("yyyy-MM-dd").write(at, timezone);
    let format = if day(at) == day(now) {
        "HH:mm"
    } else {
        "dd/MM HH:mm"
    };
    DateFormat::new(format).write(at, timezone)
}

/// The date and time of something, or nothing for what never was.
fn date(at: i64, timezone: &str) -> String {
    if at <= 0 {
        String::new()
    } else {
        DateFormat::new("yyyy-MM-dd HH:mm").write(at, timezone)
    }
}

/// What people may call for help about.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn topics(book: &Handbook) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TOPICS);
    count(&mut packet, book.topics.len());
    for heading in &book.topics {
        packet.write_string(&heading.name)?;
        count(&mut packet, heading.under.len());
        for topic in &heading.under {
            packet.write_string(&topic.name)?;
            packet.write_i32(topic.id);
            packet.write_string(topic.handling.name())?;
        }
    }
    Packet::seal(packet)
}

/// What moderators read before the text of a ticket that has come back.
const APPEALED: &str = "[Appeal] ";

fn write_ticket(packet: &mut PacketWriter, ticket: &Ticket, now: i64) -> Result<(), WriteError> {
    packet.write_i32(ticket.id);
    packet.write_i32(ticket.condition.number());
    packet.write_i32(ticket.kind.0);
    packet.write_i32(ticket.topic);
    packet.write_i32(ticket.age(now));
    packet.write_i32(ticket.priority);
    packet.write_i32(1);
    for (id, name) in [&ticket.sender, &ticket.reported, &ticket.moderator] {
        packet.write_i32(*id);
        packet.write_string(name)?;
    }
    if ticket.is_appealed() {
        packet.write_string(&format!("{APPEALED}{}", ticket.text))?;
    } else {
        packet.write_string(&ticket.text)?;
    }
    packet.write_i32(0);
    packet.write_i32(0);
    Ok(())
}

/// Gives somebody the tool, with the oldest of the open calls for help if they see those.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn tool<'a>(
    book: &Handbook,
    tickets: impl IntoIterator<Item = &'a Ticket>,
    rank: &Rank,
    now: i64,
) -> Result<Packet, WriteError> {
    let mut tickets: Vec<&Ticket> = if rank.holds(SEES_TICKETS) {
        tickets.into_iter().collect()
    } else {
        Vec::new()
    };
    tickets.sort_by_key(|ticket| (ticket.made, ticket.id));
    tickets.truncate(MOST_TICKETS);

    let mut packet = PacketWriter::new(TOOL);
    count(&mut packet, tickets.len());
    for ticket in tickets {
        write_ticket(&mut packet, ticket, now)?;
    }
    texts(&mut packet, &book.for_people)?;
    texts(&mut packet, &book.headings)?;
    for button in BUTTONS {
        packet.write_bool(rank.holds(button));
    }
    texts(&mut packet, &book.for_rooms)?;
    Packet::seal(packet)
}

/// Puts the window with the calls for help where it was.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn window(place: [i32; 4]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WINDOW);
    for part in place {
        packet.write_i32(part);
    }
    Packet::seal(packet)
}

/// A call for help, as it is now.
///
/// # Errors
///
/// [`WriteError`] when what it says is too long to send.
pub fn ticket(ticket: &Ticket, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TICKET);
    write_ticket(&mut packet, ticket, now)?;
    Packet::seal(packet)
}

/// A call for help is off the list.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn ticket_gone(id: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TICKET_GONE);
    packet.write_string(&id.to_string())?;
    Packet::seal(packet)
}

/// Somebody else is at this one already.
///
/// # Errors
///
/// [`WriteError`] when their name is too long to send.
pub fn picked_by_another(ticket: &Ticket) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PICKED_BY_ANOTHER);
    packet.write_i32(1);
    packet.write_i32(ticket.id);
    packet.write_i32(ticket.moderator.0);
    packet.write_string(&ticket.moderator.1)?;
    // Whether to try again, and how often that was done.
    packet.write_bool(false);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// What would be done if somebody closed a call for help the usual way. It is asked for a ticket or
/// for a user, whichever is not -1.
///
/// # Errors
///
/// [`WriteError`] when its name is too long to send.
pub fn due(ticket: i32, user: i32, measure: &Measure) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DUE);
    packet.write_i32(ticket);
    packet.write_i32(user);
    packet.write_string(&measure.name)?;
    packet.write_i32(measure.hours);
    packet.write_i32(measure.probation());
    packet.write_bool(measure.penalty == super::Penalty::Mute);
    // What there is to say of trading and of the machine.
    packet.write_string("")?;
    packet.write_string("")?;
    Packet::seal(packet)
}

/// Whether what a moderator wanted to do to somebody was done.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn result(user: i32, is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RESULT);
    packet.write_i32(user);
    packet.write_bool(is_done);
    Packet::seal(packet)
}

/// What a moderator says to somebody.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn message(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DONE);
    packet.write_i32(0);
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// How a call for help was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Something was done.
    Handled,
    /// There was nothing to do.
    Useless,
    /// It should not have been made.
    Abusive,
}

/// Tells whoever called for help what came of it.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn closed(verdict: Verdict) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(DONE);
    packet.write_i32(match verdict {
        Verdict::Handled => 0,
        Verdict::Useless => 1,
        Verdict::Abusive => 2,
    });
    packet.write_string("")?;
    Packet::seal(packet)
}

/// Warns somebody. Where the hotel has its rules on a page, it is one click away.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn caution(text: &str, rules: &str) -> Result<Packet, WriteError> {
    if rules.is_empty() {
        let mut packet = PacketWriter::new(WARNING);
        packet.write_string(text)?;
        return Packet::seal(packet);
    }
    caution_with(text, rules)
}

/// Warns somebody, after which the client shows this page, or its own with the rules if there is none.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn caution_with(text: &str, page: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CAUTION);
    packet.write_string(text)?;
    packet.write_string(page)?;
    Packet::seal(packet)
}

/// Whoever is at somebody's call for help writes to them.
///
/// # Errors
///
/// [`WriteError`] when it is too long to send.
pub fn answer(text: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ANSWER);
    packet.write_string(text)?;
    Packet::seal(packet)
}

/// Somebody who is muted cannot call for help either.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn not_listened_to() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(NOT_LISTENED_TO);
    packet.write_string("")?;
    Packet::seal(packet)
}

/// A call for help has come in.
///
/// # Errors
///
/// [`WriteError`] when what is said to it is too long to send.
pub fn call_taken(reply: &str) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CALL_TAKEN);
    packet.write_i32(0);
    packet.write_string(reply)?;
    Packet::seal(packet)
}

/// The calls for help of somebody that nobody has seen to yet.
///
/// # Errors
///
/// [`WriteError`] when what they say is too long to send.
pub fn open_calls(tickets: &[&Ticket]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(OPEN_CALLS);
    count(&mut packet, tickets.len());
    for ticket in tickets {
        packet.write_string(&ticket.id.to_string())?;
        packet.write_string(&ticket.made.to_string())?;
        packet.write_string(&ticket.text)?;
    }
    Packet::seal(packet)
}

/// Somebody's calls for help are withdrawn.
///
/// # Errors
///
/// None: the packet has no body.
pub fn calls_withdrawn() -> Result<Packet, WriteError> {
    Packet::seal(PacketWriter::with_capacity(CALLS_WITHDRAWN, 0))
}

/// Somebody may report a bully. See [`may_not_report`](crate::guide::packet::may_not_report).
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn may_report() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MAY_REPORT);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// Something in eight bytes, as the client reads it.
fn write_long(packet: &mut PacketWriter, value: i64) {
    let high = i32::try_from(value.wrapping_shr(32)).unwrap_or(0);
    let low = u32::try_from(value & i64::from(u32::MAX)).unwrap_or(0);
    packet.write_i32(high);
    packet.write_i32(low.cast_signed());
}

/// What has become of somebody's calls for help.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn calls(calls: &[Outcome]) -> Result<Packet, WriteError> {
    let millis = |at: i64| at.max(0).saturating_mul(1000);
    let mut packet = PacketWriter::new(CALLS);
    count(&mut packet, calls.len());
    for call in calls {
        write_long(&mut packet, call.id.into());
        write_long(&mut packet, millis(call.made));
        packet.write_string(&call.text)?;
        packet.write_i32(call.topic);
        packet.write_string(&call.reported)?;
        write_long(&mut packet, call.closed.map_or(-1, millis));
        packet.write_bool(call.is_acted_on);
        packet.write_bool(call.is_automatic);
        packet.write_u8(u8::try_from(call.appeal).unwrap_or(0));
        write_long(&mut packet, millis(call.appealed));
        write_long(&mut packet, call.appeal_closed.map_or(-1, millis));
    }
    Packet::seal(packet)
}

/// What there is to know of a room: how many are in it, and whether its owner is.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn room(room: &RoomRecord, people: i32, owner_is_there: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOM);
    packet.write_i32(room.id);
    packet.write_i32(people);
    packet.write_bool(owner_is_there);
    packet.write_i32(room.owner_id);
    packet.write_string(&room.owner_name)?;
    packet.write_bool(true);
    packet.write_string(&room.name)?;
    packet.write_string(&room.description)?;
    texts(&mut packet, &room.tags)?;
    Packet::seal(packet)
}

/// Something that is said of where lines are from: a name, and a number or a text.
enum Source<'a> {
    Number(&'a str, i32),
    Text(&'a str, &'a str),
}

fn write_sources(packet: &mut PacketWriter, sources: &[Source<'_>]) -> Result<(), WriteError> {
    short_count(packet, sources.len());
    for source in sources {
        match *source {
            Source::Number(name, number) => {
                packet.write_string(name)?;
                packet.write_u8(1);
                packet.write_i32(number);
            }
            Source::Text(name, text) => {
                packet.write_string(name)?;
                packet.write_u8(2);
                packet.write_string(text)?;
            }
        }
    }
    Ok(())
}

/// When and where chat is looked into: the time, in seconds since 1970, and the hotel's clocks.
#[derive(Debug, Clone, Copy)]
pub struct Clock<'a> {
    /// The time.
    pub now: i64,
    /// By which clocks.
    pub timezone: &'a str,
}

fn write_lines(
    packet: &mut PacketWriter,
    lines: &[Line],
    clock_of: Clock<'_>,
) -> Result<(), WriteError> {
    short_count(packet, lines.len());
    for line in lines {
        packet.write_string(&clock(line.at, clock_of.now, clock_of.timezone))?;
        packet.write_i32(line.user);
        packet.write_string(&line.name)?;
        packet.write_string(&line.text)?;
        packet.write_bool(line.is_marked);
    }
    Ok(())
}

/// What was said in a room.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn room_log(
    (room, name): (i32, &str),
    lines: &[Line],
    clock: Clock<'_>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(ROOM_LOG);
    packet.write_u8(1);
    write_sources(
        &mut packet,
        &[
            Source::Text("roomName", name),
            Source::Number("roomId", room),
        ],
    )?;
    write_lines(&mut packet, lines, clock)?;
    Packet::seal(packet)
}

/// What somebody said in the rooms they were in.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn user_log(
    (user, name): (i32, &str),
    visits: &[Visit],
    clock: Clock<'_>,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(USER_LOG);
    packet.write_i32(user);
    packet.write_string(name)?;
    count(&mut packet, visits.len());
    for visit in visits {
        packet.write_u8(1);
        write_sources(
            &mut packet,
            &[
                Source::Text("roomName", &visit.name),
                Source::Number("roomId", visit.room),
            ],
        )?;
        write_lines(&mut packet, &visit.lines, clock)?;
    }
    Packet::seal(packet)
}

/// Where the lines come from that a call for help is about.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scene<'a> {
    /// What the room is called.
    pub room_name: &'a str,
    /// The group whose room it is, or 0.
    pub room_guild: i32,
    /// Which post of the thread it is about, counted from 0, if it is there.
    pub place: Option<i32>,
}

/// What was said when somebody called for help, the newest first.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn evidence(
    ticket: &Ticket,
    lines: &[Line],
    scene: Scene<'_>,
    clock: Clock<'_>,
) -> Result<Packet, WriteError> {
    let mut lines = lines.to_vec();
    lines.sort_by_key(|line| std::cmp::Reverse(line.at));
    let photo = if ticket.photo > 0 {
        ticket.photo.to_string()
    } else {
        String::new()
    };

    let mut packet = PacketWriter::new(EVIDENCE);
    packet.write_i32(ticket.id);
    packet.write_i32(ticket.sender.0);
    packet.write_i32(ticket.reported.0);
    packet.write_i32(ticket.room);
    let of_room = [
        Source::Text("roomName", scene.room_name),
        Source::Number("roomId", ticket.room),
    ];
    let (kind, sources) = match ticket.kind {
        Kind::LETTERS => (2, Vec::new()),
        Kind::FORUM => {
            let mut sources = vec![
                Source::Number("groupId", ticket.guild),
                Source::Number("threadId", ticket.thread),
            ];
            let is_post = ticket.post != -1;
            if is_post {
                sources.push(Source::Number("messageId", ticket.post));
                sources.extend(scene.place.map(|at| Source::Number("messageIndex", at)));
            }
            (if is_post { 4 } else { 3 }, sources)
        }
        Kind::PHOTO => {
            let mut sources = Vec::from(of_room);
            sources.push(Source::Text("extraDataId", &photo));
            (if ticket.photo > 0 { 6 } else { 1 }, sources)
        }
        _ => {
            let mut sources = Vec::from(of_room);
            sources.push(Source::Number("groupId", scene.room_guild));
            (1, sources)
        }
    };
    packet.write_u8(kind);
    write_sources(&mut packet, &sources)?;
    write_lines(&mut packet, &lines, clock)?;
    Packet::seal(packet)
}

/// In which rooms somebody was.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn visits(
    (user, name): (i32, &str),
    visits: &[Visit],
    timezone: &str,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(VISITS);
    packet.write_i32(user);
    packet.write_string(name)?;
    count(&mut packet, visits.len());
    for visit in visits {
        packet.write_i32(visit.room);
        packet.write_string(&visit.name)?;
        let written = DateFormat::new("HH:mm").write(visit.came, timezone);
        for part in written.split(':') {
            packet.write_i32(part.parse().unwrap_or(0));
        }
    }
    Packet::seal(packet)
}

/// What there is to know of somebody. Not everybody's address may be seen.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn dossier(
    dossier: &Dossier,
    rank: &str,
    hides_mail: bool,
    clock: Clock<'_>,
) -> Result<Packet, WriteError> {
    let Clock { now, timezone } = clock;
    let since = |at: i64, unit: i64| {
        let units = now.saturating_sub(at).checked_div(unit).unwrap_or(0);
        i32::try_from(units).unwrap_or(i32::MAX)
    };
    let mut packet = PacketWriter::new(DOSSIER);
    packet.write_i32(dossier.user);
    packet.write_string(&dossier.name)?;
    packet.write_string(&dossier.figure)?;
    packet.write_i32(since(dossier.joined, 60));
    packet.write_i32(if dossier.is_here {
        0
    } else {
        since(dossier.last_here, 60)
    });
    packet.write_bool(dossier.is_here);
    for number in [
        dossier.calls,
        dossier.abusive_calls,
        dossier.cautions,
        dossier.bans,
        dossier.trade_locks,
    ] {
        packet.write_i32(number);
    }
    packet.write_string(&date(dossier.trade_locked_until, timezone))?;
    packet.write_string(&date(dossier.last_purchase, timezone))?;
    packet.write_i32(dossier.user);
    packet.write_i32(dossier.linked_bans);
    packet.write_string(if hides_mail { "" } else { &dossier.mail })?;
    packet.write_string(&format!("Rank ({}): {rank}", dossier.rank))?;
    packet.write_string(&date(dossier.last_penalty, timezone))?;
    packet.write_i32(if dossier.last_penalty <= 0 {
        0
    } else {
        since(dossier.last_penalty, 3600).max(0)
    });
    Packet::seal(packet)
}

/// The records of one kind on somebody, and how many more there are of which nothing is known.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn records(
    user: i32,
    drawer: Drawer,
    unknown: i32,
    records: &[Record],
) -> Result<Packet, WriteError> {
    let seconds = |at: i64| i32::try_from(at).unwrap_or(i32::MAX);
    let mut packet = PacketWriter::new(RECORDS);
    packet.write_i32(user);
    packet.write_i32(drawer.number());
    packet.write_i32(unknown);
    count(&mut packet, records.len());
    for record in records {
        packet.write_i32(seconds(record.at));
        packet.write_string(&record.name)?;
        packet.write_string(&record.staff)?;
        packet.write_string(&record.kind)?;
        packet.write_string(&record.reason)?;
        packet.write_i32(seconds(record.ends));
    }
    Packet::seal(packet)
}

/// Who somebody is to those who look after the hotel: their number, their name, and a word.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn classes(people: &[(i32, String, &str)]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CLASSES);
    count(&mut packet, people.len());
    for (user, name, class) in people {
        packet.write_i32(*user);
        packet.write_string(name)?;
        packet.write_string(class)?;
    }
    Packet::seal(packet)
}

/// Tells somebody what was last done to them, and what is next. `None` when nothing that still
/// counts was, or there is no such step any more.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn standing(
    book: &Handbook,
    sanctions: &[Sanction],
    clock: Clock<'_>,
) -> Result<Packet, WriteError> {
    let Clock { now, timezone } = clock;
    let mut before = sanctions.iter().rev();
    let last = before.next().filter(|last| last.counts_until > 0);
    let step = last.and_then(|last| book.step(last.level));
    let (Some(last), Some(step)) = (last, step) else {
        return clean(clock);
    };
    let next = book.step_after(last.level).unwrap_or(step);
    let days = i64::from(step.probation).saturating_mul(86_400);
    let left = last.counts_until.saturating_sub(now).max(0);

    let mut packet = PacketWriter::new(STANDING);
    packet.write_bool(before.next().is_some_and(|before| before.counts_until > 0));
    packet.write_bool(last.counts_until >= now);
    packet.write_string(&step.kind)?;
    packet.write_i32(step.hours);
    packet.write_i32(30);
    packet.write_string(if last.reason.is_empty() {
        "cfh.reason.EMPTY"
    } else {
        &last.reason
    })?;
    packet.write_string(&DateFormat::long(
        last.counts_until.saturating_sub(days),
        timezone,
    ))?;
    packet.write_i32(i32::try_from(left.saturating_add(3599).div_euclid(3600)).unwrap_or(i32::MAX));
    packet.write_string(&next.kind)?;
    packet.write_i32(next.hours);
    packet.write_i32(30);
    packet.write_bool(last.is_mute);
    packet.write_string(&if last.trade_locked_until > 0 {
        DateFormat::long(last.trade_locked_until, timezone)
    } else {
        String::new()
    })?;
    Packet::seal(packet)
}

/// Nothing was done to somebody that still counts.
fn clean(clock: Clock<'_>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(STANDING);
    packet.write_bool(false);
    packet.write_bool(false);
    packet.write_string("ALERT")?;
    packet.write_i32(0);
    packet.write_i32(30);
    packet.write_string("cfh.reason.EMPTY")?;
    packet.write_string(&DateFormat::long(clock.now, clock.timezone))?;
    packet.write_i32(0);
    packet.write_string("ALERT")?;
    packet.write_i32(0);
    packet.write_i32(30);
    packet.write_bool(false);
    packet.write_string("")?;
    Packet::seal(packet)
}
