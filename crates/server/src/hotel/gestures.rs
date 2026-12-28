//! What people do in rooms by the buttons of their clients, and the tags they have.

use polaris_game::Command;
use polaris_net::ConnectionId;

use super::Hotel;
use crate::session::GestureRequest;

impl Hotel {
    /// Somebody does something, or wants to know what somebody is called.
    pub(super) fn with_gesture(&self, id: ConnectionId, request: GestureRequest) {
        match request {
            GestureRequest::Do(Some(gesture)) => {
                self.act(id, |visit| Command::Gesture(visit, gesture));
            }
            // Nothing there is.
            GestureRequest::Do(None) => {}
            GestureRequest::Tags(unit) => self.act(id, |visit| Command::ShowTags(visit, unit)),
        }
    }

    /// These are the tags of somebody now, whatever room they go to next.
    pub(super) fn tagged(&mut self, user: i32, tags: Vec<String>) {
        let id = self.connections.get(&user).copied();
        if let Some(guest) = id.and_then(|id| self.guest_mut(id)) {
            guest.account.tags = tags;
        }
    }
}
