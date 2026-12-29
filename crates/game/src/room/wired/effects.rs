//! What effects do.

use super::event::{Cause, Event, Who};
use super::news::Words;
use super::stack::Scene;
use super::teleport::GLOW;
use super::{Job, clock::PULSES};
use crate::floor::Position;
use crate::furniture::chest::is_opened;
use crate::furniture::wired::{Deed, Lift, Message, Picks, UserSource};
use crate::furniture::{Conduct, Item, ItemId, Nature, packet as furniture_packet};
use crate::room::adorning::switched;
use crate::room::chat::{Emotion, Line, Voice};
use crate::room::ledger::Entry;
use crate::room::packet::Balloon;
use crate::room::profile::NameStyle;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, packet};

/// How many pulses go by until somebody who is shown out is gone.
const UNTIL_KICKED: u64 = 4 * PULSES;

/// How many states what is only on or off has, whatever its article says.
const ON_AND_OFF: i32 = 2;

/// Furniture that wired never toggles, by the first word of its name. It has a state of its own accord:
/// whether somebody is on it.
const NEVER_TOGGLED: [&str; 12] = [
    "wf_floor_switch1",
    "wf_floor_switch2",
    "wf_antenna1",
    "wf_antenna2",
    "wf_pressureplate",
    "wf_arrowplate",
    "wf_arrowplate_8dir",
    "wf_ringplate",
    "wf_box",
    "wf_pyramid",
    "wf_tile1",
    "wf_tile2",
];

/// Furniture that it does not put in any of its states either, by the same.
const NEVER_SHUFFLED: [&str; 15] = [
    "wf_tile1",
    "wf_tile2",
    "wf_pyramid",
    "wf_box",
    "wf_arrowplate",
    "wf_arrowplate_8dir",
    "wf_pressureplate",
    "wf_ringplate",
    "wf_antenna1",
    "wf_antenna2",
    "wf_blob",
    "wf_blob2",
    "wf_button",
    "wf_button_red",
    "wf_button_x",
];

/// Furniture that it does put in any of its states, whatever its kind.
const ALWAYS_SHUFFLED: [&str; 2] = ["wf_floor_switch1", "wf_floor_switch2"];

/// Whether a piece goes by one of these names, whatever colour it is.
fn is_one_of(item: &Item, names: &[&str]) -> bool {
    let name = item.definition.name.split('*').next().unwrap_or_default();
    names.contains(&name)
}

/// Something that people read, as if it was said.
pub(super) fn line_of(text: String, bubble: i32) -> Line {
    Line {
        voice: Voice::Talk,
        emotion: Emotion::of(&text),
        text,
        bubble,
        colour: String::new(),
        stirs: None,
    }
}

impl<C: Client> Room<C> {
    /// Does what an effect does. One that cannot even begin says so, and does not light up.
    pub(super) fn carry_out(&mut self, scene: &Scene, id: ItemId, deed: &Deed) -> bool {
        if self.load.counts(id) {
            return true;
        }
        match deed {
            Deed::Toggle { picks, backwards } => {
                for item in self.furniture_for(picks, scene) {
                    self.toggle(item, *backwards, scene.event.who);
                }
            }
            Deed::Shuffle(picks) => {
                for item in self.furniture_for(picks, scene) {
                    self.put_in_any_state(item, scene.event.who);
                }
            }
            Deed::Dim => self.switch_by_wired(scene.event.who),
            Deed::ResetTimers => self.wired.reset_timers(),
            Deed::Say { message, .. } => self.show(message, scene),
            Deed::Note(note) => self.write_down_note(scene, id, note),
            Deed::Teleport {
                picks,
                users,
                is_fast,
            } => {
                let people = self.people_for(*users, scene);
                let furniture = self.furniture_for(picks, scene);
                self.take_away(&people, &furniture, *is_fast);
            }
            Deed::Kick { users, message } => {
                for who in self.people_for(*users, scene) {
                    self.show_to_the_door(who, message, scene);
                }
            }
            Deed::Call { picks, is_negative } => self.call(scene, id, picks, *is_negative),
            Deed::Signal { signal, .. } => self.send_signal(scene, id, signal),
            Deed::Message(letter) => self.send_letter(scene, id, letter),
            Deed::Frame(frame) => self.send_frame(scene, id, frame),
            Deed::Restore(_)
            | Deed::Move { .. }
            | Deed::Chase(_)
            | Deed::Flee(_)
            | Deed::Patrol(_)
            | Deed::Shift { .. }
            | Deed::Raise { .. }
            | Deed::MoveTogether(_)
            | Deed::StepTogether { .. }
            | Deed::Join { .. } => self.move_about(scene, id, deed),
            Deed::Give { .. } | Deed::Take(_) | Deed::Change { .. } | Deed::Tabulate(_) => {
                return self.deal_with_variables(scene, id, deed);
            }
            Deed::WalkTo { .. }
            | Deed::Bid { .. }
            | Deed::Push { .. }
            | Deed::PushFar { .. }
            | Deed::Freeze { .. }
            | Deed::Thaw(_)
            | Deed::Bring { .. }
            | Deed::PutOn { .. }
            | Deed::Gather { .. } => self.deal_with_people(scene, id, deed),
            Deed::Cue(cue) => self.act_out(scene, cue),
            Deed::Grant(gift) => self.grant(scene, gift),
            Deed::Raffle(raffle) => self.draw_prizes(scene, id, raffle),
            Deed::Pay(payout) => self.pay_out_of_chests(scene, id, payout),
            Deed::Deal(dealing) => self.deal(scene, id, dealing),
            Deed::Rescind(rescission) => self.rescind(scene, id, rescission),
            Deed::Play(play) => self.play_along(scene, id, play),
            Deed::Progress(progress) => self.advance(scene, progress),
            Deed::Enrol(enrolling) => self.enrol_by_wired(scene, id, *enrolling),
            Deed::Direct(directive) => self.direct(scene, directive),
            Deed::Supply(_) | Deed::Media(_) | Deed::Treat(_) | Deed::Approach(_) => {
                self.provide_with(scene, id, deed);
            }
            Deed::Look(look) => self.change_looks(scene, look),
            Deed::Tune(tuning) => self.tune(scene, id, tuning),
            Deed::Style(style) => self.style(scene, style),
            Deed::Film(film) => self.film(scene, film),
            Deed::Window(deed) => self.open_or_close(deed, scene),
        }
        true
    }

    /// The same for one that has furniture be somewhere else, or look otherwise as well.
    fn move_about(&mut self, scene: &Scene, id: ItemId, deed: &Deed) {
        match deed {
            Deed::Restore(was) => {
                let picked = was.looks.iter().map(|looks| looks.id);
                let furniture = self.furniture_from(was.source, picked, scene);
                let manner = self.manner_of(id, scene);
                self.restore(&manner, was, &furniture, scene.event.who);
            }
            Deed::Move {
                picks,
                heading,
                turn,
            } => {
                let furniture = self.furniture_for(picks, scene);
                let manner = self.manner_of(id, scene);
                self.nudge(id, &manner, furniture, *heading, *turn);
            }
            Deed::Chase(picks) => {
                let furniture = self.furniture_for(picks, scene);
                let manner = self.manner_of(id, scene);
                self.chase(id, &manner, furniture);
            }
            Deed::Flee(picks) => {
                let furniture = self.furniture_for(picks, scene);
                let manner = self.manner_of(id, scene);
                self.flee(&manner, furniture);
            }
            Deed::Patrol(patrol) => {
                let picked = patrol.courses.iter().map(|course| course.id);
                let furniture = self.furniture_from(patrol.source, picked, scene);
                let manner = self.manner_of(id, scene);
                self.patrol(id, &manner, patrol, &furniture);
            }
            Deed::Shift {
                picks,
                columns,
                rows,
            } => self.shift_from(scene, id, picks, (*columns, *rows)),
            Deed::Raise { picks, lift } => self.raise_from(scene, id, picks, *lift),
            Deed::MoveTogether(flock) => self.move_together(id, flock, scene),
            Deed::StepTogether { picks, way } => {
                let furniture = self.furniture_for(picks, scene);
                let manner = self.manner_of(id, scene);
                self.step_together(&manner, &furniture, *way);
            }
            Deed::Join { picks, side, gap } => self.join_to(scene, id, picks, *side, *gap),
            _ => {}
        }
    }

    fn join_to(&mut self, scene: &Scene, id: ItemId, picks: &Picks, side: i32, gap: u8) {
        let beside = self.furniture_for(picks, scene);
        if let Some(item) = scene.event.item {
            let manner = self.manner_of(id, scene);
            self.join(id, &manner, item, &beside, side, gap);
        }
    }

    fn shift_from(&mut self, scene: &Scene, id: ItemId, picks: &Picks, (columns, rows): (i8, i8)) {
        let furniture = self.furniture_for(picks, scene);
        let manner = self.manner_of(id, scene);
        self.shift(&manner, furniture, columns, rows);
    }

    fn raise_from(&mut self, scene: &Scene, id: ItemId, picks: &Picks, lift: Lift) {
        let furniture = self.furniture_for(picks, scene);
        let manner = self.manner_of(id, scene);
        self.raise(&manner, furniture, lift);
    }

    /// Puts something in its next state, or the one before. A box that is toggled lights up.
    fn toggle(&mut self, id: ItemId, backwards: bool, who: Option<Who>) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let definition = &item.definition;
        if let Some(chest) = &item.chest {
            if chest.is_steered() {
                let state = i32::from(!is_opened(&item.state));
                self.put_in_state(id, state.to_string(), who, false);
            }
            return;
        }
        if matches!(definition.kind.nature, Nature::Wired(_)) {
            self.flash(id);
            return;
        }
        if matches!(definition.kind.nature, Nature::Clock(_)) {
            self.toggle_clock(id, backwards);
            return;
        }
        if definition.kind.conduct == Conduct::SetPace {
            self.turn_dial(id, backwards, true);
            self.happen(Event::new(Cause::Changed, who).with(id).by_wired());
            return;
        }
        let states = if definition.kind.conduct == Conduct::Flip {
            ON_AND_OFF
        } else {
            definition.states
        };
        if states <= 1
            || !definition.kind.yields.to_change
            || is_one_of(item, &NEVER_TOGGLED)
            || self.is_held_down(id)
        {
            return;
        }
        if let Some(state) = switched(item) {
            // It goes on and off, but there is no state before one that is no number.
            if backwards {
                return;
            }
            self.voters.remove(&id);
            self.put_in_state(id, state, who, true);
            return;
        }
        let state = if item.state.is_empty() {
            Some(0)
        } else {
            item.state.parse::<i32>().ok()
        };
        let next = match (state, backwards) {
            // What has a state that is no number begins again with the first, as if somebody used it. A
            // promise is no less of one for that.
            (None, _) if definition.kind.nature == Nature::Promise => return,
            (None, true) => return,
            (None, false) => 1,
            (Some(state), true) => state.saturating_sub(1).rem_euclid(states),
            (Some(state), false) => state.saturating_add(1).rem_euclid(states),
        };
        if state != Some(next) {
            self.put_in_state(id, next.to_string(), who, false);
        }
    }

    /// Puts something in any of its states, be it the one it is in.
    fn put_in_any_state(&mut self, id: ItemId, who: Option<Who>) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let is_touched = match &item.chest {
            Some(chest) => chest.is_steered(),
            None => {
                is_one_of(item, &ALWAYS_SHUFFLED)
                    || (item.definition.kind.yields.to_change && !is_one_of(item, &NEVER_SHUFFLED))
            }
        };
        if !is_touched {
            return;
        }
        let states = if item.chest.is_some() {
            2
        } else {
            usize::try_from(item.definition.states).unwrap_or(0).max(1)
        };
        let state = self.chance.below(states).to_string();
        if state != item.state {
            self.put_in_state(id, state, who, true);
        }
    }

    /// Whether something would change its height under what stands on it.
    fn is_held_down(&self, id: ItemId) -> bool {
        let arrangement = &self.ground.arrangement;
        arrangement.floor_item(id).is_some_and(|item| {
            let is_above = |square| arrangement.at(square).any(|other| other.z > item.z);
            item.item.definition.heights.len() > 1 && item.footprint().any(is_above)
        })
    }

    /// Puts something in a state, and tells everybody: of the whole piece, or of the state alone.
    pub(in crate::room) fn put_in_state(
        &mut self,
        id: ItemId,
        state: String,
        who: Option<Who>,
        is_drawn_anew: bool,
    ) {
        self.show_new_state(id, state, is_drawn_anew);
        self.happen(Event::new(Cause::Changed, who).with(id).by_wired());
    }

    /// The same, where no trigger hears of it that waits for something to be in another state.
    pub(super) fn show_new_state(&mut self, id: ItemId, state: String, is_drawn_anew: bool) {
        self.ground.arrangement.set_state(id, state);
        if let Some(item) = self.ground.arrangement.floor_item(id).cloned() {
            // With thousands of them a client had better hear of all states at once. That is as good unless there is more to it.
            let is_plain = item.item.limited.is_none()
                && item.item.chest.is_none()
                && !item.item.definition.kind.has_heights;
            let is_drawn_anew = is_drawn_anew && !(is_plain && self.wired.news.gathers());
            if is_drawn_anew || item.item.limited.is_some() {
                self.tell(furniture_packet::floor_item_changed(&item));
                self.chest_shown(id);
            } else {
                self.wired.news.state(id);
                self.tell_at_once(true);
            }
            let squares: Vec<Position> = item.footprint().collect();
            self.tell_heights(&squares);
            if item.item.definition.kind.has_heights {
                self.lift_people(&item, &squares);
            }
            self.ledger.enter(Entry::Changed((&item).into()));
            self.heed(&item.item);
        } else if let Some(item) = self.ground.arrangement.wall_item(id) {
            self.tell(if is_drawn_anew {
                furniture_packet::wall_item_changed(item)
            } else {
                furniture_packet::item_state(id, &item.item.state)
            });
            self.ledger.enter(Entry::Changed(item.into()));
        }
    }

    /// Shows people a message, or has a bot say it.
    fn show(&mut self, message: &Message, scene: &Scene) {
        if message.text.is_empty() {
            return;
        }
        let about = self.people_for(message.users, scene);
        let named = |who: &Who| match who {
            Who::Visitor(visit) => self.visitor(*visit).map(|v| v.profile.name.clone()),
            Who::Bot(_) | Who::Pet(_) => None,
        };
        let now = self.wired.clock.now();
        if message.to_everybody {
            if about.is_empty() && message.users != UserSource::Trigger {
                return;
            }
            let name = about.iter().chain(&scene.event.who).find_map(named);
            if let Some(Who::Bot(bot)) = about.first() {
                if self.wired.ration.admits(now) {
                    let text = self.filled_in(message, &name.unwrap_or_default(), scene);
                    self.wired.news.words(Words::Speech(*bot, text));
                }
                return;
            }
            let everybody: Vec<VisitId> = self.visitors.iter().map(|v| v.visit).collect();
            for visit in everybody {
                self.show_one(visit, message, name.as_deref(), scene);
            }
            return;
        }
        for who in about {
            if let Who::Visitor(visit) = who {
                self.show_one(visit, message, None, scene);
            }
        }
    }

    /// Shows one person a message, about somebody by that name or else about themselves.
    fn show_one(&mut self, visit: VisitId, message: &Message, about: Option<&str>, scene: &Scene) {
        let now = self.wired.clock.now();
        let Some(reader) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if reader.ears.ignores_wired || !reader.ration.admits(now) {
            return;
        }
        let name = about.unwrap_or(&reader.profile.name).to_owned();
        let text = self.filled_in(message, &name, scene);
        self.wake(Who::Visitor(visit));
        let line = Line {
            emotion: Emotion::None,
            ..line_of(text, message.bubble)
        };
        if let Some(words) = self.whisper(visit, line, message.width) {
            self.wired.news.words(words);
            self.tell_at_once(true);
        }
    }

    /// What somebody is to read in a bubble over their own head.
    fn whisper(&self, visit: VisitId, line: Line, width: Option<u8>) -> Option<Words> {
        let reader = self.visitor(visit)?;
        let line = Line {
            voice: Voice::Whisper(reader.profile.id),
            ..line
        };
        let balloon = Balloon {
            width,
            ..Balloon::default()
        };
        let packet = packet::line_in(&line, reader.unit.id(), &NameStyle::default(), balloon);
        let packet = self.sound(packet)?;
        Some(Words::Message(visit, packet))
    }

    /// The text of a message with everything filled in.
    fn filled_in(&mut self, message: &Message, name: &str, scene: &Scene) -> String {
        let text = self.counted_in(&message.text, name);
        self.worded(text, scene)
    }

    /// A text with somebody's name filled in, and how many people and rooms there are in the hotel.
    pub(super) fn counted_in(&self, text: &str, name: &str) -> String {
        let census = &self.wired.census;
        text.replace("%user%", name)
            .replace("%online_count%", &census.people().to_string())
            .replace("%room_count%", &census.rooms().to_string())
    }

    /// Tells somebody goodbye and has them gone in a moment, unless they cannot be.
    fn show_to_the_door(&mut self, who: Who, message: &str, scene: &Scene) {
        let Who::Visitor(visit) = who else {
            return;
        };
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let rules = &self.settings.wired;
        let is_owner = visitor.profile.id == self.settings.owner.id;
        let why_not = if visitor.wired.is_unkickable {
            Some(rules.unkickable.clone())
        } else {
            is_owner.then(|| rules.owner_unkickable.clone())
        };
        if let Some(why_not) = why_not {
            self.let_know(visit, &why_not);
            return;
        }

        // They read an empty line where there is nothing to say.
        let message = self.worded(message.to_owned(), scene);
        self.let_know(visit, &message);
        let due = self.wired.clock.after(UNTIL_KICKED);
        self.wired.plan(due, Job::Kick(visit));
        self.glow(Who::Visitor(visit), GLOW, due);
    }

    /// Has somebody read what is said about what is done with them, before anybody hears of what else a stack does. That does
    /// not wake them.
    pub(super) fn let_know(&mut self, visit: VisitId, text: &str) {
        let line = line_of(text.replace(['\r', '\n'], ""), Message::USUAL_BUBBLE);
        if let Some(words) = self.whisper(visit, line, None) {
            self.tell_words(vec![words]);
        }
    }
}
