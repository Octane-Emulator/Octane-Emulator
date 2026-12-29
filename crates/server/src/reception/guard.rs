//! Knowing who asks for a page, for whoever answers it.

use std::fmt;
use std::sync::Arc;
use std::time::Instant;

use polaris_net::WebRequest;

use super::limiter::Limiter;
use super::records::Holder;
use super::token::{Pass, Seal};
use super::{Reception, unix_now};
use crate::navigator::trim;
use crate::store::{Store, StoreError};

/// Knows whoever the reception has let in.
#[derive(Clone)]
pub struct Guard {
    store: Arc<dyn Store>,
    admits: Arc<Seal>,
    limiter: Arc<Limiter>,
    since: Instant,
}

impl fmt::Debug for Guard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Guard")
    }
}

impl Reception {
    /// Somebody who knows whom it has let in, for the other pages.
    #[must_use]
    pub fn guard(&self) -> Guard {
        Guard {
            store: Arc::clone(&self.store),
            admits: Arc::clone(&self.admits),
            limiter: Arc::clone(&self.limiter),
            since: self.since,
        }
    }
}

impl Guard {
    /// Whose pass this is, if it is good now.
    pub(super) fn holder(&self, pass: &str, now: i64) -> Result<Option<Holder>, StoreError> {
        let key = self.admits.key(&*self.store)?;
        let Some(pass) = key.read::<Pass>(pass, now) else {
            return Ok(None);
        };
        let holder = self.store.holder(pass.user)?;
        Ok(holder.filter(|holder| {
            holder.version == pass.version
                && key.credential(holder.user, &holder.password.0) == pass.credential
        }))
    }

    /// The user who asks, by the pass that comes with it. When that cannot be told it is nobody.
    pub(crate) fn asker(&self, request: &WebRequest) -> Option<i32> {
        let shown = request.header("authorization");
        let pass = trim(shown.strip_prefix("Bearer ").unwrap_or(shown));
        match self.holder(pass, unix_now()) {
            Ok(holder) => holder.map(|holder| holder.user),
            Err(error) => {
                tracing::warn!(%error, "nobody can say who asks for a page");
                None
            }
        }
    }

    /// Whether whoever asks may ask once more for what anybody may see. If not, says in how many seconds they may.
    pub(crate) fn lets_look(&self, request: &WebRequest) -> Result<(), u64> {
        let address = request.address.to_string();
        self.limiter.probe(&address, self.since.elapsed())
    }
}
