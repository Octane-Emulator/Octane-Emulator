//! How many people have each badge, without counting them for everybody who looks.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::Owners;
use super::records::BadgeRecords;

/// How long a count is good for.
const GOOD_FOR: Duration = Duration::from_secs(60);

/// A count, and when it was made.
type Count = (Instant, Arc<Owners>);

/// The last count there was.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tally(Arc<Mutex<Option<Count>>>);

impl Tally {
    /// How many people have each badge, or had it a moment ago. Only the first count is waited for: while there is a later
    /// one going on, whoever else asks is told what there was before. So is everybody for a while when nobody can count.
    pub(crate) fn owners(&self, store: &(impl BadgeRecords + ?Sized)) -> Arc<Owners> {
        let mut last = self.last();
        let Some((at, before)) = &mut *last else {
            let owners = count(store).unwrap_or_default();
            *last = Some((Instant::now(), Arc::clone(&owners)));
            return owners;
        };
        let before = Arc::clone(before);
        if at.elapsed() < GOOD_FOR {
            return before;
        }
        *at = Instant::now();
        drop(last);
        let Some(owners) = count(store) else {
            return before;
        };
        *self.last() = Some((Instant::now(), Arc::clone(&owners)));
        owners
    }

    fn last(&self) -> MutexGuard<'_, Option<Count>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn count(store: &(impl BadgeRecords + ?Sized)) -> Option<Arc<Owners>> {
    match store.badge_owners() {
        Ok(owners) => Some(Arc::new(owners)),
        Err(error) => {
            tracing::error!(%error, "nobody knows how many have which badge");
            None
        }
    }
}
