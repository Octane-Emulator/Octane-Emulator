//! What people are told, shown and made to say because a website asks for it.

use polaris_game::room::Order as Deed;
use polaris_game::{Command, Emotion, Line, Voice};
use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};

use super::super::{Hotel, Moment};
use crate::command::Typed;
use crate::command::packet::{alert, forward, hotel_alert};
use crate::rcon::order::{Bubble, Whom};
use crate::rcon::{Order, Outcome, Reply, packet};
use crate::shop::notice::notice;

/// Whoever holds this is told what is for the staff.
const STAFF: &str = "cmd_staffalert";
/// The highest number of a bubble that only the client knows.
const LAST_BUBBLE: i32 = 1000;

impl Hotel {
    pub(super) fn alert_for_site(&self, user: i32, text: &str) -> Reply {
        let Some(id) = self.here(user) else {
            return Reply::new(Outcome::NoUser, "");
        };
        self.tell(id, alert(text));
        Reply::done()
    }

    /// Has somebody type a command. They have to be in a room, and hear nothing of it if they may not.
    pub(super) fn type_for_site(&mut self, user: i32, line: &str, now: Moment) -> Reply {
        let Some(typed) = Typed::read(line) else {
            return Reply::refused("invalid command");
        };
        let instruction = self.vocabulary.meaning(typed.word());
        let permission = instruction.and_then(|it| it.permission);
        if !(self.house.rcon.typing).allows(permission.unwrap_or(typed.word())) {
            return Reply::refused("command not allowed");
        }
        let Some(id) = self.here(user) else {
            return Reply::new(Outcome::NoUser, "");
        };
        let is_done = instruction
            .is_some_and(|instruction| self.carry_out_for_site(id, instruction, &typed, now));
        if is_done {
            Reply::done()
        } else {
            Reply::refused("command failed")
        }
    }

    /// Those of these who want to hear what the hotel has to say.
    pub(in crate::hotel) fn listeners(&self, people: Vec<ConnectionId>) -> Vec<ConnectionId> {
        let mut people = people;
        people.retain(|&id| {
            self.guest(id)
                .is_some_and(|guest| !guest.account.preferences.blocks_alerts)
        });
        people
    }

    pub(in crate::hotel) fn tell_listeners(&self, packet: &Result<Packet, WriteError>) {
        self.tell_each(self.listeners(self.everybody()), packet);
    }

    pub(super) fn alert_everybody(&self, text: &str, link: &str) -> Reply {
        self.tell_listeners(&if link.is_empty() {
            alert(text)
        } else {
            hotel_alert(text, link)
        });
        Reply::done()
    }

    pub(super) fn alert_all_staff(&self, text: &str) -> Reply {
        let title = self.texts.say("commands.generic.cmd_staffalert.title", "");
        self.tell_holders(STAFF, &alert(&format!("{title}\r\n{text}")));
        Reply::done()
    }

    pub(super) fn show_bubble(&self, user: Option<i32>, bubble: Bubble) -> Reply {
        let here = user.map(|user| self.here(user));
        if here == Some(None) {
            return Reply::new(Outcome::NoUser, "");
        }
        let Some(details) = bubble.details else {
            return Reply::failed();
        };
        let details: Vec<(&str, &str)> = details
            .iter()
            .map(|(name, detail)| (*name, detail.as_str()))
            .collect();
        let packet = notice(&bubble.key, &details);
        match here.flatten() {
            Some(id) => self.tell(id, packet),
            None => self.tell_listeners(&packet),
        }
        Reply::done()
    }

    /// Shows a picture, and says to how many.
    pub(super) fn show_popup(&self, user: i32, picture: &str) -> Reply {
        let people = if user > 0 {
            let Some(id) = self.here(user) else {
                return Reply::new(Outcome::NoUser, "");
            };
            vec![id]
        } else {
            self.everybody()
        };
        let people = self.listeners(people);
        let count = people.len();
        self.tell_each(people, &packet::popup(picture));
        Reply::new(Outcome::Done, count.to_string())
    }

    pub(super) fn log_out_for_site(&mut self, whom: Whom, now: Moment) -> Reply {
        let id = match whom {
            Whom::Number(user) => self.here(user),
            Whom::Name(name) => self.person(&name),
        };
        let account = id.and_then(|id| Some(&self.guest(id)?.account));
        let Some((user, name)) = account.map(|account| (account.id, account.name.clone())) else {
            let text = "commands.error.cmd_disconnect.user_offline";
            return Reply::refused(self.texts.say(text, ""));
        };
        self.log_out(user, now);
        let text = "commands.succes.cmd_disconnect.disconnected";
        let told = self.texts.say(text, "").replace("%user%", &name);
        Reply::new(Outcome::Done, told)
    }

    /// Has somebody's client go to the room somebody else is in, whose door they come to as anybody does.
    pub(super) fn follow_for_site(&self, user: i32, other: i32) -> Reply {
        let Some(id) = self.here(user) else {
            return Reply::new(Outcome::NoUser, "offline");
        };
        let refusal = |text: &str| {
            let text = self.texts.say(&format!("commands.{text}"), "");
            Reply::refused(text.replace("%user%", &user.to_string()))
        };
        let Some(them) = self.here(other) else {
            return refusal("error.cmd_stalk.not_found");
        };
        let Some((room, _)) = self.whereabouts(them) else {
            return refusal("error.cmd_stalk.not_room");
        };
        if user == other {
            return refusal("generic.cmd_stalk.self");
        }
        if self.whereabouts(id).is_some_and(|(there, _)| there == room) {
            return refusal("generic.cmd_stalk.same_room");
        }
        self.tell(id, forward(room));
        Reply::done()
    }

    /// Has it look as if somebody had said something, which is not judged as what they say themselves is.
    pub(super) fn have_said(&self, order: Order) -> Reply {
        let Order::Say {
            user,
            voice,
            bubble,
            text,
        } = order
        else {
            return Reply::failed();
        };
        let Some((id, guest)) = self.here(user).and_then(|id| Some((id, self.guest(id)?))) else {
            return Reply::new(Outcome::NoUser, "offline");
        };
        let bubble = match bubble {
            None => guest.account.preferences.chat_bubble,
            Some(bubble @ 1..=LAST_BUBBLE) => bubble,
            Some(bubble) => self.editor.bubbles.known(bubble),
        };
        let voice = match voice.as_str() {
            "talk" => Voice::Talk,
            "shout" => Voice::Shout,
            "whisper" => {
                self.act(id, |visit| Command::NotifyIn(visit, text, bubble));
                return Reply::done();
            }
            _ => {
                return Reply::refused(format!(
                    "Talk type: {voice} not found! Use talk, whisper or shout!"
                ));
            }
        };
        let line = Line {
            voice,
            text,
            emotion: Emotion::None,
            bubble,
            colour: String::new(),
            stirs: None,
        };
        self.have(id, Deed::Dub(Box::new(line)));
        Reply::done()
    }
}
