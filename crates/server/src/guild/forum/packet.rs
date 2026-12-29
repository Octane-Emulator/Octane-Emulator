//! What a client is told about forums. `now` is in seconds since 1970, as clients are told how long ago something was.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::super::Guild;
use super::{Last, Post, Reach, Reader, Thread, Totals};

const POST_CHANGED: Header = Header::new(324);
const POSTS: Header = Header::new(509);
const FAULT: Header = Header::new(1004);
const THREADS: Header = Header::new(1073);
const WRITTEN: Header = Header::new(1634);
const STARTED: Header = Header::new(1862);
const POSTED: Header = Header::new(2049);
const UNREAD: Header = Header::new(2379);
const THREAD_CHANGED: Header = Header::new(2528);
const LISTED: Header = Header::new(3001);
const FORUM: Header = Header::new(3011);

/// How many seconds before `now` something was.
fn since(now: i64, at: i64) -> i32 {
    i32::try_from(now.saturating_sub(at)).unwrap_or(0)
}

/// Something about a forum could not be done, with the number that says why.
///
/// # Errors
///
/// None: the packet always fits.
pub fn fault(number: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FAULT);
    packet.write_i32(0);
    packet.write_i32(number);
    packet.write_string("")?;
    Packet::seal(packet)
}

fn sum_up(
    packet: &mut PacketWriter,
    guild: &Guild,
    totals: &Totals,
    now: i64,
) -> Result<(), WriteError> {
    packet.write_i32(guild.id);
    packet.write_string(&guild.name)?;
    packet.write_string(&guild.description)?;
    packet.write_string(&guild.badge)?;
    packet.write_i32(totals.threads);
    // How it is rated.
    packet.write_i32(0);
    packet.write_i32(totals.posts);
    packet.write_i32(totals.unread);
    if let Some(last) = &totals.last {
        packet.write_i32(last.id);
        packet.write_i32(last.user);
        packet.write_string(&last.name)?;
        packet.write_i32(since(now, last.at));
    } else {
        packet.write_i32(-1);
        packet.write_i32(-1);
        packet.write_string("")?;
        packet.write_i32(0);
    }
    Ok(())
}

/// Why somebody may not do something, or nothing if they may. Whoever has only asked to be in the group is no member.
fn why_not(reader: Reader, reach: Reach) -> &'static str {
    match reach {
        _ if reader.is_staff || reader.is_owner => "",
        Reach::Members if !reader.is_in() => "not_member",
        Reach::Admins if !reader.tie.is_some_and(super::Tie::runs) => "not_admin",
        Reach::Owner => "not_owner",
        _ => "",
    }
}

/// A forum, and what somebody may do in it.
///
/// # Errors
///
/// [`WriteError`] when the group has something too long to send.
pub fn forum(
    guild: &Guild,
    totals: &Totals,
    reader: Reader,
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FORUM);
    sum_up(&mut packet, guild, totals, now)?;
    let rules = guild.rules;
    for reach in [rules.read, rules.post, rules.start, rules.moderate] {
        packet.write_i32(reach.number());
    }
    for reach in [rules.read, rules.post, rules.start, rules.moderate] {
        packet.write_string(why_not(reader, reach))?;
    }
    // Why they may not report anything.
    packet.write_string("")?;
    packet.write_bool(reader.is_owner);
    packet.write_bool(reader.is_staff);
    Packet::seal(packet)
}

/// Some of the forums there are, of `count` in all.
///
/// # Errors
///
/// [`WriteError`] when they do not fit.
pub fn forums(
    kind: i32,
    count: i32,
    from: i32,
    forums: &[(Guild, Totals)],
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LISTED);
    packet.write_i32(kind);
    packet.write_i32(count);
    packet.write_i32(from);
    packet.write_i32(i32::try_from(forums.len()).unwrap_or(i32::MAX));
    for (guild, totals) in forums {
        sum_up(&mut packet, guild, totals, now)?;
    }
    Packet::seal(packet)
}

fn write_thread(packet: &mut PacketWriter, thread: &Thread, now: i64) -> Result<(), WriteError> {
    let last = thread.last.as_ref();
    packet.write_i32(thread.id);
    packet.write_i32(thread.opener.0);
    packet.write_string(&thread.opener.1)?;
    packet.write_string(&thread.subject)?;
    packet.write_bool(thread.is_pinned);
    packet.write_bool(thread.is_locked);
    packet.write_i32(since(now, thread.started));
    packet.write_i32(thread.posts);
    packet.write_i32(thread.unread);
    packet.write_i32(last.map_or(0, |last| last.id));
    if let Some(Last { user, name, .. }) = last {
        packet.write_i32(*user);
        packet.write_string(name)?;
    } else {
        packet.write_i32(-1);
        packet.write_string("")?;
    }
    packet.write_i32(since(now, last.map_or(thread.updated, |last| last.at)));
    packet.write_u8(thread.condition.number());
    packet.write_i32(thread.admin.0);
    packet.write_string(&thread.admin.1)?;
    packet.write_i32(thread.id);
    Ok(())
}

/// Some of the threads of a forum.
///
/// # Errors
///
/// [`WriteError`] when they do not fit.
pub fn threads(guild: i32, from: i32, threads: &[Thread], now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(THREADS);
    packet.write_i32(guild);
    packet.write_i32(from);
    packet.write_i32(i32::try_from(threads.len()).unwrap_or(i32::MAX));
    for thread in threads {
        write_thread(&mut packet, thread, now)?;
    }
    Packet::seal(packet)
}

/// Somebody has started a thread.
///
/// # Errors
///
/// [`WriteError`] when it does not fit.
pub fn started(thread: &Thread, now: i64) -> Result<Packet, WriteError> {
    one_thread(STARTED, thread, now)
}

/// A thread as it is now.
///
/// # Errors
///
/// [`WriteError`] when it does not fit.
pub fn thread_changed(thread: &Thread, now: i64) -> Result<Packet, WriteError> {
    one_thread(THREAD_CHANGED, thread, now)
}

fn one_thread(header: Header, thread: &Thread, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(thread.guild);
    write_thread(&mut packet, thread, now)?;
    Packet::seal(packet)
}

fn write_post(packet: &mut PacketWriter, post: &Post, now: i64) -> Result<(), WriteError> {
    packet.write_i32(post.id);
    packet.write_i32(post.place);
    packet.write_i32(post.user);
    packet.write_string(&post.name)?;
    packet.write_string(&post.figure)?;
    packet.write_i32(since(now, post.at));
    packet.write_string(&post.text)?;
    packet.write_u8(post.condition.number());
    packet.write_i32(post.admin.0);
    packet.write_string(&post.admin.1)?;
    // How long ago it was moderated.
    packet.write_i32(0);
    packet.write_i32(post.written);
    Ok(())
}

/// Some of what is written in a thread.
///
/// # Errors
///
/// [`WriteError`] when it does not fit.
pub fn posts(
    (guild, thread): (i32, i32),
    from: i32,
    posts: &[Post],
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(POSTS);
    packet.write_i32(guild);
    packet.write_i32(thread);
    packet.write_i32(from);
    packet.write_i32(i32::try_from(posts.len()).unwrap_or(i32::MAX));
    for post in posts {
        write_post(&mut packet, post, now)?;
    }
    Packet::seal(packet)
}

/// Somebody has written something in a thread.
///
/// # Errors
///
/// [`WriteError`] when it does not fit.
pub fn posted(at: (i32, i32), post: &Post, now: i64) -> Result<Packet, WriteError> {
    one_post(POSTED, at, post, now)
}

/// Something that was written as it is now.
///
/// # Errors
///
/// [`WriteError`] when it does not fit.
pub fn post_changed(at: (i32, i32), post: &Post, now: i64) -> Result<Packet, WriteError> {
    one_post(POST_CHANGED, at, post, now)
}

fn one_post(
    header: Header,
    (guild, thread): (i32, i32),
    post: &Post,
    now: i64,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(header);
    packet.write_i32(guild);
    packet.write_i32(thread);
    write_post(&mut packet, post, now)?;
    Packet::seal(packet)
}

/// In how many forums something is that somebody has not read.
///
/// # Errors
///
/// None: the packet always fits.
pub fn unread(count: i32) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(UNREAD);
    packet.write_i32(count);
    Packet::seal(packet)
}

/// Something was written in the forum of the group of somebody's room.
///
/// # Errors
///
/// [`WriteError`] when the room has too long a name to send.
pub fn written(guild: &Guild) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WRITTEN);
    packet.write_i32(guild.room);
    packet.write_string(&guild.room_name)?;
    packet.write_i32(1);
    Packet::seal(packet)
}
