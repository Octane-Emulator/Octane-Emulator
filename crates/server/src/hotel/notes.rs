//! The notes on the walls, and the commands somebody writes on one.

use polaris_game::furniture::{Mount, Nature, Owner, WallPlace, note};
use polaris_game::{Command, ItemId, VisitId, Writing};
use polaris_net::ConnectionId;

use super::{Hotel, Moment};
use crate::chat::shorten;
use crate::command::Typed;
use crate::date::DateFormat;
use crate::navigator::trim;
use crate::session::FurnitureRequest;

/// Who may have several commands carried out at once, how many, and how long each may be.
const RUNS_SEVERAL: &str = "cmd_multi";
const MOST_COMMANDS: usize = 10;
const LONGEST_COMMAND: usize = 255;

/// What begins a new line in a command that is written on a line of its own.
const LINE_BREAK: &str = "<br>";

impl Hotel {
    /// Somebody does something with a note.
    pub(super) fn with_note(&mut self, id: ConnectionId, request: FurnitureRequest, now: Moment) {
        match request {
            FurnitureRequest::Stick(item, Some(place)) => self.stick(id, item, place),
            FurnitureRequest::Write(item, colour, text) => {
                self.write_note(id, item, &colour, &text, now);
            }
            FurnitureRequest::Leave(item, colour, text) => {
                self.leave_note(id, item, &colour, &text, now);
            }
            FurnitureRequest::RunAll(lines) => self.run_all(id, &lines, now),
            FurnitureRequest::ReadNote(item) => {
                self.act(id, |visit| Command::ReadNote(visit, item));
            }
            FurnitureRequest::TearOff(item) => {
                self.act(id, |visit| Command::TearOff(visit, item));
            }
            FurnitureRequest::Stick(_, None)
            | FurnitureRequest::Handle(..)
            | FurnitureRequest::Relink(..)
            | FurnitureRequest::Dim(_) => {}
        }
    }

    fn stick(&mut self, id: ConnectionId, item: ItemId, place: WallPlace) {
        let Some((room, visit)) = self.whereabouts(id) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let is_note = guest.furniture.get(item).is_some_and(|item| {
            let definition = &item.definition;
            definition.kind.nature == Nature::Note && definition.mount == Mount::Wall
        });
        if !is_note {
            return;
        }
        if let Some(sent) = guest.furniture.send(item, visit) {
            self.tell_room(room, Command::Stick(visit, Box::new(sent), place));
        }
    }

    /// What is written on a note, with the words the hotel does not want to read replaced.
    fn on_note(&self, id: ConnectionId, text: &str) -> Option<String> {
        let account = &self.guest(id)?.account;
        Some(self.editor.censor_for(&text.replace('\t', ""), account))
    }

    fn write_note(&self, id: ConnectionId, item: ItemId, colour: &str, text: &str, now: Moment) {
        let Some(text) = self.on_note(id, text).filter(|_| item.get() > 0) else {
            return;
        };
        let (length, longest) = (text.encode_utf16().count(), self.house.notes.longest);
        if length > longest {
            let about = [
                ("%amount%", &*length.to_string()),
                ("%limit%", &*longest.to_string()),
            ];
            self.report_forgery(id, "scripter.warning.sticky.size", &about, now);
            return;
        }
        if let Some(colour) = note::colour(colour) {
            let writing = Writing {
                colour: Some(colour),
                text,
                left_to: None,
            };
            self.act(id, |visit| {
                Command::WriteNote(visit, item, Box::new(writing))
            });
        }
    }

    fn leave_note(&self, id: ConnectionId, item: ItemId, colour: &str, text: &str, now: Moment) {
        let written = self.on_note(id, text);
        let Some(text) =
            written.filter(|text| text.encode_utf16().count() <= self.house.notes.longest)
        else {
            return;
        };
        let Some((room, _)) = self.whereabouts(id) else {
            return;
        };
        let (Some(guest), Some(open)) = (self.guest(id), self.open.get(&room)) else {
            return;
        };
        let day = DateFormat::new("yyyy-MM-dd").write(now.seconds(), &self.house.timezone);
        let heading = self
            .house
            .notes
            .heading
            .replace("\\r", "\r")
            .replace("%username%", &guest.account.name)
            .replace("%timestamp%", &day);
        let writing = Writing {
            colour: note::colour(colour).filter(|&colour| colour != note::YELLOW),
            text: heading + &text,
            left_to: Some(Owner {
                id: open.record.owner_id,
                name: open.record.owner_name.as_str().into(),
            }),
        };
        self.act(id, |visit| {
            Command::WriteNote(visit, item, Box::new(writing))
        });
    }

    /// Carries out several commands, one after the other.
    fn run_all(&mut self, id: ConnectionId, lines: &str, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if !guest.account.rank.holds(RUNS_SEVERAL) {
            tracing::info!(user = guest.account.id, ?lines, "asks for several commands");
            return;
        }
        let lines: Vec<&str> = lines.trim_end_matches('\r').split('\r').collect();
        if lines.len() > MOST_COMMANDS {
            return;
        }
        for line in lines {
            let line = line.replace(LINE_BREAK, "\r");
            let line = shorten(trim(&line), LONGEST_COMMAND);
            if let Some(typed) = Typed::read(line)
                && let Some(instruction) = self.vocabulary.meaning(typed.word())
            {
                self.carry_out_for(id, instruction, &typed, true, now);
            }
        }
    }

    /// Tells somebody what the pole for notes is for.
    pub(super) fn explain_pole(&self, visit: VisitId) {
        if let Some(visit) = self.visits.get(&visit) {
            let text = self.texts.say(
                "stickypole.click.info",
                "Place a sticky note from your inventory on a wall to leave a message!",
            );
            self.notify(visit.id, text);
        }
    }
}
