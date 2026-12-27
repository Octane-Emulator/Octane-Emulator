//! Setting the wired boxes in a room.

use polaris_game::furniture::wired::{Family, Form};
use polaris_game::{Command, ItemId, Understanding, WiredRules};
use polaris_net::ConnectionId;

use super::{Hotel, Moment};

impl Hotel {
    /// Somebody sends in a form for a box, or something that is none.
    pub(super) fn set_box(
        &self,
        id: ConnectionId,
        item: ItemId,
        family: Family,
        form: Option<Form>,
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
            Box::new(form)
        });
        self.act(id, |visit| Command::SetBox(visit, item, family, form));
    }

    /// Somebody's client says what it understands of what wired does, in every room they go to.
    pub(super) fn understand(&mut self, id: ConnectionId, what: Understanding) {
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
