//! Taking hold of what people see of the room, and showing it around.
//!
//! What is on the [view](View) of somebody is with them, and gone when they leave: no newcomer finds anything there. While
//! wired shows it around they may not be able to walk, to say something or to use anything, and most of what can be shown on
//! it only is as long as that lasts. A bubble that something or somebody says on it comes to its end in one way or another, and
//! that may change a variable of whoever sees it.

use super::event::{Cause, Event, Who};
use super::film_packet::{Operation, Shown, Spot, operations};
use super::stack::Scene;
use super::variables::endings::{By, Outcome};
use super::{Sway, clock};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Darkness, Ending, Film, FilmSpeech, Focus, Guidance, Measure, Quantifier, Shot, UserSource,
    Variable,
};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};

/// The keys of what clients say when something needs somebody's view to be shown around that is not, and when there are too
/// many bubbles on it.
pub(super) const NOT_GUIDED: &str = "camera_not_controlled";
pub(super) const TOO_MANY: &str = "cinematic_speech_limit";

/// How many bubbles there can be on one view.
const MOST_BUBBLES: usize = 20;

/// How many thousandths of a second a client may be ahead of the room with when something is over.
const AHEAD: u64 = 250;

/// How many thousandths of a second a pulse has.
const PULSE: u64 = 50;

/// What is on the view of somebody.
#[derive(Debug, Default)]
pub(in crate::room) struct View {
    /// What they can still do, if wired shows it around.
    guidance: Option<Guidance>,
    /// What is said on it, in the order it was.
    bubbles: Vec<Bubble>,
}

/// Something that is said on the view of somebody, until it comes to its end.
#[derive(Debug)]
struct Bubble {
    id: i32,
    /// Who says it.
    speaker: (i32, i32),
    /// The pulse the cycle began in that it was shown in.
    since: u64,
    closes_after: Option<u16>,
    goes_on_after: Option<u16>,
    /// For which endings something comes of it, and what.
    endings: u8,
    outcome: Option<Box<Outcome>>,
}

impl View {
    /// Whether wired shows it around.
    pub(in crate::room) const fn is_guided(&self) -> bool {
        self.guidance.is_some()
    }

    /// Whether whoever it is walks by clicking.
    pub(in crate::room) fn may_walk(&self) -> bool {
        self.guidance.is_none_or(|guidance| guidance.may_walk)
    }

    /// Whether they say anything in the room.
    pub(in crate::room) fn may_talk(&self) -> bool {
        self.guidance.is_none_or(Guidance::may_talk)
    }

    /// Whether they use furniture.
    pub(in crate::room) fn may_use(&self) -> bool {
        self.guidance.is_none_or(|guidance| guidance.may_use)
    }
}

impl Bubble {
    /// Whether a client can say that it has come to its end like this, by when a cycle has begun. As the room does not know
    /// how far into one something has been, it takes the longest it can have been there.
    fn may_end(&self, ending: Ending, cycle_began: u64) -> bool {
        let pulses = cycle_began.saturating_sub(self.since) + clock::PULSES;
        let been_there = pulses * PULSE + AHEAD;
        let is_over = |after: Option<u16>| after.is_some_and(|after| been_there >= after.into());
        match ending {
            Ending::Next => is_over(self.goes_on_after),
            Ending::Timeout => is_over(self.closes_after),
            _ => true,
        }
    }
}

impl<C: Client> Room<C> {
    /// Does what an effect does with the view of people.
    pub(super) fn film(&mut self, scene: &Scene, film: &Film) {
        match &film.shot {
            Shot::Take(guidance) => {
                for visit in self.whose_views(film.viewers, scene) {
                    self.guide(visit, Some(*guidance));
                    self.show_on(visit, &[Operation::take(*guidance)]);
                }
            }
            Shot::GiveBack { time, ends_all } => {
                for visit in self.whose_views(film.viewers, scene) {
                    self.guide(visit, None);
                    self.end_all_bubbles(visit, Some(Ending::Closed));
                    self.show_on(visit, &[Operation::give_back(*time, *ends_all)]);
                }
            }
            Shot::Shake { time, strength } => {
                self.show_guided(film, scene, &Operation::shake(*time, *strength));
            }
            Shot::Zoom { time, size } => {
                self.show_guided(film, scene, &Operation::zoom(*time, *size));
            }
            Shot::Move { time, easing, to } => {
                self.send_to(film, *to, scene, |spot| {
                    Operation::go_to(*time, *easing, spot)
                });
            }
            Shot::Follow(whom) => self.send_to(film, *whom, scene, Operation::follow),
            Shot::Tint(tint) => {
                for visit in self.whose_views(film.viewers, scene) {
                    if !tint.needs_guidance() || self.is_guided_or_told(visit) {
                        self.show_on(visit, &[Operation::tint(*tint)]);
                    }
                }
            }
            Shot::Darken(darkness) => self.darken(film, darkness, scene),
            Shot::Speak(speech) => self.say_on_views(film, speech, scene),
            Shot::Silence(whom) => self.silence_speakers(film, *whom, scene),
        }
    }

    /// The people whose view a box is about, each once.
    fn whose_views(&self, users: UserSource, scene: &Scene) -> Vec<VisitId> {
        let mut viewers = Vec::new();
        for visit in self.players_for(users, scene) {
            if !viewers.contains(&visit) {
                viewers.push(visit);
            }
        }
        viewers
    }

    /// Whether wired shows the view of somebody around.
    pub(super) fn is_guided(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.view.is_guided())
    }

    /// The same, where whoever has rights in the room is told if it does not.
    pub(super) fn is_guided_or_told(&mut self, visit: VisitId) -> bool {
        let is_guided = self.is_guided(visit);
        if !is_guided {
            self.fail(NOT_GUIDED);
        }
        is_guided
    }

    /// Whether wired shows the views of people around, or not if that is wanted. Of nobody neither is so.
    pub(super) fn are_guided(
        &self,
        users: UserSource,
        quantifier: Quantifier,
        scene: &Scene,
        wants: bool,
    ) -> bool {
        let viewers = self.whose_views(users, scene);
        !viewers.is_empty() && quantifier.holds(viewers, |visit| self.is_guided(visit)) == wants
    }

    /// Something is done with somebody's view.
    fn show_on(&self, visit: VisitId, done: &[Operation]) {
        self.tell_one(visit, operations(self.id.get(), done));
    }

    /// The same for all a box is about whose view is shown around.
    fn show_guided(&mut self, film: &Film, scene: &Scene, done: &Operation) {
        for visit in self.whose_views(film.viewers, scene) {
            if self.is_guided_or_told(visit) {
                self.show_on(visit, std::slice::from_ref(done));
            }
        }
    }

    /// The view of somebody is shown around from now on, or not any more. The hotel has to know whether they may say
    /// anything, for it goes through that first.
    fn guide(&mut self, visit: VisitId, guidance: Option<Guidance>) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let could_talk = visitor.view.may_talk();
        visitor.view.guidance = guidance;
        let may_talk = visitor.view.may_talk();
        if could_talk != may_talk {
            self.ledger.enter(Entry::Gagged(visit, !may_talk));
        }
    }

    /// The furniture or the people that a view goes to, or that say something on it, as they are now.
    fn spots(&self, film: &Film, focus: Focus, scene: &Scene) -> Vec<Spot> {
        let mut spots: Vec<Spot> = Vec::new();
        let mut add = |spot: Option<Spot>| {
            spots.extend(spot.filter(|spot| spots.iter().all(|other| other.what != spot.what)));
        };
        if focus.is_somebody {
            for who in self.people_for(focus.users, scene) {
                add(self.unit_of(who).map(Spot::somebody));
            }
            return spots;
        }
        let arrangement = &self.ground.arrangement;
        for id in self.others_for(&film.furniture(focus.furni), scene) {
            let floor = arrangement.floor_item(id).map(Spot::piece);
            add(floor.or_else(|| arrangement.wall_item(id).map(|_| Spot::on_wall(id))));
        }
        spots
    }

    /// Has the view of each go to something, all to something else as long as there is enough.
    fn send_to(
        &mut self,
        film: &Film,
        focus: Focus,
        scene: &Scene,
        operation: impl Fn(Spot) -> Operation,
    ) {
        let mut spots = self.spots(film, focus, scene);
        if spots.is_empty() {
            return;
        }
        let mut viewers = self.whose_views(film.viewers, scene);
        viewers.retain(|&visit| self.is_guided_or_told(visit));
        self.chance.shuffle(&mut spots);
        for (visit, spot) in viewers.into_iter().zip(spots.into_iter().cycle()) {
            self.show_on(visit, &[operation(spot)]);
        }
    }

    /// Has it get dark for people, or light again. Nothing happens if it goes by a variable that nothing has.
    fn darken(&mut self, film: &Film, darkness: &Darkness, scene: &Scene) {
        let (amount, radius, spot) = if darkness.is_over {
            (darkness.amount.number, darkness.radius.number, None)
        } else {
            let amount = self.measure(film, &darkness.amount, scene);
            let radius = self.measure(film, &darkness.radius, scene);
            let (Some(amount), Some(radius)) = (amount, radius) else {
                return;
            };
            let spots = self.spots(film, darkness.spot, scene);
            let spot = self.chance.pick(&spots).copied();
            (Darkness::amount(amount), Darkness::radius(radius), spot)
        };
        let numbers = [
            darkness.is_over.into(),
            amount,
            radius,
            darkness.shape.into(),
            darkness.edge.into(),
            darkness.is_slow.into(),
        ];
        let dark = Operation::darken(numbers, spot);
        for visit in self.whose_views(film.viewers, scene) {
            self.show_on(visit, std::slice::from_ref(&dark));
        }
    }

    fn measure(&mut self, film: &Film, measure: &Measure, scene: &Scene) -> Option<i32> {
        if !measure.is_variable {
            return Some(measure.number);
        }
        self.any_number(&film.subject(measure)?, scene)
    }

    /// Has furniture or people say something on the views of others.
    fn say_on_views(&mut self, film: &Film, speech: &FilmSpeech, scene: &Scene) {
        let speakers = self.spots(film, speech.speakers, scene);
        if speakers.is_empty() {
            return;
        }
        let viewers = self.whose_views(film.viewers, scene);
        let outcome = if viewers.is_empty() {
            None
        } else {
            self.outcome_of(film, speech, scene).map(Box::new)
        };
        for visit in viewers {
            let name = self.name_of_visitor(visit);
            let text = speech.text.replace("%user%", &name);
            let text = if text.contains("$(") {
                self.worded(text, scene)
            } else {
                text
            };
            if !self.is_guided_or_told(visit) {
                continue;
            }
            let text = FilmSpeech::shown(&text);
            let mut shown = Vec::new();
            for speaker in &speakers {
                let id = self.wired.next_bubble();
                let bubble = Bubble {
                    id,
                    speaker: speaker.what,
                    since: self.wired.cycle_began(),
                    closes_after: speech.closes.then_some(speech.closes_after),
                    goes_on_after: speech.goes_on.then_some(speech.goes_on_after),
                    endings: speech.endings,
                    outcome: outcome.clone(),
                };
                let packet = Operation::speak(Shown {
                    id,
                    speaker: speaker.what,
                    closes_after: bubble.closes_after,
                    goes_on_after: bubble.goes_on_after,
                    is_gradual: speech.is_gradual,
                    is_right: speech.is_right,
                    text: text.clone(),
                });
                if self.put_up(visit, bubble) {
                    shown.push(packet);
                }
            }
            if shown.len() < speakers.len() {
                self.fail(TOO_MANY);
            }
            if !shown.is_empty() {
                self.show_on(visit, &shown);
            }
        }
    }

    /// What comes of it when something that is said on a view is over.
    fn outcome_of(&self, film: &Film, speech: &FilmSpeech, scene: &Scene) -> Option<Outcome> {
        let Some(Variable::Made(variable)) = speech.variable else {
            return None;
        };
        if speech.endings == 0 {
            return None;
        }
        let by = if speech.by.is_variable {
            let what = film.subject(&speech.by);
            By::Variable(what.map(|what| Box::new(self.refer_later(what, scene))))
        } else {
            By::Number(speech.by.number)
        };
        Some(Outcome {
            variable: self.meant(variable, scene)?,
            operation: speech.operation,
            by,
        })
    }

    /// Puts a bubble on somebody's view, in place of the one that its speaker has there. Says whether there was room.
    fn put_up(&mut self, visit: VisitId, bubble: Bubble) -> bool {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return false;
        };
        let bubbles = &mut visitor.view.bubbles;
        let is_theirs = |other: &Bubble| other.speaker == bubble.speaker;
        let replaced = bubbles
            .iter()
            .position(is_theirs)
            .map(|at| bubbles.remove(at));
        if replaced.is_none() && bubbles.len() >= MOST_BUBBLES {
            return false;
        }
        bubbles.push(bubble);
        if let Some(replaced) = replaced {
            self.end_with(visit, &replaced, Ending::Replaced);
        }
        true
    }

    /// Takes away what furniture or people say on the views of others. Clients are told of each, whether it does or not.
    fn silence_speakers(&mut self, film: &Film, focus: Focus, scene: &Scene) {
        let speakers = self.spots(film, focus, scene);
        if speakers.is_empty() {
            return;
        }
        for visit in self.whose_views(film.viewers, scene) {
            if !self.is_guided_or_told(visit) {
                continue;
            }
            for speaker in &speakers {
                self.end_bubbles(visit, Ending::Closed, |bubble| {
                    bubble.speaker == speaker.what
                });
            }
            let gone = speakers.iter().map(|speaker| speaker.what);
            let gone: Vec<Operation> = gone.map(Operation::silence).collect();
            self.show_on(visit, &gone);
        }
    }

    /// Ends all bubbles on somebody's view, with nothing coming of them if it is not said how.
    fn end_all_bubbles(&mut self, visit: VisitId, ending: Option<Ending>) {
        let Some(ending) = ending else {
            if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
                visitor.view.bubbles.clear();
            }
            return;
        };
        self.end_bubbles(visit, ending, |_| true);
    }

    fn end_bubbles(&mut self, visit: VisitId, ending: Ending, which: impl Fn(&Bubble) -> bool) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let bubbles = std::mem::take(&mut visitor.view.bubbles);
        let (ended, others) = bubbles.into_iter().partition(|bubble| which(bubble));
        visitor.view.bubbles = others;
        let ended: Vec<Bubble> = ended;
        for bubble in ended {
            self.end_with(visit, &bubble, ending);
        }
    }

    /// A bubble has come to its end, and something may come of that.
    fn end_with(&mut self, visit: VisitId, bubble: &Bubble, ending: Ending) {
        if bubble.endings & ending.bit() != 0
            && let Some(outcome) = &bubble.outcome
        {
            self.bring_about(visit, outcome);
        }
    }

    /// Whoever goes by a number has left the room. What they have said on the views of others is over.
    pub(in crate::room) fn end_speeches_of(&mut self, unit: i32) {
        let speaker = Spot::who(unit);
        let viewers: Vec<VisitId> = self.visitors.iter().map(|v| v.visit).collect();
        for visit in viewers {
            self.end_bubbles(visit, Ending::SpeakerGone, |bubble| {
                bubble.speaker == speaker
            });
        }
    }

    /// Somebody's client says that a bubble has come to its end, by one of its numbers for how. It only counts once, and not
    /// before its time.
    pub(super) fn conclude_speech(&mut self, visit: VisitId, room: i32, (id, how): (i32, i32)) {
        let ending = match how {
            0 => Ending::Next,
            1 => Ending::Timeout,
            2 => Ending::SpeakerGone,
            _ => return,
        };
        let cycle_began = self.wired.cycle_began();
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
        let Some(visitor) = visitor.filter(|_| room == self.id.get()) else {
            return;
        };
        let bubbles = &mut visitor.view.bubbles;
        let ended = bubbles
            .iter()
            .position(|bubble| bubble.id == id && bubble.may_end(ending, cycle_began));
        let Some(bubble) = ended.map(|at| bubbles.remove(at)) else {
            return;
        };
        // Their client cannot find who is speaking, but the room can.
        if ending == Ending::SpeakerGone && self.is_speaker_there(bubble.speaker) {
            return;
        }
        self.end_with(visit, &bubble, ending);
    }

    fn is_speaker_there(&self, speaker: (i32, i32)) -> bool {
        if let Some(unit) = Spot::unit(speaker) {
            self.everybody().any(|(_, other)| other.id() == unit)
        } else {
            let id = ItemId::new(speaker.1);
            self.ground.arrangement.item(id).is_some()
        }
    }

    /// Somebody wants to have their view back. They get it if they may skip what they are shown, or if they set the boxes of
    /// the room and do not try it out.
    pub(super) fn skip_scene(&mut self, visit: VisitId) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let Some(guidance) = visitor.view.guidance else {
            return;
        };
        let sets_boxes = visitor.wired.may_set != Sway::Nothing && !visitor.wired.tries_out;
        if !guidance.may_skip && !sets_boxes {
            return;
        }
        self.guide(visit, None);
        self.end_all_bubbles(visit, None);
        self.show_on(visit, &[Operation::give_back(guidance.time, false)]);
        self.happen(Event::new(Cause::Skipped, Some(Who::Visitor(visit))));
    }
}
