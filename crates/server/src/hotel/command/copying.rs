//! Copying a room, keeping it as one that newcomers can begin with, and hiding its wired.

use octane_game::{Command, Rights};

use super::Typist;
use crate::command::Typed;
use crate::command::packet::forward;
use crate::hotel::Hotel;
use crate::hotel::entrance::key;
use crate::hotel::ledger::MOVABLES;

impl Hotel {
    /// Makes a room of their own after the one they are in, and has them go there.
    pub(super) fn copy_this_room(&self, by: &Typist) {
        let (room, by) = (by.room, by.clone());
        // Whatever is written down is so in the same order, and so before this.
        self.once_written_down(room, move |hotel, _| hotel.copy_room_of(room, by));
    }

    fn copy_room_of(&self, room: i32, by: Typist) {
        let (user, name) = (by.user, by.name.clone());
        self.ask_then(
            MOVABLES,
            move |store| store.copy_room(room, user, &name),
            move |hotel, made, _| {
                let made = made.inspect_err(|error| {
                    tracing::error!(room, user, %error, "a room cannot be copied");
                });
                let Ok(Some(made)) = made else {
                    return hotel.answer(
                        &by,
                        "commands.error.cmd_copyroom.failed",
                        "The room could not be copied. Nothing was changed.",
                    );
                };
                let text = hotel.texts.say(
                    "commands.success.cmd_copyroom",
                    "Room copied as room %roomid% (%items% furni, %bots% bots).",
                );
                let text = text
                    .replace("%roomid%", &made.room.to_string())
                    .replace("%items%", &made.pieces.to_string())
                    .replace("%bots%", &made.bots.to_string());
                hotel.notify(by.id, text);
                hotel.tell(by.id, forward(made.room));
            },
        );
    }

    /// Keeps the room as one that newcomers can begin with, once they have said that they are sure.
    pub(super) fn keep_as_template(&self, by: &Typist, typed: &Typed) {
        let Some(open) = self.open.get(&by.room) else {
            return;
        };
        let yes = self.texts.say("generic.yes", "Yes");
        let is_sure = typed
            .argument(0)
            .is_some_and(|word| word.to_lowercase() == yes.to_lowercase());
        if !is_sure {
            let question = self.texts.say(
                "commands.succes.cmd_setroom_template.verify",
                "Copy the current room \"%roomname%\" to room_templates? Type :setroom_template %generic.yes% to confirm.",
            );
            let question = question
                .replace("%generic.yes%", &yes)
                .replace("%roomname%", &open.record.name);
            return self.put_before(by.id, &question);
        }
        let (room, by) = (by.room, by.clone());
        self.ask_then(
            MOVABLES,
            move |store| store.keep_as_template(room),
            move |hotel, kept, _| {
                let kept = kept.inspect_err(
                    |error| tracing::error!(room, %error, "newcomers cannot begin with a room"),
                );
                let Ok(Some(kept)) = kept else {
                    return hotel.answer(
                        &by,
                        "commands.error.cmd_setroom_template",
                        "Could not save room as template. Check the server log for details.",
                    );
                };
                let text = hotel.texts.say(
                    "commands.succes.cmd_setroom_template",
                    "Room saved as template id %id% with %items% items (%skipped% skipped - item_id not in items_base).",
                );
                let text = text
                    .replace("%id%", &kept.template.to_string())
                    .replace("%items%", &kept.pieces.to_string())
                    .replace("%skipped%", &kept.left_out.to_string());
                hotel.notify(by.id, text);
            },
        );
    }

    /// Has nobody who comes in see the wired of the room, or has them see it again.
    pub(super) fn hide_wired_here(&mut self, by: &Typist) {
        if by.rights != Rights::Owner {
            return self.say_in_own_bubble(
                by.id,
                "commands.errors.cmd_hidewired.permission",
                "You don't have permission to hide wireds in this room!",
            );
        }
        let Some(open) = self.open.get_mut(&by.room) else {
            return;
        };
        open.record.hides_wired = !open.record.hides_wired;
        let (room, are_hidden) = (by.room, open.record.hides_wired);
        self.tell_room(room, Command::HideWired(are_hidden));
        self.desk
            .note(key(room), "whether wired is hidden", move |store| {
                store.hide_wired(room, are_hidden)
            });
        let (text, otherwise) = if are_hidden {
            (
                "commands.succes.cmd_hidewired.hidden",
                "Wired is now hidden.",
            )
        } else {
            ("commands.succes.cmd_hidewired.shown", "Wired is now shown.")
        };
        self.say_in_own_bubble(by.id, text, otherwise);
    }
}
