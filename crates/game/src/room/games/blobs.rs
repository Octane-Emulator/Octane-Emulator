//! Blobs: points that lie about for whoever plays anything, and that wired counts as its own.
//!
//! Each is there from the beginning of a round until somebody takes it or the round is over. One that does not come back is
//! only there if wired puts it there.

use super::{Room, Sport};
use crate::furniture::{ItemId, Nature};
use crate::room::visitor::Client;
use crate::room::wired::Who;

/// The states of one that is there to be taken, and of one that is not.
const THERE: &str = "0";
pub(super) const TAKEN: &str = "1";

impl<C: Client> Room<C> {
    /// A round of a game with a field begins, and brings back the blobs that come back.
    pub(super) fn bring_back_blobs(&mut self) {
        for id in self.pieces(|nature| nature == Nature::Blob) {
            let item = self.ground.arrangement.item(id);
            let worth = item.and_then(|item| item.definition.service.worth);
            if worth.is_none_or(|worth| worth.comes_back) {
                self.show_blob(id, THERE);
            }
        }
    }

    /// A round of any game is over, and nobody can take any more.
    pub(super) fn put_away_blobs(&mut self) {
        for id in self.pieces(|nature| nature == Nature::Blob) {
            self.show_blob(id, TAKEN);
        }
    }

    fn show_blob(&mut self, id: ItemId, state: &str) {
        self.ground.arrangement.set_state(id, state.to_owned());
        self.show_anew(id);
    }

    /// Somebody has come over a blob, and takes it if they play anything.
    pub(super) fn take_blob(&mut self, who: Who, id: ItemId) {
        let Who::Visitor(visit) = who else { return };
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        if item.state != THERE || self.side_of(visit).is_none() {
            return;
        }
        let points = item
            .definition
            .service
            .worth
            .map_or(0, |worth| worth.points);
        self.gift_points(visit, points);
        if self.games.of(Sport::Banzai).is_on()
            && let Some(colour) = self.side_of(visit)
        {
            self.count_score(colour);
        }
        self.show_blob(id, TAKEN);
    }
}
