//! What was said once, so that it is not listened to again.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

/// The most there is to remember. Strangers may decide how much that is.
const MOST: usize = 100_000;

/// What has been heard a short while ago, and when.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    known: HashSet<Arc<str>>,
    in_turn: VecDeque<(i64, Arc<str>)>,
}

impl Heard {
    /// Whether this has not been heard for as long as it is remembered. It has been from now on.
    pub(crate) fn is_new(&mut self, what: String, now: i64, remembered: i64) -> bool {
        while let Some((at, first)) = self.in_turn.front()
            && (now.saturating_sub(*at) >= remembered || self.in_turn.len() >= MOST)
        {
            self.known.remove(first);
            self.in_turn.pop_front();
        }
        let what: Arc<str> = what.into();
        let is_new = self.known.insert(Arc::clone(&what));
        if is_new {
            self.in_turn.push_back((now, what));
        }
        is_new
    }
}
