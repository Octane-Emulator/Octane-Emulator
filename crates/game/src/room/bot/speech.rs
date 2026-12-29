//! What bots say, and how a room hears it.

use polaris_protocol::Packet;

use super::{BotId, Resident};
use crate::room::chat::{Emotion, Line, Voice};
use crate::room::profile::NameStyle;
use crate::room::visitor::Client;
use crate::room::{Room, packet};

/// The number of a wave, among the things a unit does once.
const WAVE: i32 = 1;

/// What bots write for a wave.
const WAVES: [&str; 2] = ["o/", "_o/"];

/// What bots say in the course of their work, and what is filled in for them in their own lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrases {
    /// What a barkeeper says who hands something over. `%key%` stands for what was asked for, and
    /// `%username%` for whom it is for.
    pub served: String,
    /// What stands for the owner of the room.
    pub owner: String,
    /// What stands for how much furniture there is.
    pub item_count: String,
    /// What stands for the bot's own name.
    pub name: String,
    /// What stands for the name of the room.
    pub room_name: String,
    /// What stands for how many people there are.
    pub user_count: String,
}

impl Default for Phrases {
    fn default() -> Self {
        Self {
            served: "Here is your %key% %username%".to_owned(),
            owner: "%owner%".to_owned(),
            item_count: "%item_count%".to_owned(),
            name: "%name%".to_owned(),
            room_name: "%roomname%".to_owned(),
            user_count: "%user_count%".to_owned(),
        }
    }
}

impl<C: Client> Room<C> {
    /// One of a bot's own lines, with everything filled in.
    pub(super) fn fill_in(&self, line: &str, bot: &str) -> String {
        let phrases = &self.settings.bots.phrases;
        let arrangement = &self.ground.arrangement;
        let furniture = arrangement.floor_items().len() + arrangement.wall_items().len();
        [
            (&phrases.owner, self.settings.owner.name.to_string()),
            (&phrases.item_count, furniture.to_string()),
            (&phrases.name, bot.to_owned()),
            (&phrases.room_name, self.settings.name.clone()),
            (&phrases.user_count, self.visitors.len().to_string()),
        ]
        .into_iter()
        .filter(|(sign, _)| !sign.is_empty())
        .fold(line.to_owned(), |line, (sign, value)| {
            line.replace(sign.as_str(), &value)
        })
    }

    /// Has a bot say something, to everybody who listens to bots.
    pub(in crate::room) fn speak(&mut self, bot: BotId, text: String) {
        let Some(speaker) = self.resident(bot) else {
            return;
        };
        let (unit, from) = (speaker.unit.id(), speaker.unit.position());
        let waves = WAVES.contains(&text.as_str());
        let line = Line {
            voice: Voice::Talk,
            // Bots keep a straight face, whatever smileys there are in it.
            emotion: Emotion::None,
            text,
            bubble: speaker.bot.bubble,
            colour: String::new(),
            stirs: None,
        };
        let Some(packet) = self.sound(packet::line(&line, unit, &NameStyle::default())) else {
            return;
        };
        self.tell_listeners(&packet);
        for visitor in &mut self.visitors {
            visitor.glance_at(from);
        }
        if waves {
            self.tell(packet::action(unit, WAVE));
        }
    }

    /// Tells everybody who does not ignore bots.
    fn tell_listeners(&self, packet: &Packet) {
        for visitor in self.visitors.iter().filter(|v| !v.ears.ignores_bots) {
            visitor.client.send(packet);
        }
        self.show_outside(packet);
    }

    pub(super) fn resident(&self, bot: BotId) -> Option<&Resident> {
        self.residents.iter().find(|r| r.bot.id == bot)
    }
}
