//! What the staff do about the texts before people's names.

use super::Typist;
use crate::command::{Typed, Verb};
use crate::finery::records::Adornment;
use crate::finery::rules::{Wish, are_colours, given};
use crate::finery::{Prefix, packet};
use crate::hotel::Hotel;
use crate::hotel::entrance::key;
use crate::hotel::finery::drop_prefixes;
use crate::store::StoreError;

const NOBODY: &str = "User not found or not online.";

/// A text as it is listed.
fn listed(prefix: &Prefix) -> String {
    let with = |name: &str, what: &str| {
        if what.is_empty() {
            String::new()
        } else {
            format!(" | {name}: {what}")
        }
    };
    format!(
        "ID: {} | {{{}}} | Color: {}{}{}{}\r",
        prefix.id,
        prefix.text,
        prefix.colour,
        with("Icon", &prefix.icon),
        with("Effect", &prefix.effect),
        if prefix.is_worn { " [ACTIVE]" } else { "" },
    )
}

impl Hotel {
    /// Takes what somebody shows on their profile, and has them put up no more or lets them again.
    pub(super) fn see_to_pictures(&self, by: &Typist, typed: &Typed) {
        let action = typed.argument(1).unwrap_or_default().to_lowercase();
        let (text, otherwise) = match action.as_str() {
            "remove" => (
                "commands.succes.cmd_profileimage.remove",
                "The profile pictures of %username% were removed.",
            ),
            "block" => (
                "commands.succes.cmd_profileimage.block",
                "The profile pictures of %username% were removed and they can no longer upload.",
            ),
            "unblock" => (
                "commands.succes.cmd_profileimage.unblock",
                "%username% can upload profile pictures again.",
            ),
            _ => ("", ""),
        };
        let Some(name) = typed.argument(0).filter(|_| !text.is_empty()) else {
            return self.answer(
                by,
                "commands.error.cmd_profileimage.usage",
                "Use :profileimage <username> <remove|block|unblock>",
            );
        };
        let called = name.to_owned();
        self.ask_who(by, name, move |hotel, by, whom, _| {
            let Some(whom) = whom else {
                return hotel.answer_about(
                    by,
                    "commands.error.cmd_profileimage.not_found",
                    "There is no user called %username%.",
                    ("%username%", &called),
                );
            };
            if !hotel.may_act_on_or_is(by, &whom) {
                return hotel.refuse(by);
            }
            let (album, operator, by) = (hotel.house.album.clone(), by.user, by.clone());
            let user = whom.user;
            hotel.ask_then(
                key(user),
                move |store| {
                    if action != "unblock" {
                        album.clear(store, user, operator)?;
                    }
                    if action != "remove" {
                        store.bar_likeness(user, action == "block")?;
                    }
                    Ok(())
                },
                move |hotel, done, _| match done {
                    Ok(()) => {
                        hotel.answer_about(&by, text, otherwise, ("%username%", &whom.name));
                    }
                    Err(error) => tracing::error!(user, %error, "somebody's pictures stay"),
                },
            );
        });
    }

    /// Somebody types something about those.
    pub(super) fn run_prefixes(&self, by: &Typist, verb: Verb, typed: &Typed) {
        match verb {
            Verb::GivePrefix => self.give_prefix(by, typed),
            Verb::RemovePrefix => self.remove_prefix(by, typed),
            _ => self.list_prefixes(by, typed),
        }
    }

    fn give_prefix(&self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(text), Some(colour)) =
            (typed.argument(0), typed.argument(1), typed.argument(2))
        else {
            self.answer(
                by,
                "commands.error.cmd_give_prefix.usage",
                "Usage: :giveprefix <username> <text> <color> [icon] [effect]",
            );
            return;
        };
        if !are_colours(colour) {
            self.answer(
                by,
                "commands.error.cmd_give_prefix.invalid_color",
                "Invalid color format. Use hex format (#FF0000).",
            );
            return;
        }
        let Some(other) = self.person(name) else {
            self.answer(by, "commands.error.cmd_give_prefix.user_not_found", NOBODY);
            return;
        };
        if !self.may_act_on(by, other) {
            self.refuse(by);
            return;
        }
        let Some(user) = self.guest(other).map(|guest| guest.account.id) else {
            return;
        };
        let text_at = |at| typed.argument(at).unwrap_or_default().to_owned();
        let wish = Wish {
            text: text.to_owned(),
            colour: colour.to_owned(),
            icon: text_at(3),
            effect: text_at(4),
            font: String::new(),
        };
        let done = self
            .say_about(
                "commands.succes.cmd_give_prefix",
                "Prefix {%prefix%} successfully given to %user%!",
                ("%user%", name),
            )
            .replace("%prefix%", text);
        let (id, words) = (by.id, self.editor.words().clone());
        self.ask_then(
            key(user),
            move |store| {
                let owned = (store.finery(user)?, store.finery_offers()?);
                let mut prefix = match given(&wish, (&owned.0, &owned.1), &words) {
                    Ok(prefix) => prefix,
                    Err(why) => return Ok(Err(why)),
                };
                let made = store.buy_finery(user, &Adornment::Prefix(prefix.clone()), &[])?;
                prefix.id = made.map_or(0, |(id, _)| id);
                Ok(Ok((prefix, store.finery(user)?.prefixes)))
            },
            move |hotel, outcome: Result<_, StoreError>, _| {
                let outcome = outcome.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody is given a text for their name");
                    Err("Unable to store the prefix.".to_owned())
                });
                match outcome {
                    Ok((prefix, all)) => {
                        if let Some(other) = hotel.here(user) {
                            hotel.tell(other, packet::received(&prefix));
                            hotel.tell(other, packet::prefixes(&all));
                        }
                        hotel.notify(id, done);
                    }
                    Err(why) => hotel.notify(id, why),
                }
            },
        );
    }

    fn remove_prefix(&self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(which)) = (typed.argument(0), typed.argument(1)) else {
            self.answer(
                by,
                "commands.error.cmd_remove_prefix.usage",
                "Usage: :removeprefix <username> <id|all>",
            );
            return;
        };
        let Some(other) = self.person(name) else {
            self.answer(
                by,
                "commands.error.cmd_remove_prefix.user_not_found",
                NOBODY,
            );
            return;
        };
        if !self.may_act_on(by, other) {
            self.refuse(by);
            return;
        }
        let Some(user) = self.guest(other).map(|guest| guest.account.id) else {
            return;
        };
        let is_all = which.eq_ignore_ascii_case("all");
        let Some(number) = which.parse::<i32>().ok().or(is_all.then_some(0)) else {
            self.answer(
                by,
                "commands.error.cmd_remove_prefix.invalid_id",
                "Invalid prefix ID. Must be a number or \"all\".",
            );
            return;
        };
        let (id, name) = (by.id, name.to_owned());
        self.ask_then(
            key(user),
            move |store| drop_prefixes(store, user, |own| is_all || own.id == number),
            move |hotel, dropped, _| {
                let Ok((count, was_worn, dressed)) = dropped else {
                    return;
                };
                if count == 0 && !is_all {
                    let none = "commands.error.cmd_remove_prefix.not_found";
                    let none = hotel.texts.say(none, "Prefix not found for this user.");
                    hotel.notify(id, none);
                    return;
                }
                hotel.prefixes_dropped(user, was_worn, &dressed);
                let (text, otherwise) = if is_all {
                    (
                        "commands.succes.cmd_remove_prefix.all",
                        "All prefixes removed from %user%.",
                    )
                } else {
                    (
                        "commands.succes.cmd_remove_prefix",
                        "Prefix #%id% removed from %user%.",
                    )
                };
                let done = hotel.say_about(text, otherwise, ("%user%", &name));
                hotel.notify(id, done.replace("%id%", &number.to_string()));
            },
        );
    }

    fn list_prefixes(&self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_list_prefixes.usage",
                "Usage: :listprefixes <username>",
            );
            return;
        };
        let Some(other) = self.person(name).and_then(|other| self.guest(other)) else {
            self.answer(
                by,
                "commands.error.cmd_list_prefixes.user_not_found",
                NOBODY,
            );
            return;
        };
        let (id, user, name) = (by.id, other.account.id, name.to_owned());
        self.ask_then(
            key(user),
            move |store| store.finery(user),
            move |hotel, finery, _| {
                let Ok(finery) = finery else { return };
                let about = ("%user%", name.as_str());
                if finery.prefixes.is_empty() {
                    let none = "commands.succes.cmd_list_prefixes.empty";
                    hotel.notify(id, hotel.say_about(none, "%user% has no prefixes.", about));
                    return;
                }
                let head = "commands.succes.cmd_list_prefixes.header";
                let mut list = hotel.say_about(head, "Prefixes of %user%:", about);
                list.push('\r');
                list.extend(finery.prefixes.iter().map(listed));
                hotel.notify(id, list);
            },
        );
    }
}
