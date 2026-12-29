//! Games that are played elsewhere. See [`arcade`](crate::arcade).

use polaris_net::ConnectionId;

use super::Hotel;
use crate::arcade::packet;
use crate::session::ArcadeRequest;

impl Hotel {
    /// A client asks something of the games.
    pub(super) fn attend_arcade(&self, id: ConnectionId, asked: ArcadeRequest) {
        if self.guest(id).is_none() {
            return;
        }
        let answer = match asked {
            ArcadeRequest::Nothing => return,
            ArcadeRequest::Achievements => packet::achievements(),
            ArcadeRequest::PlaysLeft(game) => packet::plays_left(game, packet::NO_LIMIT),
            ArcadeRequest::Standing(game) => packet::in_order(game),
            ArcadeRequest::Join => packet::no_game(),
            ArcadeRequest::Hub => packet::hub(),
            ArcadeRequest::NobodyIgnored => crate::chat::packet::ignored(&[]),
        };
        self.tell(id, answer);
    }
}
