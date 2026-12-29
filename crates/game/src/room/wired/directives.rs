//! Telling people something, having them say or do it, and keeping them from it.

use super::effects::line_of;
use super::event::{Cause, Who};
use super::packet as wired_packet;
use super::stack::Scene;
use super::{AlertLooks, Audience};
use crate::furniture::wired::{Clicks, Dictation, Directive, Hearers, Message, Mute, UserSource};
use crate::room::chat::{Emotion, Line};
use crate::room::ledger::Entry;
use crate::room::packet::Balloon;
use crate::room::profile::NameStyle;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Rights, Room, packet};

impl<C: Client> Room<C> {
    pub(super) fn direct(&mut self, scene: &Scene, directive: &Directive) {
        match directive {
            Directive::Alert(message) => self.alert(message, scene),
            Directive::Utter(message) => self.have_talk(message, scene),
            Directive::Command(order) => self.have_carry_out(order, scene),
            Directive::Mute(mute) => self.hush(mute, scene),
            Directive::Audience(hearers) => self.say_who_hears(*hearers, scene),
            Directive::Clicks(clicks) => self.settle_clicks(*clicks, scene),
        }
    }

    /// The players a box is about.
    pub(super) fn players_for(&self, users: UserSource, scene: &Scene) -> Vec<VisitId> {
        let people = self.people_for(users, scene).into_iter();
        let players = people.filter_map(|who| match who {
            Who::Visitor(visit) => Some(visit),
            Who::Bot(_) | Who::Pet(_) => None,
        });
        players.collect()
    }

    pub(super) fn name_of_visitor(&self, visit: VisitId) -> String {
        let visitor = self.visitor(visit);
        visitor.map_or_else(String::new, |visitor| visitor.profile.name.clone())
    }

    /// Shows people a window with a message, about themselves or, if everybody is to see it, about the first it is about.
    fn alert(&mut self, message: &Message, scene: &Scene) {
        if message.text.is_empty() {
            return;
        }
        let about = self.players_for(message.users, scene);
        let (readers, name) = if message.to_everybody {
            let actor = match scene.event.who {
                Some(Who::Visitor(visit)) => Some(visit),
                _ => None,
            };
            let first = about.first().copied().or(actor);
            let first = first.filter(|&visit| self.visitor(visit).is_some());
            (
                self.visitors.iter().map(|v| v.visit).collect(),
                first.map(|visit| self.name_of_visitor(visit)),
            )
        } else {
            (about, None)
        };
        for visit in readers {
            let name = name.clone();
            let name = name.unwrap_or_else(|| self.name_of_visitor(visit));
            let census = &self.wired.census;
            let text = message
                .text
                .replace("%online%", &census.people().to_string())
                .replace("%username%", &name)
                .replace("%roomsloaded%", &census.rooms().to_string());
            let text = self.worded(text, scene);
            let is_old = self.settings.wired.alerts == AlertLooks::Old;
            self.tell_one(visit, wired_packet::alert(&text, is_old));
        }
    }

    /// Has people say something. Either only they themselves hear it, or whoever hears them talk. Neither boxes nor bots do,
    /// and it is never a command.
    fn have_talk(&mut self, message: &Message, scene: &Scene) {
        if message.text.is_empty() {
            return;
        }
        for visit in self.players_for(message.users, scene) {
            let name = self.name_of_visitor(visit);
            let text = self.counted_in(&message.text, &name);
            let text = self.worded(text, scene);
            let line = Line {
                emotion: Emotion::None,
                ..line_of(text, message.bubble)
            };
            let balloon = Balloon {
                width: message.width,
                ..Balloon::default()
            };
            if message.to_everybody {
                self.dub(visit, line, balloon);
            } else if let Some(visitor) = self.visitor(visit) {
                let unit = visitor.unit.id();
                self.tell_one(
                    visit,
                    packet::line_in(&line, unit, &NameStyle::default(), balloon),
                );
            }
            self.wake(Who::Visitor(visit));
        }
    }

    /// Whether somebody may say nothing, be it anywhere or here. If it is only them and only here, they are told for how long yet.
    pub(in crate::room) fn is_kept_quiet(&self, visit: VisitId) -> bool {
        let now = i64::from(self.wired.seconds());
        let Some(visitor) = self.visitor(visit) else {
            return true;
        };
        if visitor.silenced_until > now {
            return true;
        }
        if visitor.rights != Rights::None || visitor.presence.is_always_heard {
            return false;
        }
        if self.settings.chat.is_quiet {
            return true;
        }
        let left = visitor.muted_until.saturating_sub(now);
        if left > 0 {
            self.tell_one(visit, wired_packet::hushed(left));
        }
        left > 0
    }

    /// Asks the hotel to have people carry out a command, which it does if whoever has set the box may have it do that.
    fn have_carry_out(&mut self, order: &Dictation, scene: &Scene) {
        let who = self.players_for(order.users, scene);
        let owner = self
            .wired
            .acting
            .and_then(|id| self.ground.arrangement.item(id));
        let owner = owner.map(|item| item.owner.id);
        if who.is_empty() || order.line.is_empty() {
            return;
        }
        let author = Some(order.author).filter(|&author| author > 0).or(owner);
        self.ledger.enter(Entry::Commanded {
            who,
            by: author.unwrap_or_default(),
            line: order.line.clone(),
        });
    }

    /// Keeps people from saying anything for a while, but for those who decide something in the room, whom nobody can show
    /// out or keep quiet, and who may say nothing for longer already.
    fn hush(&mut self, mute: &Mute, scene: &Scene) {
        let now = i64::from(self.wired.seconds());
        let until = now + mute.seconds();
        for visit in self.players_for(mute.users, scene) {
            let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
                continue;
            };
            if visitor.rights != Rights::None
                || visitor.wired.is_unkickable
                || visitor.presence.is_always_heard
                || visitor.muted_until >= until
            {
                continue;
            }
            visitor.muted_until = until;
            self.ledger.enter(Entry::Muted(visit, until));
            self.tell_one(visit, wired_packet::hushed(mute.seconds()));
            if !mute.message.is_empty() {
                let name = self.name_of_visitor(visit);
                let text = self.counted_in(&mute.message, &name);
                let text = self.worded(text, scene);
                self.let_know(visit, &text);
            }
        }
    }

    /// Says who hears the line that has just been said, if it is one that has set this off.
    fn say_who_hears(&mut self, hearers: Hearers, scene: &Scene) {
        let is_of_a_line = matches!(scene.event.cause, Cause::Said | Cause::SaidName)
            && scene.event.said.is_some();
        if !is_of_a_line || !Hearers::is_colour(hearers.colour) {
            return;
        }
        let people = self.people_for(hearers.users, scene);
        let audience = self
            .wired
            .line
            .audience
            .get_or_insert_with(Audience::default);
        audience.colour = hearers.colour;
        audience.who.extend(people);
    }

    /// Tells the clients of people what becomes of their clicks.
    fn settle_clicks(&self, clicks: Clicks, scene: &Scene) {
        for visit in self.players_for(clicks.users, scene) {
            self.tell_one(visit, wired_packet::clicks(clicks.numbers()));
        }
    }
}
