//! What bots say, and how a room hears it.

use super::{BotId, Resident};
use crate::room::chat::{Emotion, Line, Voice};
use crate::room::packet::Balloon;
use crate::room::profile::NameStyle;
use crate::room::visitor::{Client, VisitId};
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
    /// What stands for whom something is said about.
    pub user_name: String,
    /// What stands for how many credits they have.
    pub credits: String,
    /// What stands for how many duckets.
    pub duckets: String,
    /// What stands for how much of what the hotel gives people first of all.
    pub points: String,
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
            user_name: "%username%".to_owned(),
            credits: "%credits%".to_owned(),
            duckets: "%pixels%".to_owned(),
            points: "%points%".to_owned(),
            owner: "%owner%".to_owned(),
            item_count: "%item_count%".to_owned(),
            name: "%name%".to_owned(),
            room_name: "%roomname%".to_owned(),
            user_count: "%user_count%".to_owned(),
        }
    }
}

impl Phrases {
    /// A text with something written wherever its sign stands, if there is a sign for it.
    pub(in crate::room) fn write(text: &str, sign: &str, value: &str) -> String {
        if sign.is_empty() {
            text.to_owned()
        } else {
            text.replace(sign, value)
        }
    }
}

/// Something a bot says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::room) struct Utterance {
    pub(in crate::room) text: String,
    /// Whether it talks or shouts, or whispers and to whom.
    pub(in crate::room) voice: Voice,
    /// How the bubble looks.
    pub(in crate::room) balloon: Balloon,
    /// Whether wired has it say that. People may miss that who have been shown a lot by wired already.
    pub(in crate::room) is_by_wired: bool,
}

impl<C: Client> Room<C> {
    /// One of a bot's own lines, with everything filled in.
    pub(super) fn fill_in(&self, line: &str, bot: &str) -> String {
        let phrases = &self.settings.bots.phrases;
        // The order they are in is the one it matters in if what stands for one thing is in another.
        let line = Phrases::write(line, &phrases.owner, &self.settings.owner.name);
        let line = Phrases::write(&line, &phrases.item_count, &self.furniture_count());
        let line = Phrases::write(&line, &phrases.name, bot);
        let line = Phrases::write(&line, &phrases.room_name, &self.settings.name);
        Phrases::write(&line, &phrases.user_count, &self.visitors.len().to_string())
    }

    /// What wired has a bot say, with all filled in that is about somebody and about the room.
    pub(in crate::room) fn fill_in_about(&self, line: &str, visit: VisitId) -> String {
        let Some(visitor) = self.visitor(visit) else {
            return line.to_owned();
        };
        let phrases = &self.settings.bots.phrases;
        let pocket = &visitor.pocket;
        let line = Phrases::write(line, &phrases.user_name, &visitor.profile.name);
        let line = Phrases::write(&line, &phrases.credits, &pocket.credits().to_string());
        let line = Phrases::write(&line, &phrases.duckets, &pocket.duckets().to_string());
        let line = Phrases::write(&line, &phrases.points, &pocket.points().to_string());
        let line = Phrases::write(&line, &phrases.owner, &self.settings.owner.name);
        let line = Phrases::write(&line, &phrases.item_count, &self.furniture_count());
        let line = Phrases::write(&line, &phrases.room_name, &self.settings.name);
        Phrases::write(&line, &phrases.user_count, &self.visitors.len().to_string())
    }

    /// How much furniture there is in the room.
    fn furniture_count(&self) -> String {
        let arrangement = &self.ground.arrangement;
        let count = arrangement.floor_items().len() + arrangement.wall_items().len();
        count.to_string()
    }

    /// Has a bot say something of its own accord, unless wired keeps it from being heard.
    pub(super) fn speak_up(&mut self, bot: BotId, text: String) {
        if !self.is_kept_from_saying(bot, &text) {
            self.speak(bot, text);
        }
        self.answer_signals();
    }

    /// Has a bot say something, to everybody who listens to bots.
    pub(in crate::room) fn speak(&mut self, bot: BotId, text: String) {
        self.utter_as_bot(
            bot,
            Utterance {
                text,
                voice: Voice::Talk,
                balloon: Balloon::default(),
                is_by_wired: false,
            },
        );
    }

    /// The same, however it does. What is whispered to somebody they hear even if they do not listen to bots, and
    /// nobody looks at it for that.
    pub(in crate::room) fn utter_as_bot(&mut self, bot: BotId, what: Utterance) {
        let Some(speaker) = self.resident(bot) else {
            return;
        };
        let (unit, from) = (speaker.unit.id(), speaker.unit.position());
        let waves = WAVES.contains(&what.text.as_str());
        let line = Line {
            voice: what.voice,
            // Bots keep a straight face, whatever smileys there are in it.
            emotion: Emotion::None,
            text: what.text,
            bubble: speaker.bot.bubble,
            colour: String::new(),
            stirs: None,
        };
        // There is no bubble with nothing in it, though people look at who would have said that.
        let is_said = !line.text.is_empty();
        let packet = packet::line_in(&line, unit, &NameStyle::default(), what.balloon);
        let Some(packet) = self.sound(packet) else {
            return;
        };
        let now = self.wired.now();
        for visitor in &mut self.visitors {
            let hears = match what.voice {
                Voice::Whisper(to) => visitor.profile.id == to,
                Voice::Talk | Voice::Shout => !visitor.ears.ignores_bots,
            };
            if is_said && hears && (!what.is_by_wired || visitor.ration.admits(now)) {
                visitor.client.send(&packet);
            }
        }
        if matches!(what.voice, Voice::Whisper(_)) {
            return;
        }
        if is_said {
            self.show_outside(&packet);
        }
        for visitor in &mut self.visitors {
            visitor.glance_at(from);
        }
        if waves {
            self.tell(packet::action(unit, WAVE));
        }
    }

    pub(in crate::room) fn resident(&self, bot: BotId) -> Option<&Resident> {
        self.residents.iter().find(|r| r.bot.id == bot)
    }
}
