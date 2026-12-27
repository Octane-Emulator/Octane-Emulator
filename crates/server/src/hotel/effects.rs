//! Effects that furniture lets people have.

use polaris_game::{Command, Endowment, VisitId};

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::effect::{Gift, Given, packet};
use crate::shop::notice;
use crate::store::StoreError;

/// Somebody was to have an effect.
#[derive(Debug)]
pub struct Endowing {
    visit: VisitId,
    user: i32,
    room: i32,
    endowment: Endowment,
    given: Result<Given, StoreError>,
}

impl Hotel {
    /// Something in a room lets somebody have an effect.
    pub(super) fn endow(&self, visit: VisitId, endowment: Endowment, now: Moment) {
        let Some(known) = self.visits.get(&visit) else {
            return;
        };
        let room = known.room;
        let Some(guest) = self.guest(known.id) else {
            if let Some(item) = endowment.from {
                self.tell_room(room, Command::Spent(item, false));
            }
            return;
        };
        let user = guest.account.id;
        let gift = Gift {
            user,
            effect: endowment.effect,
            lasts: endowment.lasts,
            from: endowment.from.map(polaris_game::ItemId::get),
            now: now.seconds(),
        };
        self.desk.ask(
            MOVABLES,
            move |store| store.give_effect(&gift),
            move |given| {
                Message::Endowed(Endowing {
                    visit,
                    user,
                    room,
                    endowment,
                    given,
                })
            },
        );
    }

    /// It is written down.
    pub(super) fn endowed(&self, endowing: Endowing) {
        let Endowing {
            visit,
            user,
            room,
            endowment,
            given,
        } = endowing;
        let Endowment {
            effect,
            lasts,
            from,
        } = endowment;
        let given = given.unwrap_or_else(|error| {
            tracing::error!(user, effect, %error, "somebody does not get an effect");
            Given::Gone
        });
        let id = self.connections.get(&user).copied();
        let (lasts, left) = match given {
            Given::New => (lasts, lasts),
            Given::Known { lasts, left } if from.is_none() => (lasts, left),
            Given::Known { .. } | Given::Gone => {
                if let Some(item) = from {
                    self.tell_room(room, Command::Spent(item, false));
                }
                if let (Some(id), Given::Known { .. }) = (id, given) {
                    self.notify(
                        id,
                        self.texts.say(
                            "furniture.effectbox.already_owned",
                            "You already have this effect, so the box stays closed.",
                        ),
                    );
                }
                return;
            }
        };
        if let Some(id) = id.filter(|_| given == Given::New) {
            self.tell(id, notice::effect(effect, lasts));
        }
        let worn = Endowment {
            effect,
            lasts: left,
            from,
        };
        self.tell_room(room, Command::Endow(visit, worn));
        if let Some(id) = id {
            self.tell(id, packet::worn(effect, lasts));
        }
    }
}
