//! What people may do in forums, and what they are told of it.

use octane_protocol::{Packet, WriteError};

use super::super::{Guild, affairs::tie};
use super::packet;
use super::{Condition, PER_PAGE, Post, RECENT, Reach, Reader, Rules, Thread, Totals};
use crate::room::estate::packet::notice;
use crate::store::{Store, StoreError};

/// How many posts somebody may want to see at once.
const MOST_POSTS: i32 = 50;
/// How far down the threads of a forum anybody looks.
const LAST_THREAD: i32 = 1000;
/// How long a text and a subject have to be more than.
const TOO_SHORT: usize = 10;
/// How long a text may be, as a client counts.
const LONGEST_TEXT: usize = 4000;
/// How long a subject may be, likewise.
const LONGEST_SUBJECT: usize = 120;

/// Something is asked that makes no sense.
const NONSENSE: i32 = 400;
/// They are not in the group.
const STRANGER: i32 = 401;
/// They may not.
const FORBIDDEN: i32 = 403;
/// There is no such thing.
const MISSING: i32 = 404;
/// Something went wrong.
pub const FAILED: i32 = 500;

/// They may not read this. It is a notice, like those below.
const DENIED: &str = "forums.error.access_denied";

/// What somebody is told about a forum, one after the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// That it cannot be, with the number that says why.
    Fault(i32),
    /// A notice the client has the words for.
    Notice(&'static str),
    /// The forum itself.
    Forum(Box<Guild>, Totals, Reader),
    /// Some of the forums of a kind.
    Forums {
        /// Which kind.
        kind: i32,
        /// How many there are.
        count: i32,
        /// How many come before these.
        from: i32,
        /// These.
        forums: Vec<(Guild, Totals)>,
    },
    /// Some of the threads of a group.
    Threads(i32, i32, Vec<Thread>),
    /// A thread that is new.
    Started(Thread),
    /// A thread as it is now.
    Thread(Thread),
    /// Some of what is written in the thread of a group, after so much else.
    Posts((i32, i32), i32, Vec<Post>),
    /// Something new in it.
    Posted((i32, i32), Post),
    /// Something in it as it is now.
    Post((i32, i32), Post),
    /// In how many forums something is unread.
    Unread(i32),
    /// That something was written, which is for whoever has the room of the group.
    ToOwner(Box<Guild>),
}

impl Told {
    /// What a client is told of it. `now` is in seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when it does not fit.
    pub fn packet(&self, now: i64) -> Result<Packet, WriteError> {
        match self {
            Self::Fault(number) => packet::fault(*number),
            Self::Notice(name) => notice(name),
            Self::Forum(guild, totals, reader) => packet::forum(guild, totals, *reader, now),
            Self::Forums {
                kind,
                count,
                from,
                forums,
            } => packet::forums(*kind, *count, *from, forums, now),
            Self::Threads(guild, from, threads) => packet::threads(*guild, *from, threads, now),
            Self::Started(thread) => packet::started(thread, now),
            Self::Thread(thread) => packet::thread_changed(thread, now),
            Self::Posts(at, from, posts) => packet::posts(*at, *from, posts, now),
            Self::Posted(at, post) => packet::posted(*at, post, now),
            Self::Post(at, post) => packet::post_changed(*at, post, now),
            Self::Unread(count) => packet::unread(*count),
            Self::ToOwner(guild) => packet::written(guild),
        }
    }
}

/// Whoever asks something about a forum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asker {
    /// Who.
    pub user: i32,
    /// Whether they are staff.
    pub is_staff: bool,
}

/// How far somebody has read a forum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Read {
    /// Which group's.
    pub guild: i32,
    /// The last they have seen that was written there.
    pub last: i32,
    /// Whether they are done with all of it.
    pub is_all: bool,
}

type Answer = Result<Vec<Told>, StoreError>;
/// What was looked up, or why it is of no use.
type Lookup<T> = Result<Result<T, i32>, StoreError>;

/// Goes on with what was looked up, or says why not.
macro_rules! found {
    ($lookup:expr) => {
        match $lookup? {
            Ok(found) => found,
            Err(why_not) => return Ok(vec![Told::Fault(why_not)]),
        }
    };
}

fn reader(store: &dyn Store, guild: &Guild, by: Asker) -> Result<Reader, StoreError> {
    Ok(Reader {
        user: by.user,
        is_staff: by.is_staff,
        is_owner: guild.owner == by.user,
        tie: tie(store, guild.id, by.user)?.map(|member| member.tie),
    })
}

/// How much there is in a forum for somebody. Whoever may not read it is told of nothing in it.
fn totals(store: &dyn Store, guild: &Guild, reader: Reader) -> Result<Totals, StoreError> {
    if !reader.may_read(guild) {
        return Ok(Totals::default());
    }
    let seen = store.forum_seen(reader.user, guild.id)?;
    store.forum_totals(guild.id, reader, seen)
}

/// A forum as somebody sees it.
fn forum(store: &dyn Store, guild: Guild, reader: Reader) -> Result<Told, StoreError> {
    let totals = totals(store, &guild, reader)?;
    Ok(Told::Forum(Box::new(guild), totals, reader))
}

/// A group with one of its threads.
fn thread_of(store: &dyn Store, guild: i32, thread: i32) -> Lookup<(Guild, Thread)> {
    let (Some(found), Some(thread)) = (store.guild(guild)?, store.thread(thread, i64::MAX)?) else {
        return Ok(Err(MISSING));
    };
    Ok(if thread.guild == guild {
        Ok((found, thread))
    } else {
        Err(FORBIDDEN)
    })
}

/// Somebody opens a forum.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn open(store: &dyn Store, guild: i32, by: Asker, now: i64) -> Answer {
    if guild <= 0 {
        return Ok(vec![Told::Fault(NONSENSE)]);
    }
    let Some(guild) = store.guild(guild)?.filter(|guild| guild.has_forum) else {
        return Ok(Vec::new());
    };
    let reader = reader(store, &guild, by)?;
    let (id, may) = (guild.id, reader.may_read(&guild));
    let told = forum(store, guild, reader)?;
    if may {
        store.visit_forum(by.user, id, now)?;
    }
    Ok(vec![told])
}

/// Somebody looks through the forums of a kind: those in which much is written, those many are in, or
/// those of the groups they are in.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn list(store: &dyn Store, kind: i32, from: i32, by: Asker, now: i64) -> Answer {
    let since = now.saturating_sub(RECENT);
    let ids = match kind {
        0 => store.active_forums(since)?,
        1 => store.visited_forums(since)?,
        2 => store.forums_of(by.user)?,
        _ => return Ok(Vec::new()),
    };
    let guilds = store.guilds(&ids)?;
    let count = i32::try_from(guilds.len()).unwrap_or(i32::MAX);
    let skipped = usize::try_from(from).unwrap_or(0);
    let most = usize::try_from(PER_PAGE).unwrap_or(0);
    let mut forums = Vec::new();
    for guild in guilds.into_iter().skip(skipped).take(most) {
        let reader = reader(store, &guild, by)?;
        let totals = totals(store, &guild, reader)?;
        forums.push((guild, totals));
    }
    Ok(vec![Told::Forums {
        kind,
        count,
        from,
        forums,
    }])
}

/// Somebody looks through the threads of a forum. The emulator does not mind if it is switched off.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn threads(store: &dyn Store, guild: i32, from: i32, by: Asker) -> Answer {
    if guild <= 0 || !(0..=LAST_THREAD).contains(&from) {
        return Ok(vec![Told::Fault(NONSENSE)]);
    }
    let Some(guild) = store.guild(guild)? else {
        return Ok(vec![Told::Fault(MISSING)]);
    };
    let reader = reader(store, &guild, by)?;
    if !reader.may_read(&guild) {
        return Ok(vec![Told::Notice(DENIED)]);
    }
    let threads = listed(store, guild.id, from, reader)?;
    Ok(vec![forum(store, guild, reader)?, threads])
}

fn listed(store: &dyn Store, guild: i32, from: i32, reader: Reader) -> Result<Told, StoreError> {
    let seen = store.forum_seen(reader.user, guild)?;
    let threads = store.threads(guild, reader, from, seen)?;
    Ok(Told::Threads(guild, from, threads))
}

/// Somebody follows a link to a thread. If they may not see it they are told nothing.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn thread(store: &dyn Store, guild: i32, thread: i32, by: Asker) -> Answer {
    let Ok((guild, thread)) = thread_of(store, guild, thread)? else {
        return Ok(Vec::new());
    };
    let reader = reader(store, &guild, by)?;
    if guild.has_forum && reader.may_read(&guild) && reader.sees(thread.condition) {
        Ok(vec![as_seen(store, thread, reader)?])
    } else {
        Ok(Vec::new())
    }
}

/// A thread as it is now, with how much of it somebody has not read.
fn as_seen(store: &dyn Store, thread: Thread, reader: Reader) -> Result<Told, StoreError> {
    let seen = store.forum_seen(reader.user, thread.guild)?;
    let known = store.thread(thread.id, seen)?;
    Ok(Told::Thread(known.unwrap_or(thread)))
}

/// Somebody reads a thread.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn posts(
    store: &dyn Store,
    (guild, thread): (i32, i32),
    from: i32,
    most: i32,
    by: Asker,
) -> Answer {
    if guild <= 0 || thread <= 0 || from < 0 || !(1..=MOST_POSTS).contains(&most) {
        return Ok(vec![Told::Fault(NONSENSE)]);
    }
    let known = store.guild(guild)?;
    if known.is_none_or(|guild| !guild.has_forum) {
        return Ok(vec![Told::Fault(MISSING)]);
    }
    let (guild, thread) = found!(thread_of(store, guild, thread));
    let reader = reader(store, &guild, by)?;
    if !reader.may_read(&guild) || !reader.sees(thread.condition) {
        return Ok(vec![Told::Notice(DENIED)]);
    }
    let mut posts = store.posts(thread.id, from, most)?;
    for post in &mut posts {
        // What is hidden keeps its place, but nobody reads it.
        if !reader.sees(post.condition) {
            post.text.clear();
        }
    }
    let posts = Told::Posts((guild.id, thread.id), from, posts);
    Ok(vec![posts, forum(store, guild, reader)?])
}

/// Somebody writes something: a new thread when there is no number of one.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn write(
    store: &dyn Store,
    (guild, thread): (i32, i32),
    subject: &str,
    text: &str,
    by: Asker,
    now: i64,
) -> Answer {
    let fault = |number| Ok(vec![Told::Fault(number)]);
    if guild <= 0 || thread < 0 {
        return fault(NONSENSE);
    }
    let Some(guild) = store.guild(guild)? else {
        return fault(MISSING);
    };
    let is_new = thread == 0;
    let fits = |text: &str, most| (TOO_SHORT + 1..=most).contains(&text.encode_utf16().count());
    if !fits(text, LONGEST_TEXT) || is_new && !fits(subject, LONGEST_SUBJECT) {
        return fault(NONSENSE);
    }
    let reader = reader(store, &guild, by)?;
    if !guild.has_forum || !reader.may_read(&guild) {
        return fault(FORBIDDEN);
    }
    if is_new {
        if !reader.is_within(guild.rules.start) {
            return fault(FORBIDDEN);
        }
        let id = store.start_thread(guild.id, by.user, subject, text, now)?;
        let Some(thread) = store.thread(id, i64::MAX)? else {
            return fault(FAILED);
        };
        return Ok(vec![Told::Started(thread), Told::ToOwner(Box::new(guild))]);
    }
    let (guild, thread) = found!(thread_of(store, guild.id, thread));
    if !reader.sees(thread.condition)
        || thread.is_locked && !reader.may_moderate(&guild)
        || !reader.is_within(guild.rules.post)
    {
        return fault(FORBIDDEN);
    }
    let id = store.write_post(thread.id, by.user, text, now)?;
    let Some(post) = store.post(thread.id, id)? else {
        return fault(FAILED);
    };
    Ok(vec![
        Told::Posted((guild.id, thread.id), post),
        Told::ToOwner(Box::new(guild)),
    ])
}

/// Why somebody may not make something in a forum be like this that is like that.
fn why_not_moderate(
    guild: &Guild,
    reader: Reader,
    is: Condition,
    wanted: Condition,
) -> Option<i32> {
    // Only staff may hide something as staff, or show it again when staff have hidden it.
    let is_for_staff = [is, wanted].contains(&Condition::HiddenByStaff);
    (!reader.may_moderate(guild) || is_for_staff && !reader.is_staff).then_some(FORBIDDEN)
}

/// Somebody hides something that was written, or shows it again.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn moderate_post(
    store: &dyn Store,
    (guild, thread): (i32, i32),
    post: i32,
    wanted: i32,
    by: Asker,
) -> Answer {
    let Some(wanted) = Condition::wanted(wanted).filter(|_| guild > 0 && thread > 0 && post > 0)
    else {
        return Ok(vec![Told::Fault(NONSENSE)]);
    };
    let (guild, thread) = found!(thread_of(store, guild, thread));
    let Some(mut post) = store.post(thread.id, post)? else {
        return Ok(vec![Told::Fault(MISSING)]);
    };
    let reader = reader(store, &guild, by)?;
    let why_not = if reader.tie.is_none() && !reader.is_staff {
        Some(STRANGER)
    } else {
        why_not_moderate(&guild, reader, post.condition, wanted)
    };
    if let Some(why_not) = why_not {
        return Ok(vec![Told::Fault(why_not)]);
    }
    store.set_post(post.id, wanted, by.user)?;
    post = store.post(thread.id, post.id)?.unwrap_or(post);
    let notice = if wanted == Condition::Restored {
        "forums.message.restored"
    } else {
        "forums.message.hidden"
    };
    Ok(vec![
        Told::Post((guild.id, thread.id), post),
        Told::Notice(notice),
    ])
}

/// Somebody hides a thread, or shows it again.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn moderate_thread(
    store: &dyn Store,
    (guild, thread): (i32, i32),
    wanted: i32,
    by: Asker,
) -> Answer {
    let Some(wanted) = Condition::wanted(wanted).filter(|_| guild > 0 && thread > 0) else {
        return Ok(vec![Told::Fault(NONSENSE)]);
    };
    let (guild, mut thread) = found!(thread_of(store, guild, thread));
    let reader = reader(store, &guild, by)?;
    let why_not = if reader.tie.is_none() && !reader.is_staff && !reader.is_owner {
        Some(STRANGER)
    } else {
        why_not_moderate(&guild, reader, thread.condition, wanted)
    };
    if let Some(why_not) = why_not {
        return Ok(vec![Told::Fault(why_not)]);
    }
    thread.condition = wanted;
    thread.admin.0 = by.user;
    store.set_thread(&thread)?;
    let notice = if wanted == Condition::Restored {
        "forums.thread.restored"
    } else {
        "forums.thread.hidden"
    };
    Ok(vec![Told::Notice(notice), as_seen(store, thread, reader)?])
}

/// Somebody pins or locks a thread, or neither.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn arrange(
    store: &dyn Store,
    (guild, thread): (i32, i32),
    is_pinned: bool,
    is_locked: bool,
    by: Asker,
) -> Answer {
    if guild <= 0 || thread <= 0 {
        return Ok(vec![Told::Fault(NONSENSE)]);
    }
    let (guild, mut thread) = found!(thread_of(store, guild, thread));
    let reader = reader(store, &guild, by)?;
    if !reader.is_in() && !reader.is_staff {
        return Ok(vec![Told::Fault(STRANGER)]);
    }
    let runs = reader.is_owner || reader.tie.is_some_and(super::super::Tie::runs);
    let may = match guild.rules.moderate {
        Reach::Owner => reader.is_owner,
        Reach::Admins => runs,
        Reach::Everyone | Reach::Members => true,
    };
    if !may && !reader.is_staff {
        return Ok(vec![Told::Fault(FORBIDDEN)]);
    }
    let mut told = Vec::new();
    let is_moved = thread.is_pinned != is_pinned;
    if is_moved {
        told.push(Told::Notice(if is_pinned {
            "forums.thread.pinned"
        } else {
            "forums.thread.unpinned"
        }));
    }
    if thread.is_locked != is_locked {
        told.push(Told::Notice(if is_locked {
            "forums.thread.locked"
        } else {
            "forums.thread.unlocked"
        }));
    }
    thread.is_pinned = is_pinned;
    thread.is_locked = is_locked;
    store.set_thread(&thread)?;
    told.push(as_seen(store, thread, reader)?);
    if is_moved {
        told.push(listed(store, guild.id, 0, reader)?);
    }
    Ok(told)
}

/// Whose group it is says who may do what in its forum.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn set_rules(store: &dyn Store, guild: i32, rules: [i32; 4], by: Asker) -> Answer {
    let Some(rules) = Rules::numbered(rules).filter(|_| guild > 0) else {
        return Ok(vec![Told::Fault(NONSENSE)]);
    };
    let Some(mut guild) = store.guild(guild)? else {
        return Ok(vec![Told::Fault(MISSING)]);
    };
    if guild.owner != by.user {
        return Ok(vec![Told::Fault(FORBIDDEN)]);
    }
    guild.rules = rules;
    store.set_guild(&guild)?;
    let reader = reader(store, &guild, by)?;
    Ok(vec![
        Told::Notice("forums.forum_settings_updated"),
        forum(store, guild, reader)?,
    ])
}

/// Somebody has read forums until something that was written there, or all of them where they say so. What is not in the
/// forum they name counts as all of it. They are told nothing.
///
/// # Errors
///
/// [`StoreError`] when the database does not take it.
pub fn mark_read(store: &dyn Store, read: &[Read], by: Asker, now: i64) -> Answer {
    for read in read {
        let guild = store.guild(read.guild)?;
        let Some(guild) = guild.filter(|guild| guild.has_forum) else {
            continue;
        };
        if reader(store, &guild, by)?.may_read(&guild) {
            let last = (!read.is_all && read.last > 0)
                .then(|| store.written_at(guild.id, read.last))
                .transpose()?;
            store.read_forum(by.user, guild.id, last.flatten().unwrap_or(now))?;
        }
    }
    Ok(Vec::new())
}

/// Somebody wants to know in how many of their forums something is unread.
///
/// # Errors
///
/// [`StoreError`] when the database cannot say.
pub fn unread(store: &dyn Store, by: Asker) -> Answer {
    Ok(vec![Told::Unread(
        store.unread_forums(by.user, by.is_staff)?,
    )])
}
