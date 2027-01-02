//! Playing the picnic show for everybody in a room. See [`picnic`](crate::picnic).

use octane_game::Rights;
use octane_net::ConnectionId;

use super::{Hotel, Moment};
use crate::picnic::{Show, changed};
use crate::session::PicnicRequest;

/// From which level people are staff to their client, and may have it played in any room.
const STAFF_LEVEL: i32 = 4;

impl Hotel {
    /// Somebody wants the show in the room they are in, or wants it to end. It is for its owner and the staff to say.
    pub(super) fn play_picnic(&mut self, id: ConnectionId, asked: &PicnicRequest, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let is_staff = guest.account.rank.level >= STAFF_LEVEL;
        let Some(stay) = guest.stay() else {
            return;
        };
        let room = stay.room;
        if !is_staff && stay.rights != Rights::Owner {
            return;
        }
        let Ok(show) = Show::asked_for(&asked.0, now.instant) else {
            return;
        };
        let Some(open) = self.open.get_mut(&room) else {
            return;
        };
        let packet = changed(room, show.as_ref());
        open.picnic = show;
        self.tell_people_in(room, packet);
    }
}
