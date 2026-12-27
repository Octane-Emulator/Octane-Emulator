//! What the clients are told once everything that comes of one thing has been done.
//!
//! A stack may light up a dozen boxes and turn as many lamps on. They are told of all of it in one packet,
//! and read the messages after they have seen it.

use polaris_protocol::Packet;

use super::Wired;
use crate::furniture::{ItemId, packet};
use crate::room::Room;
use crate::room::bot::BotId;
use crate::room::visitor::{Client, VisitId};

/// What there is to tell.
#[derive(Debug, Default)]
pub(super) struct News {
    /// What has another state, in the order it came by it.
    states: Vec<ItemId>,
    /// What is read, in the order it was written.
    lines: Vec<Words>,
}

/// Something that is read.
#[derive(Debug)]
pub(super) enum Words {
    /// A message for one person.
    Message(VisitId, Packet),
    /// Something a bot says aloud.
    Speech(BotId, String),
}

impl News {
    /// Something on the floor has another state.
    pub(super) fn state(&mut self, id: ItemId) {
        if !self.states.contains(&id) {
            self.states.push(id);
        }
    }

    pub(super) fn words(&mut self, words: Words) {
        self.lines.push(words);
    }
}

impl<C: Client> Room<C> {
    /// Has a box light up, or go out again.
    pub(super) fn flash(&mut self, id: ItemId) {
        let cycle = self.wired.clock.cycle();
        let Some(memory) = self.wired.memory(id) else {
            return;
        };
        if memory.may_flash(cycle) {
            let is_lit = self
                .ground
                .arrangement
                .item(id)
                .is_some_and(|item| item.state == "1");
            let state = if is_lit { "0" } else { "1" };
            self.ground.arrangement.set_state(id, state.to_owned());
            self.wired.news.state(id);
        }
    }

    /// Tells everybody what there is to tell.
    pub(super) fn tell_news(&mut self) {
        let News { states, lines } = std::mem::take(&mut self.wired.news);
        let arrangement = &self.ground.arrangement;
        let changed: Vec<_> = states
            .into_iter()
            .filter_map(|id| arrangement.floor_item(id))
            .collect();
        if !changed.is_empty() {
            self.tell(packet::item_states(&changed));
        }
        for words in lines {
            match words {
                Words::Message(visit, packet) => {
                    if let Some(visitor) = self.visitor(visit) {
                        visitor.client.send(&packet);
                    }
                }
                Words::Speech(bot, text) => self.speak(bot, text),
            }
        }
    }
}

impl Wired {
    /// Whether there is nothing to tell.
    pub(super) const fn has_news(&self) -> bool {
        !self.news.states.is_empty() || !self.news.lines.is_empty()
    }
}
