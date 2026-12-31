//! Keeping somebody from trading, and letting them again.

use super::{Hotel, Typist};
use crate::account::packet;
use crate::command::Typed;
use crate::hotel::entrance::key;
use crate::hotel::{Message, Trader};
use crate::store::StoreError;

impl Hotel {
    pub(super) fn allow_trading(&mut self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.argument(0) else {
            return self.answer(
                by,
                "commands.error.cmd_allow_trading.forgot_username",
                "Please specify the user to enable / disable trading for.",
            );
        };
        let Some(option) = typed.argument(1) else {
            return self.answer_about(
                by,
                "commands.error.cmd_allow_trading.forgot_trade",
                "Please specify if you want to enable trading for %username%.",
                ("%username%", name),
            );
        };
        let (yes, no) = (
            self.texts.say("generic.yes", "Yes"),
            self.texts.say("generic.no", "No"),
        );
        let is_allowed = option.to_lowercase() == yes.to_lowercase();
        if !is_allowed && option.to_lowercase() != no.to_lowercase() {
            let text = self.texts.say(
                "commands.error.cmd_allow_trading.incorrect_setting",
                "Please use %enabled% to enable trading. Use %disabled% to disable trading.",
            );
            let text = text.replace("%enabled%", &yes).replace("%disabled%", &no);
            return self.notify(by.id, text);
        }

        let trader = Trader {
            by: by.clone(),
            name: name.to_owned(),
            is_allowed,
        };
        let online = self.person(name).and_then(|id| self.guest(id));
        if let Some(them) = online.map(|guest| (guest.account.id, guest.account.rank.id)) {
            return self.trader_found(&trader, Ok(Some(them)));
        }
        let wanted = trader.name.clone();
        self.desk.ask(
            key(by.user),
            move |store| store.user_called(&wanted),
            move |them| Message::TraderFound(trader, them),
        );
    }

    /// Whoever may trade from now on, or may not, is known.
    pub(in crate::hotel) fn trader_found(
        &mut self,
        trader: &Trader,
        them: Result<Option<(i32, i32)>, StoreError>,
    ) {
        let Trader {
            by,
            name,
            is_allowed,
        } = trader;
        let them = them.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody can say who is to be let trade");
            None
        });
        let Some((user, rank)) = them else {
            return self.answer(
                by,
                "commands.error.cmd_allow_trading.user_not_found",
                "Target Habbo does not exist.",
            );
        };
        // Not their own either: everybody holds the permission in the hotel's own database, and nobody lets themselves
        // trade again.
        if !self.ranks.may_act_on(by.rank, rank) {
            return self.refuse(by);
        }
        let is_allowed = *is_allowed;
        self.desk
            .note(key(user), "whether somebody may trade", move |store| {
                store.allow_trading(user, is_allowed)
            });
        let (text, otherwise) = if is_allowed {
            (
                "commands.succes.cmd_allow_trading.enabled",
                "Trading has been enabled for %username%!",
            )
        } else {
            (
                "commands.succes.cmd_allow_trading.disabled",
                "Trading has been disabled for %username%!",
            )
        };
        self.answer_about(by, text, otherwise, ("%username%", name));
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        guest.account.let_trade(is_allowed);
        if let Some(&id) = self.connections.get(&user)
            && let Some(guest) = self.guest(id)
        {
            self.tell(id, packet::perks(&guest.account, &self.house));
        }
    }
}
