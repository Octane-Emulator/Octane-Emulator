//! What the staff call out to the whole hotel, and small things about it that can be typed.

use super::Typist;
use crate::achievement::Step;
use crate::command::Typed;
use crate::command::packet::{alert, special_effect};
use crate::date::DateFormat;
use crate::hotel::moderation::WATCH;
use crate::hotel::{Hotel, Moment};
use crate::knowledge::Subject;
use crate::rcon::order::picture;
use crate::rcon::packet::popup;
use crate::shop::notice::notice;

/// For how many seconds a client shows that there is an event.
const SHOWN_FOR: &str = "120";

/// What the hotel says of itself.
const POWERED_BY: &str = "This hotel is powered by Arcturus Emulator! \r\
    Cet hôtel est alimenté par Arcturus émulateur! \r\
    Dit hotel draait op Arcturus Emulator! \r\
    Este hotel está propulsado por Arcturus emulador! \r\
    Hotellet drivs av Arcturus Emulator! \r\
    Das Hotel gehört zu Arcturus Emulator betrieben!";

impl Hotel {
    /// Tells the hotel that there is an event in a room, or that it is over.
    pub(super) fn call_event(&self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(record) = self.open.get(&by.room).map(|open| &open.record) else {
            return;
        };
        let figure = self.guest(by.id).map(|guest| guest.account.figure.clone());
        let is_over = typed.only_argument().is_some_and(|word| {
            let word = word.to_lowercase();
            word == "off" || word == "stop"
        });
        let message = if is_over {
            String::new()
        } else {
            typed.text(0).trim().to_owned()
        };
        let (room, figure) = (record.id.to_string(), figure.unwrap_or_default());
        let time = DateFormat::new("HH:mm").write(now.seconds(), &self.house.timezone);
        let link = format!("navigator/goto/{room}");
        let mut details = vec![
            ("ROOMNAME", record.name.as_str()),
            ("ROOMID", &room),
            ("USERNAME", &by.name),
            ("LOOK", &figure),
            ("TIME", &time),
            ("MESSAGE", &message),
            ("timeout", SHOWN_FOR),
        ];
        let (key, text, otherwise) = if is_over {
            (
                "hotel.event.ended",
                "commands.error.cmd_event.ended",
                "The hotel has been told that the event in %room% is over.",
            )
        } else {
            details.push(("linkUrl", &link));
            details.push(("linkTitle", "notification.hotel.event.linkTitle"));
            (
                "hotel.event",
                "commands.error.cmd_event.started",
                "The event in %room% has been announced to the hotel.",
            )
        };
        self.tell_listeners(&notice(key, &details));
        self.answer_about(by, text, otherwise, ("%room%", &record.name));
    }

    /// Shows a picture large to somebody, or to everybody.
    pub(super) fn show_large(&self, by: &Typist, typed: &Typed) {
        let Some(named) = typed.argument(0) else {
            let usage = "commands.error.cmd_epic_popup";
            return self.answer(by, usage, "Usage: :epicpopup <image> [user]");
        };
        let Some(picture) = picture(named, &self.house.rcon.popup_folder) else {
            return self.answer(
                by,
                "commands.error.cmd_epic_popup.image",
                "That is not a usable image name or URL.",
            );
        };
        let people = match typed.argument(1) {
            None => self.everybody(),
            Some(name) => match self.person(name) {
                Some(id) => vec![id],
                None => {
                    return self.answer_about(
                        by,
                        "commands.error.cmd_epic_popup.offline",
                        "%user% is not online.",
                        ("%user%", name),
                    );
                }
            },
        };
        let people = self.listeners(people);
        let count = people.len().to_string();
        self.tell_each(people, &popup(&picture));
        self.answer_about(
            by,
            "commands.succes.cmd_epic_popup",
            "Epic popup shown to %count% users.",
            ("%count%", &count),
        );
    }

    /// Has everybody in the hotel have been there at this hour.
    pub(super) fn call_happy_hour(&mut self) {
        let people = self.everybody();
        self.tell_each(people.iter().copied(), &alert("Happy Hour!"));
        for id in people {
            if let Some(user) = self.guest(id).map(|guest| guest.account.id) {
                self.achieve(user, "HappyHour", Step::By(1));
            }
        }
    }

    /// Has the room turn, shake, grow or flicker for everybody in it.
    pub(super) fn shake_room(&self, by: &Typist, typed: &Typed) {
        let effects = ["rotate", "shake", "zoom", "disco"];
        let typed = typed.argument(0).map(str::to_lowercase);
        let effect = (0..)
            .zip(effects)
            .find(|(_, name)| typed.as_deref() == Some(name));
        let Some((effect, _)) = effect else {
            return self.answer(
                by,
                "commands.error.cmd_roomfx.unknown",
                "Effects: rotate, shake, zoom, disco.",
            );
        };
        self.tell_each(self.people_in(by.room), &special_effect(effect));
    }

    /// Has the hotel not want to read a word any more, or not in what is before a name.
    pub(super) fn filter_word(&self, by: &Typist, typed: &Typed) {
        let Some(word) = typed.argument(0).map(str::to_owned) else {
            return self.answer(
                by,
                "commands.error.cmd_filterword.missing_word",
                "Please specify the word to filter, with an optional replacement.",
            );
        };
        let count = typed.arguments();
        let last = typed.argument(count.saturating_sub(1)).unwrap_or_default();
        let is_for_prefixes = count >= 2 && last.eq_ignore_ascii_case("prefix");
        let replacement = typed.argument(1).filter(|_| count >= 3 || !is_for_prefixes);
        let replacement = replacement.unwrap_or(&self.house.chat.mask).to_owned();
        let mut done = self
            .texts
            .say(
                "commands.succes.cmd_filterword.added",
                "Wordfilter word %word% has been added with replacement %replacement%!",
            )
            .replace("%word%", &word)
            .replace("%replacement%", &replacement);
        if is_for_prefixes {
            done.push_str(" [prefix-only]");
        }
        let id = by.id;
        self.ask_then(
            WATCH,
            move |store| {
                store.coin_word(&word, &replacement, is_for_prefixes)?;
                Ok(Subject::Words.learn(store))
            },
            move |hotel, lesson, now| match lesson {
                Ok(lesson) => {
                    hotel.notify(id, done);
                    match lesson {
                        Ok(lesson) => drop(hotel.go_by(lesson, now)),
                        Err(error) => tracing::error!(%error, "a new word is not minded yet"),
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "a word is not taken");
                    let text = "commands.error.cmd_filterword.error";
                    let otherwise = "Failed to add the word to the wordfilter. Possible duplicate?";
                    hotel.notify(id, hotel.texts.say(text, otherwise));
                }
            },
        );
    }

    /// Says what the hotel runs on.
    pub(super) fn tell_powered_by(&self, by: &Typist) {
        self.notify(by.id, POWERED_BY.to_owned());
    }

    /// Says where the figures of the hotel are.
    pub(super) fn tell_where_figures_are(&self, by: &Typist) {
        let text = "Emulator stats are available in the Nitro stats window.";
        self.notify(by.id, text.to_owned());
    }

    /// Lists what others have added to the hotel, which is nothing.
    pub(super) fn list_plugins(&self, by: &Typist) {
        let window = self.house.habits.plugin_window;
        self.tell(by.id, window.show("Plugins (0)\r"));
    }

    /// Reads those again.
    pub(super) fn reload_plugins(&self, by: &Typist) {
        let warning = "This is an unsafe command and could possibly lead to memory leaks.\r\
            It is recommended to restart the emulator in order to reload plugins.";
        self.notify(by.id, warning.to_owned());
        self.answer_about(
            by,
            "commands.succes.cmd_update_plugins",
            "Reloaded %count% plugins!",
            ("%count%", "0"),
        );
    }
}
