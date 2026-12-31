//! The questions about forums, answered from memory.

use octane_server::guild::Guild;
use octane_server::guild::forum::records::ForumRecords;
use octane_server::guild::forum::{Condition, Last, Post, Reach, Reader, Thread, Totals};
use octane_server::store::StoreError;

use crate::memory::{Memory, Tables};

fn count<T>(all: impl Iterator<Item = T>) -> i32 {
    i32::try_from(all.count()).unwrap()
}

fn posts(tables: &Tables, thread: i32) -> impl Iterator<Item = &Post> {
    let posts = tables.posts.range((thread, 0)..=(thread, i32::MAX));
    posts.map(|(_, post)| post)
}

fn called(user: i32) -> String {
    if user > 0 {
        format!("user-{user}")
    } else {
        String::new()
    }
}

fn last(post: &Post) -> Last {
    Last {
        id: post.id,
        user: post.user,
        name: post.name.clone(),
        at: post.at,
    }
}

/// A thread with what is known of it by what is written in it.
fn thread(tables: &Tables, thread: &Thread, seen: i64) -> Thread {
    Thread {
        posts: count(posts(tables, thread.id)),
        unread: count(posts(tables, thread.id).filter(|post| post.at > seen)),
        last: posts(tables, thread.id).last().map(last),
        ..thread.clone()
    }
}

/// Writes something down, and gives back its number.
fn write(tables: &mut Tables, thread: i32, user: i32, text: &str, now: i64) -> i32 {
    let id = tables.posts.values().map(|post| post.id).max().unwrap_or(0) + 1;
    let written = tables.written.entry(user).or_insert(0);
    *written += 1;
    let written = *written;
    let post = Post {
        id,
        place: count(posts(tables, thread)),
        user,
        name: format!("user-{user}"),
        figure: "hd-180-1".to_owned(),
        written,
        at: now,
        text: text.to_owned(),
        ..Post::default()
    };
    tables.posts.insert((thread, id), post);
    id
}

fn is_public(guild: &Guild) -> bool {
    guild.has_forum && guild.rules.read == Reach::Everyone
}

/// The groups of which this is true, those with the most first.
fn most(tables: &Tables, score: impl Fn(&Guild) -> Option<i32>) -> Vec<i32> {
    let mut found: Vec<(i32, i32)> = tables
        .guilds
        .values()
        .filter_map(|guild| Some((-score(guild)?, guild.id)))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, guild)| guild).collect()
}

impl ForumRecords for Memory {
    fn threads(
        &self,
        guild: i32,
        reader: Reader,
        from: i32,
        seen: i64,
    ) -> Result<Vec<Thread>, StoreError> {
        let tables = self.tables()?;
        let mut threads: Vec<Thread> = tables
            .threads
            .values()
            .filter(|thread| thread.guild == guild && reader.sees(thread.condition))
            .map(|found| thread(&tables, found, seen))
            .collect();
        threads.sort_by_key(|t| std::cmp::Reverse((t.is_pinned, t.updated, t.id)));
        let from = usize::try_from(from).unwrap();
        Ok(threads.into_iter().skip(from).take(20).collect())
    }

    fn thread(&self, id: i32, seen: i64) -> Result<Option<Thread>, StoreError> {
        let tables = self.tables()?;
        let found = tables.threads.get(&id);
        Ok(found.map(|found| thread(&tables, found, seen)))
    }

    fn start_thread(
        &self,
        guild: i32,
        user: i32,
        subject: &str,
        text: &str,
        now: i64,
    ) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        let id = tables.threads.keys().last().map_or(1, |last| last + 1);
        let thread = Thread {
            id,
            guild,
            opener: (user, format!("user-{user}")),
            subject: subject.to_owned(),
            started: now,
            updated: now,
            ..Thread::default()
        };
        tables.threads.insert(id, thread);
        write(&mut tables, id, user, text, now);
        Ok(id)
    }

    fn write_post(&self, thread: i32, user: i32, text: &str, now: i64) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        tables.threads.get_mut(&thread).unwrap().updated = now;
        Ok(write(&mut tables, thread, user, text, now))
    }

    fn set_thread(&self, thread: &Thread) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let mut thread = thread.clone();
        thread.admin.1 = called(thread.admin.0);
        tables.threads.insert(thread.id, thread);
        Ok(())
    }

    fn posts(&self, thread: i32, from: i32, most: i32) -> Result<Vec<Post>, StoreError> {
        let tables = self.tables()?;
        let (from, most) = (
            usize::try_from(from).unwrap(),
            usize::try_from(most).unwrap(),
        );
        Ok(posts(&tables, thread)
            .skip(from)
            .take(most)
            .cloned()
            .collect())
    }

    fn post(&self, thread: i32, id: i32) -> Result<Option<Post>, StoreError> {
        Ok(self.tables()?.posts.get(&(thread, id)).cloned())
    }

    fn set_post(&self, id: i32, condition: Condition, by: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let post = tables.posts.values_mut().find(|post| post.id == id);
        let post = post.unwrap();
        post.condition = condition;
        post.admin = (by, format!("user-{by}"));
        Ok(())
    }

    fn forum_totals(&self, guild: i32, reader: Reader, seen: i64) -> Result<Totals, StoreError> {
        let tables = self.tables()?;
        let threads = tables.threads.values();
        let threads = threads.filter(|t| t.guild == guild && reader.sees(t.condition));
        let threads: Vec<Thread> = threads.map(|t| thread(&tables, t, seen)).collect();
        Ok(Totals {
            threads: count(threads.iter()),
            posts: threads.iter().map(|thread| thread.posts).sum(),
            unread: threads.iter().map(|thread| thread.unread).sum(),
            last: threads
                .into_iter()
                .filter_map(|thread| thread.last)
                .max_by_key(|last| (last.at, last.id)),
        })
    }

    fn forum_seen(&self, user: i32, guild: i32) -> Result<i64, StoreError> {
        let tables = self.tables()?;
        Ok(tables.forums_seen.get(&(user, guild)).copied().unwrap_or(0))
    }

    fn visit_forum(&self, user: i32, guild: i32, now: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.forums_visited.insert((user, guild), now);
        Ok(())
    }

    fn read_forum(&self, user: i32, guild: i32, until: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let seen = tables.forums_seen.entry((user, guild)).or_insert(until);
        *seen = until.max(*seen);
        Ok(())
    }

    fn written_at(&self, guild: i32, post: i32) -> Result<Option<i64>, StoreError> {
        let tables = self.tables()?;
        let found = tables.posts.iter().find(|((thread, id), _)| {
            *id == post && tables.threads.get(thread).is_some_and(|t| t.guild == guild)
        });
        Ok(found.map(|(_, post)| post.at))
    }

    fn active_forums(&self, since: i64) -> Result<Vec<i32>, StoreError> {
        let slow = self.tables()?.slow_to_count_posts;
        std::thread::sleep(slow);
        let tables = self.tables()?;
        Ok(most(&tables, |guild| {
            let threads = tables.threads.values();
            let shown = threads.filter(|thread| {
                let is_shown = [Condition::Open, Condition::Restored].contains(&thread.condition);
                thread.guild == guild.id && is_shown
            });
            let new =
                |thread: &Thread| count(posts(&tables, thread.id).filter(|post| post.at > since));
            let new: i32 = shown.map(new).sum();
            (is_public(guild) && new > 0).then_some(new)
        }))
    }

    fn visited_forums(&self, since: i64) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        Ok(most(&tables, |guild| {
            let seen = tables.forums_visited.iter();
            let visits = count(seen.filter(|&(&(_, of), &at)| of == guild.id && at > since));
            (visits > 0 && is_public(guild)).then_some(visits)
        }))
    }

    fn forums_of(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        let tables = self.tables()?;
        Ok(most(&tables, |guild| {
            let is_in = tables.ties.get(&(guild.id, user));
            let is_in = is_in.is_some_and(|(tie, _)| tie.rank().is_some());
            (guild.has_forum && is_in).then_some(0)
        }))
    }

    fn unread_forums(&self, user: i32, is_staff: bool) -> Result<i32, StoreError> {
        let mut unread = 0;
        for guild in self.forums_of(user)? {
            let seen = self.forum_seen(user, guild)?;
            let tie = self.tables()?.ties.get(&(guild, user)).map(|(tie, _)| *tie);
            let known = self.tables()?.guilds[&guild].clone();
            let reader = Reader {
                user,
                is_staff,
                is_owner: known.owner == user,
                tie,
            };
            if !reader.may_read(&known) {
                continue;
            }
            unread += i32::from(self.forum_totals(guild, reader, seen)?.unread > 0);
        }
        Ok(unread)
    }
}
