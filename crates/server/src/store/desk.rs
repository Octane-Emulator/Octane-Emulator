//! The people who go and look things up, so that nobody else has to wait.
//!
//! Every question to the database is asked here, on one of a few threads of its own, and its answer
//! goes to the hotel as a [`Message`] like any other. Questions with the same key are answered in
//! the order they were asked, so what is written about a user last is what stands; those with
//! different keys do not wait for each other, as far as there are threads.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{Builder, JoinHandle};

use super::{Store, StoreError};
use crate::hotel::Message;

type Errand = Box<dyn FnOnce(&dyn Store) + Send>;

/// The threads that ask the [`Store`]. Dropping it waits for what has been asked.
#[derive(Debug)]
pub struct Desk {
    clerks: Vec<Clerk>,
    inbox: Sender<Message>,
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
        let clerks = (0..clerks.max(1))
            .map(|number| {
                let (errands, waiting) = channel();
                let store = Arc::clone(store);
                let thread = Builder::new()
                    .name(format!("clerk-{number}"))
                    .spawn(move || work(&waiting, &*store))?;
                Ok(Clerk { errands, thread })
            })
            .collect::<std::io::Result<_>>()?;
        Ok(Self { clerks, inbox })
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
            Box::new(move |store| {
                let answer = catch_unwind(AssertUnwindSafe(|| question(store)))
                    .unwrap_or(Err(StoreError::Panicked));
                // Nobody is left to hear it when the hotel has closed.
                drop(inbox.send(into_message(answer)));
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
            Box::new(move |store| {
                let outcome = catch_unwind(AssertUnwindSafe(|| note(store)))
                    .unwrap_or(Err(StoreError::Panicked));
                if let Err(error) = outcome {
                    tracing::error!(what, %error, "could not be written down");
                }
            }),
        );
    }

    fn hand_over(&self, key: u64, errand: Errand) {
        let count = u64::try_from(self.clerks.len()).unwrap_or(1).max(1);
        let clerk = usize::try_from(key % count)
            .ok()
            .and_then(|clerk| self.clerks.get(clerk));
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

fn work(waiting: &Receiver<Errand>, store: &dyn Store) {
    while let Ok(errand) = waiting.recv() {
        errand(store);
    }
}
