//! The people who go and look things up, so that nobody else has to wait.
//!
//! Every question to the database is asked here, on one of a few threads of its own, and its answer
//! goes to the hotel as a [`Message`] like any other. Questions with the same key are answered in
//! the order they were asked, so what is written about a user last is what stands; those with
//! different keys do not wait for each other, as far as there are threads.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use tracing::Span;

use super::change::{Change, Sheet};
use super::{Store, StoreError};
use crate::hotel::Message;

/// How many errands that came to nothing are remembered.
const REMEMBERED: usize = 64;

/// The key of a clerk who does nothing else, if there is more than one: nobody who asks by another key waits for what is
/// asked by this one.
pub const ALONE: u64 = u64::MAX;

type Work = Box<dyn FnOnce(&dyn Store) -> Option<&'static str> + Send>;

/// Something to be done, and what to call it if nothing comes of it.
struct Errand {
    number: u64,
    what: &'static str,
    work: Work,
    /// What was going on when it was given, so that whatever is reported of it says so.
    about: Span,
}

/// What the threads have done so far.
#[derive(Debug, Clone, Default)]
pub struct Errands {
    /// How many errands there were.
    pub given: u64,
    /// How many are done.
    pub done: u64,
    /// How many came to nothing.
    pub failed: u64,
    /// How many threads are on one.
    pub running: usize,
    /// How many wait for a thread.
    pub waiting: usize,
    /// The most that ever waited.
    pub most_waiting: usize,
    /// How long all of them took together.
    pub took: Duration,
    /// How long the longest took.
    pub longest: Duration,
    /// Those that came to nothing last, the latest first.
    pub failures: VecDeque<Failure>,
}

/// An errand that came to nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// Which it was, counted from 1.
    pub number: u64,
    /// What it was for.
    pub what: &'static str,
    /// When it began.
    pub at: SystemTime,
    /// How long it took.
    pub took: Duration,
    /// What was wrong.
    pub problem: &'static str,
}

/// Where the threads write that down.
type Book = Arc<Mutex<Errands>>;

fn open(book: &Book) -> MutexGuard<'_, Errands> {
    book.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StoreError {
    /// What sort of thing is wrong, in one word.
    const fn sort(&self) -> &'static str {
        match self {
            Self::Database(_) => "Database",
            Self::Column { .. } => "Column",
            Self::Panicked => "Panicked",
        }
    }
}

/// The threads that ask the [`Store`]. Dropping it waits for what has been asked.
#[derive(Debug)]
pub struct Desk {
    clerks: Vec<Clerk>,
    inbox: Sender<Message>,
    book: Book,
    /// What changes in rooms and has not been written down, with the key it is written down by.
    sheet: Mutex<Option<(u64, Sheet)>>,
}

#[derive(Debug)]
struct Clerk {
    errands: Sender<Errand>,
    thread: JoinHandle<()>,
}

impl Desk {
    /// Opens a desk with this many clerks, whose answers go to `inbox`.
    ///
    /// # Errors
    ///
    /// When a thread cannot be started.
    pub fn open(
        clerks: usize,
        store: &Arc<dyn Store>,
        inbox: Sender<Message>,
    ) -> std::io::Result<Self> {
        let book = Book::default();
        let clerks = (0..clerks.max(1))
            .map(|number| {
                let (errands, waiting) = channel();
                let store = Arc::clone(store);
                let book = Arc::clone(&book);
                let thread = Builder::new()
                    .name(format!("clerk-{number}"))
                    .spawn(move || work(&waiting, &*store, &book))?;
                Ok(Clerk { errands, thread })
            })
            .collect::<std::io::Result<_>>()?;
        Ok(Self {
            clerks,
            inbox,
            book,
            sheet: Mutex::default(),
        })
    }

    /// What has been done here so far.
    #[must_use]
    pub fn errands(&self) -> Errands {
        open(&self.book).clone()
    }

    /// Asks the store something, and sends the hotel what `into_message` makes of the answer.
    ///
    /// There is always an answer: a question that panics is answered with
    /// [`StoreError::Panicked`].
    pub fn ask<T: 'static>(
        &self,
        key: u64,
        question: impl FnOnce(&dyn Store) -> Result<T, StoreError> + Send + 'static,
        into_message: impl FnOnce(Result<T, StoreError>) -> Message + Send + 'static,
    ) {
        let inbox = self.inbox.clone();
        self.hand_over(
            key,
            "question",
            Box::new(move |store| {
                let answer = catch_unwind(AssertUnwindSafe(|| question(store)))
                    .unwrap_or(Err(StoreError::Panicked));
                let problem = answer.as_ref().err().map(StoreError::sort);
                // Nobody is left to hear it when the hotel has closed.
                drop(inbox.send(into_message(answer).about(&Span::current())));
                problem
            }),
        );
    }

    /// Has the store take something down. That it could not is reported, and nothing waits for it.
    pub fn note(
        &self,
        key: u64,
        what: &'static str,
        note: impl FnOnce(&dyn Store) -> Result<(), StoreError> + Send + 'static,
    ) {
        self.hand_over(
            key,
            what,
            Box::new(move |store| {
                let outcome = catch_unwind(AssertUnwindSafe(|| note(store)))
                    .unwrap_or(Err(StoreError::Panicked));
                let error = outcome.err()?;
                tracing::error!(what, %error, "could not be written down");
                Some(error.sort())
            }),
        );
    }

    /// Has the store take down how something is now. If it has not come yet to how it was before, it leaves that out, and what
    /// has changed meanwhile is written down together. So the store is never further behind than there are things that change,
    /// however often they do.
    ///
    /// Whatever else is asked or noted by the same key still finds everything that was noted before it, and nothing of what
    /// comes after.
    pub fn note_change(&self, key: u64, what: &'static str, change: Change) {
        let mut change = change;
        if let Some((of, sheet)) = &*self.sheet()
            && *of == key
        {
            match sheet.add(change) {
                Ok(()) => return,
                Err(back) => change = back,
            }
        }
        let sheet = Sheet::default();
        if let Err(alone) = sheet.add(change) {
            self.note(key, what, move |store| store.keep_up(vec![alone]));
            return;
        }
        let taken = sheet.clone();
        self.note(key, what, move |store| store.keep_up(taken.take()));
        *self.sheet() = Some((key, sheet));
    }

    fn sheet(&self) -> MutexGuard<'_, Option<(u64, Sheet)>> {
        self.sheet.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn hand_over(&self, key: u64, what: &'static str, work: Work) {
        // What changes from now on is to be written down after this.
        self.sheet().take_if(|(of, _)| *of == key);
        let mut book = open(&self.book);
        book.given = book.given.saturating_add(1);
        book.waiting = book.waiting.saturating_add(1);
        book.most_waiting = book.most_waiting.max(book.waiting);
        let number = book.given;
        drop(book);
        let about = Span::current();
        let errand = Errand {
            number,
            what,
            work,
            about,
        };
        let others = self.clerks.len().saturating_sub(1).max(1);
        let clerk = if key == ALONE {
            self.clerks.last()
        } else {
            let count = u64::try_from(others).unwrap_or(1);
            let clerk = usize::try_from(key % count).ok();
            clerk.and_then(|clerk| self.clerks.get(clerk))
        };
        // A clerk goes only when the desk does.
        if clerk.is_none_or(|clerk| clerk.errands.send(errand).is_err()) {
            tracing::error!("there is nobody at the desk");
        }
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        // All are told first and waited for afterwards, so that they finish side by side.
        let threads: Vec<_> = self.clerks.drain(..).map(|clerk| clerk.thread).collect();
        for thread in threads {
            if thread.join().is_err() {
                tracing::error!("a clerk panicked");
            }
        }
    }
}

fn work(waiting: &Receiver<Errand>, store: &dyn Store, book: &Book) {
    while let Ok(errand) = waiting.recv() {
        let Errand {
            number,
            what,
            work,
            about,
        } = errand;
        {
            let mut book = open(book);
            book.waiting = book.waiting.saturating_sub(1);
            book.running = book.running.saturating_add(1);
        }
        let (at, began) = (SystemTime::now(), Instant::now());
        let problem = about.in_scope(|| work(store));
        let took = began.elapsed();
        let mut book = open(book);
        book.running = book.running.saturating_sub(1);
        book.took = book.took.saturating_add(took);
        book.longest = book.longest.max(took);
        let Some(problem) = problem else {
            book.done = book.done.saturating_add(1);
            continue;
        };
        book.failed = book.failed.saturating_add(1);
        book.failures.push_front(Failure {
            number,
            what,
            at,
            took,
            problem,
        });
        book.failures.truncate(REMEMBERED);
    }
}
