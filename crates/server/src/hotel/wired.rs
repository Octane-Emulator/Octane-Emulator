//! Setting the wired boxes in a room.

use polaris_game::furniture::wired::{Family, Form};
use polaris_game::{Command, ItemId, Understanding, WiredCommand, WiredRules};
use polaris_net::ConnectionId;

use super::{Hotel, Moment};
use crate::session::WiredRequest;

impl Hotel {
    /// Somebody's client asks something about wired.
    pub(super) fn see_to_wired(&mut self, id: ConnectionId, request: WiredRequest, now: Moment) {
        match request {
            WiredRequest::Open(item) => {
                self.act(id, |visit| WiredCommand::OpenBox(visit, item).into());
            }
            WiredRequest::Set(item, family, form) => self.set_box(id, item, family, form, now),
            WiredRequest::Understand(what) => self.understand(id, what),
            WiredRequest::SumUpVariables => {
                self.act(id, |visit| WiredCommand::SumUpVariables(visit).into());
            }
            WiredRequest::CompareVariables(known) => {
                self.act(id, |visit| {
                    WiredCommand::CompareVariables(visit, known).into()
                });
            }
        }
    }

    /// Somebody sends in a form for a box, or something that is none.
    fn set_box(
        &self,
        id: ConnectionId,
        item: ItemId,
        family: Family,
        form: Option<Box<Form>>,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let form = form.map(|mut form| {
            let longest = self.house.chat.max_length;
            let care = &self.house.wired;
            care.word(
                &mut form,
                &guest.account,
                &self.editor,
                longest,
                now.seconds(),
            );
            form
        });
        self.act(id, |visit| {
            WiredCommand::SetBox(visit, item, family, form).into()
        });
    }

    /// Somebody's client says what it understands of what wired does, in every room they go to.
    fn understand(&mut self, id: ConnectionId, what: Understanding) {
        if let Some(guest) = self.guest_mut(id) {
            guest.understands = what;
            self.act(id, |visit| Command::Understand(visit, what));
        }
    }

    /// What holds for wired in every room.
    pub(super) fn wired_rules(&self) -> WiredRules {
        let otherwise = WiredRules::default();
        let say = |name, otherwise: &str| self.texts.say(name, otherwise);
        WiredRules {
            limits: self.house.wired.limits,
            unkickable: say(
                "hotel.wired.kickexception.unkickable",
                &otherwise.unkickable,
            ),
            owner_unkickable: say(
                "hotel.wired.kickexception.owner",
                &otherwise.owner_unkickable,
            ),
        }
    }
}
