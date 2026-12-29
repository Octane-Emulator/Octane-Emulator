//! Tents, which keep what is said in them, and furniture that has something to say itself.

use std::collections::BTreeMap;

use super::{Emotion, Line, Voice};
use crate::floor::Position;
use crate::furniture::{ItemId, Nature};
use crate::room::Room;
use crate::room::packet::{self, Balloon};
use crate::room::visitor::{Client, VisitId, Visitor};

/// The state of something that is talking, and of something that is not.
const TALKING: &str = "1";
const SILENT: &str = "0";

/// What furniture has to do with chat.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Echoes {
    /// What stands before a line from a tent, for those who are not in it and may read it all the same.
    pub tent: String,
    /// How many squares away furniture hears people.
    pub heard_within: i32,
    /// What furniture says that has something to say, by its name.
    pub talkers: BTreeMap<String, Talker>,
}

/// What a sort of furniture says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talker {
    /// All it may say, each as likely as the next.
    pub lines: Vec<String>,
    /// The bubble it is said in.
    pub bubble: i32,
    /// Whether the bubble of whoever has it talk is used instead, if they have chosen one.
    pub gives_way: bool,
}

/// The squares of a tent.
pub(super) type Tent = Vec<Position>;

impl<C: Client> Room<C> {
    /// The tent somebody is in, if they are in one.
    pub(super) fn tent_of(&self, visit: VisitId) -> Option<Tent> {
        let position = self.visitor(visit)?.unit.position();
        let mut tents = self.ground.arrangement.floor_items().filter(|item| {
            item.item.definition.kind.nature == Nature::Tent
                && item.footprint().any(|square| square == position)
        });
        tents.next().map(|tent| tent.footprint().collect())
    }

    /// Shows a line from a tent to those outside who may read it, as far as it is meant for them.
    pub(super) fn tell_of_tent(
        &self,
        speaker: &Visitor<C>,
        line: &Line,
        balloon: Balloon,
        tent: &Tent,
        is_meant: impl Fn(&Visitor<C>) -> bool,
    ) {
        let mut readers = self
            .visitors
            .iter()
            .filter(|v| v.ears.hears_tents && !tent.contains(&v.unit.position()) && is_meant(v))
            .peekable();
        if readers.peek().is_none() {
            return;
        }
        let told = Line {
            voice: Voice::Whisper(speaker.profile.id),
            text: format!("[{}] {}", self.settings.gear.echoes.tent, line.text),
            ..line.clone()
        };
        let style = &speaker.profile.name_style;
        let packet = packet::line_in(&told, speaker.unit.id(), style, balloon);
        if let Some(packet) = self.sound(packet) {
            readers.for_each(|reader| reader.client.send(&packet));
        }
    }

    /// Has the first piece near somebody that has something to say say it, given the bubble they have chosen.
    /// It is said as if by them.
    pub(super) fn stir_talkers(&mut self, visit: VisitId, chosen: i32) {
        let Some(from) = self.visitor(visit).map(|v| v.unit.position()) else {
            return;
        };
        let echoes = &self.settings.gear.echoes;
        let within = f64::from(echoes.heard_within);
        let mut talkers = self.ground.arrangement.floor_items().filter_map(|item| {
            let definition = &item.item.definition;
            let is_listening = definition.kind.nature == Nature::Talker
                && item.item.state != TALKING
                && item.position.distance(from) <= within;
            let talker = is_listening.then(|| echoes.talkers.get(&definition.name));
            Some((item.item.id, talker??))
        });
        let first = talkers.next();
        drop(talkers);
        let Some((id, talker)) = first else { return };
        let Some(text) = self.chance.pick(&talker.lines) else {
            return;
        };
        let line = Line {
            voice: Voice::Talk,
            emotion: Emotion::of(text),
            text: text.replace(['\r', '\n'], ""),
            bubble: if talker.gives_way && chosen != 0 {
                chosen
            } else {
                talker.bubble
            },
            colour: String::new(),
            stirs: None,
        };
        if let Some(speaker) = self.visitor(visit) {
            let style = &speaker.profile.name_style;
            self.tell(packet::line(&line, speaker.unit.id(), style));
        }
        self.notice_talk(visit, id);
        self.show_talking(id, true);
        self.fall_silent_later(id);
    }

    /// Lets wired know that something has been had to talk, if by somebody who may use it.
    fn notice_talk(&mut self, visit: VisitId, id: ItemId) {
        let may_use = self.check_rights(visit).is_ok() || self.is_in_space_of(visit, id);
        let item = self.ground.arrangement.item(id);
        if item.is_some_and(|item| item.definition.states > 1) && may_use {
            self.notice_change(visit, id);
        }
    }

    /// Something begins to talk, or stops.
    pub(in crate::room) fn show_talking(&mut self, id: ItemId, is_talking: bool) {
        let state = if is_talking { TALKING } else { SILENT };
        self.ground.arrangement.set_state(id, state.to_owned());
        self.show_state(id);
    }
}
