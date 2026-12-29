//! Changing the shop: who may, and what the shop in the hotel becomes of it.

use polaris_net::ConnectionId;

use super::Hotel;
use crate::session::StudioRequest;
use crate::studio::{Actor, Answer, Wish, considered, packet};

/// The key at the desk for everything about the shop, so that one change waits for the other.
const SHOP: u64 = u64::MAX - 7;

/// What somebody needs to be allowed.
const PERMISSION: &str = "acc_catalogfurni";

impl Hotel {
    /// A client would like to change the shop, or know something of it.
    pub(super) fn attend_studio(&self, id: ConnectionId, request: StudioRequest) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if !guest.account.rank.holds(PERMISSION) {
            self.answer_for_shop(id, &Wish::forbidden());
            return;
        }
        let actor = Actor {
            id: guest.account.id,
            name: guest.account.name.clone(),
        };
        let is_article = |article| self.catalogue.article(article).is_some();
        let job = match request.0.and_then(|wish| considered(wish, is_article)) {
            None => return,
            Some(Err(answer)) => return self.answer_for_shop(id, &answer),
            Some(Ok(job)) => job,
        };
        self.ask_then(
            SHOP,
            move |store| store.see_to_shop(&actor, &job),
            move |hotel, done, _| match done {
                Ok(done) => {
                    let care = &hotel.house.shop;
                    for change in done.restock {
                        hotel.shop.reshelve(change, &hotel.catalogue, care);
                    }
                    hotel.answer_for_shop(id, &done.answer);
                }
                Err(error) => tracing::error!(%error, "the shop could not be seen to"),
            },
        );
    }

    fn answer_for_shop(&self, id: ConnectionId, answer: &Answer) {
        if let Some(packet) = packet::answer(answer).transpose() {
            self.tell(id, packet);
        }
    }
}
