//! Choosing the deal that is held out to everybody.

use super::{Typed, Typist};
use crate::chat::shorten;
use crate::command::packet;
use crate::hotel::Hotel;

/// How much of what is said of a deal is in the list of them.
const LISTED: usize = 25;

impl Hotel {
    /// Holds out another deal to everybody, or lists them.
    pub(super) fn promote_deal(&mut self, by: &Typist, typed: &Typed) {
        let unknown = (
            "commands.error.cmd_promote_offer.not_found",
            "The offer could not be found. Use :promoteoffer info to see a list of active offers.",
        );
        let Some(key) = typed.argument(0) else {
            return self.answer(by, unknown.0, unknown.1);
        };
        let info = self.texts.say("commands.cmd_promote_offer.info", "info");
        if key.to_lowercase() == info.to_lowercase() {
            return self.list_deals(by);
        }
        let number = key.parse().ok().filter(|&number: &i32| number > 0);
        let Some(number) = number else {
            return self.answer(by, unknown.0, unknown.1);
        };
        // The emulator says nothing either of a number that no deal has.
        let Some(deal) = self.shop.deal(number) else {
            return;
        };
        let text = self
            .texts
            .say(
                "commands.succes.cmd_promote_offer",
                "The promoted offer has been changed to %id%: %title%",
            )
            .replace("%id%", key)
            .replace("%title%", &deal.title);
        self.deal = number;
        self.notify(by.id, text);
        for id in self.everybody() {
            self.look_up_deal(id, number);
        }
    }

    fn list_deals(&self, by: &Typist) {
        let entry = self.texts.say(
            "commands.cmd_promote_offer.list.entry",
            "%id%: %title% %description%",
        );
        let entries: Vec<String> = self
            .shop
            .deals()
            .map(|deal| {
                entry
                    .replace("%id%", &deal.id.to_string())
                    .replace("%title%", &deal.title)
                    .replace("%description%", shorten(&deal.description, LISTED))
            })
            .collect();
        let list = self
            .texts
            .say(
                "commands.cmd_promote_offer.list",
                "All available offers (%amount%):<br>%list%",
            )
            .replace("%amount%", &entries.len().to_string());
        let mut notes = Vec::new();
        for part in list.split("<br>") {
            if part.contains("%list%") {
                notes.extend(entries.iter().cloned());
            } else {
                notes.push(part.to_owned());
            }
        }
        self.tell(by.id, packet::notes(&notes));
    }
}
