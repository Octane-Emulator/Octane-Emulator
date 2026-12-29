//! What people are told, by the hotel or by those who run it.

use std::collections::HashSet;

use polaris_game::floor::Position;
use polaris_game::{Command, Question};

use super::{Hotel, Moment, Outcome, Typist, key, number};
use crate::account::packet as account;
use crate::command::{Statistics, Typed, Words, about, describe, packet};

/// Whoever holds this reads what is written to all the staff.
const STAFF_CHAT: &str = "acc_staff_chat";
/// Whoever may alert the staff is one of them.
const ALERTS_STAFF: &str = "cmd_staffalert";

impl Hotel {
    pub(super) fn tell_about(&self, by: &Typist, now: Moment) {
        let statistics = self.house.shows_statistics.then(|| self.statistics(now));
        self.put_before(by.id, &about(statistics.as_ref()));
    }

    /// How the hotel is doing.
    pub(in crate::hotel) fn statistics(&self, now: Moment) -> Statistics {
        Statistics {
            people: self.connections.len(),
            rooms: self.open.len(),
            pages: self.shop.pages(),
            offers: self.shop.len(),
            furniture: self.catalogue.len(),
            open_for: now.instant.saturating_duration_since(self.opened_at),
            processors: std::thread::available_parallelism().map_or(1, usize::from),
        }
    }

    /// What the client offers whoever types a colon: the first word for each command of a rank, and what it does.
    pub(in crate::hotel) fn offered_commands(&self, rank: i32) -> Vec<(&str, String)> {
        let Some(rank) = self.ranks.find(rank) else {
            return Vec::new();
        };
        let mut commands: Vec<(&str, &str)> = self
            .vocabulary
            .listed()
            .filter_map(|(instruction, word)| Some((instruction.permission?, word)))
            .filter(|(permission, _)| rank.holds_in_room(permission, true))
            .collect();
        commands.sort_by_key(|&(permission, _)| permission);
        let mut words = HashSet::new();
        commands.retain(|&(_, word)| words.insert(word));
        commands
            .into_iter()
            .map(|(permission, word)| {
                let text = format!("commands.description.{permission}");
                (word, self.texts.say(&text, permission))
            })
            .collect()
    }

    /// Everything they may type, wherever that would be.
    pub(super) fn tell_commands(&self, by: &Typist) {
        // Not what they have of their own, as the emulator goes by the rank here.
        let Some(rank) = self.ranks.find(by.rank) else {
            return;
        };
        let mut commands: Vec<(&str, String)> = self
            .vocabulary
            .listed()
            .filter_map(|(instruction, word)| {
                let permission = instruction.permission?;
                let text =
                    |kind: &str| self.texts.say(&format!("commands.{kind}.{permission}"), "");
                rank.holds_in_room(permission, true).then(|| {
                    let entry = describe(word, &text("description"), &text("help"));
                    (permission, entry)
                })
            })
            .collect();
        commands.sort_unstable();
        let title = self
            .texts
            .say("commands.generic.cmd_commands.text", "Your Commands");
        let mut list = format!("{title}({}):\r\n", commands.len());
        list.extend(commands.into_iter().map(|(_, entry)| entry));
        self.tell_each([by.id], &packet::note(&list));
    }

    /// Where they stand, or what is on a square.
    pub(super) fn tell_where(&self, by: &Typist, typed: &Typed) -> Outcome {
        let words = Words::new(&self.texts, self.house.habits.window);
        let question = if typed.arguments() == 0 {
            Question::new(None, |survey| words.here(survey))
        } else {
            let coordinate = |at| typed.argument(at)?.parse::<i16>().ok();
            let (Some(x), Some(y)) = (coordinate(0), coordinate(1)) else {
                return Outcome::Failed;
            };
            let (Ok(x), Ok(y)) = (x.try_into(), y.try_into()) else {
                self.notify(by.id, words.nowhere());
                return Outcome::Done;
            };
            Question::new(Some(Position::new(x, y)), |survey| words.there(survey))
        };
        self.tell_room(by.room, Command::Survey(by.visit, question));
        Outcome::Done
    }

    pub(super) fn tell_latency(&self, by: &Typist) {
        let latency = self
            .sessions
            .get(&by.id)
            .and_then(|session| session.latency);
        let Some(latency) = latency else {
            self.answer(
                by,
                "commands.error.cmd_ping.not_ready",
                "Your ping has not been measured yet, please try again in a minute.",
            );
            return;
        };
        let text = self
            .say_about(
                "commands.succes.cmd_ping",
                "Average ping %average%ms, last ping %last%ms",
                ("%average%", &latency.average.as_millis().to_string()),
            )
            .replace("%last%", &latency.last.as_millis().to_string());
        self.notify(by.id, text);
    }

    pub(super) fn tell_staff(&self, by: &Typist, typed: &Typed) {
        let lowest = match typed.argument(0) {
            None => self.house.staff_from,
            typed => match number(typed) {
                None => {
                    return self.answer(
                        by,
                        "commands.error.cmd_staffonline.numbers_only",
                        "Numbers only please!",
                    );
                }
                Some(rank) if rank < 1 => {
                    return self.answer(
                        by,
                        "commands.error.cmd_staffonline.positive_only",
                        "Positive numbers only please!",
                    );
                }
                Some(rank) => rank,
            },
        };
        let title = self.texts.say(
            "commands.generic.cmd_staffonline.staffs",
            "<b>Staffs online:</b>",
        );
        let mut list = format!("{title}\r\n");
        for guest in self.everybody().into_iter().filter_map(|id| self.guest(id)) {
            let rank = &guest.account.rank;
            if rank.id >= lowest {
                list.extend([&guest.account.name, ": ", &rank.name, "\r"]);
            }
        }
        self.put_before(by.id, &list);
    }

    /// Has them told no more, or again, of what the hotel tells everybody.
    pub(super) fn block_alerts(&mut self, by: &Typist) {
        let Some(guest) = self.guest_mut(by.id) else {
            return;
        };
        let blocks = &mut guest.account.preferences.blocks_alerts;
        *blocks = !*blocks;
        let (user, are_blocked) = (by.user, *blocks);
        self.desk
            .note(key(user), "whether they want alerts", move |store| {
                store.block_alerts(user, are_blocked)
            });
        let state = if are_blocked {
            self.texts.say("generic.on", "on")
        } else {
            self.texts.say("generic.off", "off")
        };
        self.answer_about(
            by,
            "commands.succes.cmd_blockalert",
            "Alerts are now turned %state%",
            ("%state%", &state),
        );
    }

    /// Has somebody told no more, or again, when they are named: at all, or only as one of many.
    pub(super) fn shun_mentions(&mut self, by: &Typist, is_all: bool) {
        let Some(guest) = self.guest_mut(by.id) else {
            return;
        };
        let likes = &mut guest.account.preferences;
        let shuns = if is_all {
            &mut likes.shuns_mentions
        } else {
            &mut likes.shuns_crowds
        };
        *shuns = !*shuns;
        let shuns = *shuns;
        let (names, crowds) = (!likes.shuns_mentions, !likes.shuns_crowds);
        let user = by.user;
        self.desk.note(
            key(user),
            "whether they hear who names them",
            move |store| store.hear_mentions(user, names, crowds),
        );
        let text = match (is_all, shuns) {
            (true, false) => "@mention notifications are now ENABLED for you.",
            (true, true) => {
                "@mention notifications are now DISABLED for you. You will not receive direct or broadcast mentions."
            }
            (false, false) => {
                "Broadcast mentions (@all / @friends / @room) are now ENABLED for you."
            }
            (false, true) => {
                "Broadcast mentions (@all / @friends / @room) are now DISABLED for you. Direct @nick mentions still work."
            }
        };
        self.notify(by.id, text.to_owned());
    }

    /// Chooses a bubble for them, or the plain one.
    pub(super) fn colour_chat(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let bubble = match typed.argument(0) {
            None => None,
            typed => {
                let Some(bubble) = number(typed).filter(|&bubble| bubble >= 0) else {
                    self.answer(
                        by,
                        "commands.error.cmd_chatcolor.numbers",
                        "Positive numbers only please!",
                    );
                    return;
                };
                Some(bubble)
            }
        };
        let bubbles = &self.editor.bubbles;
        let may_choose = self.guest(by.id).is_some_and(|guest| {
            bubble.is_none_or(|bubble| bubbles.may_choose(bubble, &guest.account, now.seconds()))
        });
        if !may_choose {
            self.answer(
                by,
                "commands.error.cmd_chatcolor.banned",
                "Sorry, that chatcolor is not allowed.",
            );
            return;
        }

        let chosen = bubbles.known(bubble.unwrap_or(0));
        let name = bubbles.name(chosen);
        self.choose_bubble(by.id, chosen, None, now);
        if let Some(session) = self.sessions.get(&by.id)
            && let Some(guest) = session.who()
        {
            session.send(account::preferences(&guest.account));
        }
        match bubble {
            None => self.answer(
                by,
                "commands.succes.cmd_chatcolor.reset",
                "Chat reset to normal",
            ),
            Some(_) => self.answer_about(
                by,
                "commands.succes.cmd_chatcolor.set",
                "Your new chatcolor is: %chat%",
                ("%chat%", &name),
            ),
        }
    }

    /// Tells somebody something, wherever they are.
    pub(super) fn alert(&self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_alert.forgot_username",
                "Please provide a username!",
            );
            return;
        };
        if typed.arguments() < 2 {
            self.answer(
                by,
                "commands.error.cmd_alert.forgot_message",
                "Please provide a message!",
            );
            return;
        }
        let Some(whom) = self.person(name) else {
            self.answer_about(
                by,
                "commands.error.cmd_alert.user_offline",
                "Four Oh Four - \r %user% doesn't seem to be online!",
                ("%user%", name),
            );
            return;
        };
        if !self.may_act_on(by, whom) {
            self.refuse(by);
            return;
        }
        let text = format!("{}\r\n    -{}", typed.text(1), by.name);
        self.put_before(whom, &text);
        self.answer_about(
            by,
            "commands.succes.cmd_alert.message_send",
            "Alert send to %user%",
            ("%user%", name),
        );
    }

    pub(super) fn alert_room(&self, by: &Typist, typed: &Typed) {
        if typed.arguments() == 0 {
            self.answer(
                by,
                "commands.error.cmd_roomalert.empty",
                "Please provide a message!",
            );
            return;
        }
        self.tell_each(self.people_in(by.room), &packet::room_alert(&typed.text(0)));
    }

    /// Tells everybody something who has not had enough of that.
    pub(super) fn alert_hotel(&self, by: &Typist, typed: &Typed) {
        if typed.arguments() == 0 {
            self.answer(
                by,
                "commands.error.cmd_ha.forgot_message",
                "Please provide a message!",
            );
            return;
        }
        let mut people = self.everybody();
        people.retain(|&id| {
            self.guest(id)
                .is_some_and(|guest| !guest.account.preferences.blocks_alerts)
        });
        let text = format!("{}\r\n-{}", typed.text(0), by.name);
        self.tell_each(people, &packet::hotel_alert(&text, ""));
    }

    pub(super) fn alert_hotel_with_link(&self, by: &Typist, typed: &Typed) {
        let Some(link) = typed.argument(0).filter(|_| typed.arguments() > 1) else {
            return;
        };
        let text = format!("{}\r\r-<b>{}</b>", typed.text(1), by.name);
        self.tell_each(self.everybody(), &packet::hotel_alert(&text, link));
    }

    /// Tells the staff something, in a window and in their messenger.
    pub(super) fn alert_staff(&self, by: &Typist, typed: &Typed) {
        if typed.arguments() == 0 {
            self.answer(
                by,
                "commands.error.cmd_staffalert.forgot_message",
                "Please specify a message to send to staff.",
            );
            return;
        }
        let title = self.texts.say(
            "commands.generic.cmd_staffalert.title",
            "<b>Staff Alert:</b>",
        );
        let message = typed.text(0);
        let text = format!("{title}\r\n{message}\r\n-{}", by.name);
        self.tell_holders(ALERTS_STAFF, &packet::alert(&text));

        if let Some(author) = self.guest(by.id).map(|guest| &guest.account) {
            let readers = self
                .holders(STAFF_CHAT)
                .into_iter()
                .filter(|&id| id != by.id);
            self.tell_each(
                readers,
                &packet::staff_chat(&message, author.id, &author.name, &author.figure),
            );
        }
    }
}
