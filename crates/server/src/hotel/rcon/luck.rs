//! Prizes of wired boxes that people try to win because a website asks for it.

use octane_game::{ItemId, PrizeCall, WiredCommand};

use super::super::housekeeping::later;
use super::super::ledger::MOVABLES;
use super::super::{Hotel, Moment};
use super::is_somebody;
use crate::rcon::{Outcome, Reply, Waiting};
use crate::store::StoreError;

const NO_BOX: &str = "wired reward box not found";

impl Hotel {
    /// Has somebody who is here try their luck with a box, wherever they are, as if it had gone off for them. Its room is
    /// opened for that if it is not.
    pub(super) fn raffle_for(&self, by: Waiting, user: i32, item: i32) {
        let is_here = self.here(user).is_some();
        let item = ItemId::new(item);
        // What has just been put down is written down by then.
        self.ask_then(
            MOVABLES,
            move |store| {
                if !is_here {
                    let is_known = is_somebody(store, user);
                    let offline = || Reply::refused("user is offline");
                    return Ok(Err(if is_known { offline() } else { Reply::nobody() }));
                }
                let room = store.room_with(item)?.filter(|&room| room > 0);
                let now = Moment::now().seconds();
                let found = room.map(|room| store.room(room, 0, now)).transpose()?;
                Ok(found.flatten().ok_or_else(|| Reply::refused(NO_BOX)))
            },
            move |hotel, found: Result<_, StoreError>, now| {
                let record = match found {
                    Ok(Ok((record, _))) => record,
                    Ok(Err(reply)) => return by.tell(reply),
                    Err(error) => {
                        tracing::error!(item = item.get(), %error, "a box with prizes cannot be found");
                        let failed = "failed to give wired reward";
                        return by.tell(Reply::new(Outcome::Failed, failed));
                    }
                };
                let room = record.id;
                let inbox = hotel.inbox.clone();
                let call = PrizeCall::new(item, move |raffle| {
                    let go_on = later(move |hotel, now| {
                        match raffle {
                            None => by.tell(Reply::refused(NO_BOX)),
                            Some(raffle) if raffle.prizes.is_empty() => {
                                by.tell(Reply::refused("wired reward box has no prizes"));
                            }
                            Some(raffle) => {
                                hotel.have_drawn((user, room), item, raffle, Some(by), now);
                            }
                        }
                    });
                    // Nobody is left to hear it when the hotel has closed.
                    drop(inbox.send(go_on));
                });
                hotel.open_for(record, WiredCommand::TellOfPrizes(call).into(), now);
            },
        );
    }
}
