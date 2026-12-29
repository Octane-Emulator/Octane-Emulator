//! Looking for treasure.

use polaris_game::{Command, ItemId, VisitId};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Moment};
use crate::shop::Receipt;
use crate::store::StoreError;
use crate::treasure::records::Find;
use crate::treasure::{GIVER, Hunt, Trail, packet};

impl Hotel {
    /// Somebody clicks a piece of furniture. If it belongs to a hunt, their room is asked whether it is there.
    pub(super) fn click_furniture(&self, id: ConnectionId, item: ItemId) {
        self.act(id, |visit| Command::Click(visit, item));
        if self.house.hides_treasure && self.treasure.hunt_of(item.get()).is_some() {
            self.act(id, |visit| Command::Seek(visit, item));
        }
    }

    /// Somebody has clicked a piece of a hunt in the room they are in.
    pub(super) fn find_treasure(&self, visit: VisitId, item: ItemId, now: Moment) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let (Some((hunt, pieces)), Some(guest)) =
            (self.treasure.hunt_of(item.get()), self.guest(id))
        else {
            return;
        };
        let account = &guest.account;
        let is_in_club = account.is_in_club(now.seconds());
        if !hunt.lets(account.achievement_score, is_in_club) {
            return self.tell(id, packet::too_low(&hunt));
        }
        let find = Find {
            hunt: hunt.id,
            item: item.get(),
            pieces,
            present: hunt.present(account.id, |piece| self.catalogue.article(piece).is_some()),
        };
        let fauna = self.fauna.clone();
        self.ask_then(
            MOVABLES,
            move |store| store.find_treasure(&find, &fauna, now.seconds()),
            move |hotel, found, now| hotel.treasure_found(id, (&hunt, pieces), found, now),
        );
    }

    fn treasure_found(
        &mut self,
        id: ConnectionId,
        (hunt, pieces): (&Hunt, i32),
        found: Result<(Trail, Option<Receipt>), StoreError>,
        now: Moment,
    ) {
        let (trail, receipt) = match found {
            Ok(found) => found,
            Err(error) => {
                tracing::error!(hunt = hunt.id, %error, "something was found for nothing");
                return;
            }
        };
        self.tell(id, packet::trail(&hunt.code, trail, pieces));
        let Some(receipt) = receipt else { return };
        self.hand_thanks(id, receipt, GIVER, now);
        if self.treasure.win(hunt.id)
            && let Some(guest) = self.guest(id)
        {
            let told = packet::first_winner(&hunt.code, &guest.account);
            self.tell_each(self.everybody(), &told);
        }
    }
}
