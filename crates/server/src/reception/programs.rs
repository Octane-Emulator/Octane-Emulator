//! How the reception gets at rooms for programs that want their variables.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use polaris_game::WebCall;
use polaris_game::furniture::wired::WebKeys;

use super::{Enquiry, unix_now};
use crate::hotel::Message;
use crate::store::{Store, StoreError};
use crate::wired::api::Rooms;

/// The rooms of the hotel that takes in these messages.
pub(super) struct Passage {
    pub(super) store: Arc<dyn Store>,
    pub(super) hotel: Sender<Message>,
}

impl fmt::Debug for Passage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Passage").finish_non_exhaustive()
    }
}

/// What the database says, or nothing if it cannot.
fn known<T: Default>(said: Result<T, StoreError>) -> T {
    said.unwrap_or_else(|error| {
        tracing::error!(%error, "a program is not told everything");
        T::default()
    })
}

impl Passage {
    /// Tells the hotel. If it has closed, whatever goes with that is dropped, which is all there is to say.
    fn tell(&self, enquiry: Enquiry) {
        self.hotel.send(Message::Asked(enquiry)).ok();
    }
}

impl Rooms for Passage {
    fn call(&self, room: i32, call: WebCall) {
        self.tell(Enquiry::Call(room, call));
    }

    fn open(&self, room: i32, call: WebCall) {
        // Nobody goes there, so that it is all the same who asks.
        const NOBODY: i32 = 0;
        if let Some((record, _)) = known(self.store.room(room, NOBODY, unix_now())) {
            self.tell(Enquiry::OpenFor(Box::new(record), call));
        }
    }

    fn stored_keys(&self, room: i32) -> Vec<WebKeys> {
        known(self.store.web_keys(room))
    }

    fn names(&self, users: &[i32]) -> BTreeMap<i32, String> {
        let faces = known(self.store.faces(users)).into_iter();
        faces.map(|face| (face.user, face.name)).collect()
    }

    fn called(&self, name: &str) -> Option<i32> {
        known(self.store.user_called(name)).map(|(user, _)| user)
    }
}
