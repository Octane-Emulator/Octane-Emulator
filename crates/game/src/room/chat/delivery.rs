//! Who hears what, and what they do about it.

use octane_protocol::Packet;

use super::furniture::Tent;
use super::{Ears, Emotion, Line, Presence, Voice, mask};
use crate::floor::{Direction, Position};
use crate::room::packet::Balloon;
use crate::room::profile::NameStyle;
use crate::room::visitor::{Client, VisitId, Visitor};
use crate::room::wired::{Answer, Audience, Event, Who};
use crate::room::{Entry, Rights, Room, packet};
use crate::walking::Status;

/// How many cycles somebody looks at whoever has said something. It is five seconds, and whoever speaks does so
/// between two cycles, so that the first of them does not take all of its time.
const GLANCE_CYCLES: u32 = 11;

/// The bubble the hotel's notices are shown in.
const NOTICE_BUBBLE: i32 = 1;

/// A look at whoever has just said something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room) struct Glance {
    head: Direction,
    cycles_left: u32,
}

impl<C> Visitor<C> {
    /// Has them look at whoever says something, if they are free to and can see them from where they
    /// stand.
    pub(in crate::room) fn glance_at(&mut self, speaker: Position) {
        let is_busy = self.unit.is_walking()
            || [Status::Move, Status::Sit, Status::Lay]
                .into_iter()
                .any(|status| self.unit.status(status).is_some());
        if !is_busy
            && !self.guise.is_unseen
            && !self.idleness.is_asleep()
            && self.unit.glance_at(speaker)
        {
            self.glance = Some(Glance {
                head: self.unit.head(),
                cycles_left: GLANCE_CYCLES,
            });
        }
    }

    /// Lets some cycles go by for a look. They look ahead again once its time is up, unless they have
    /// turned their head since, or set off.
    pub(in crate::room) fn pass_glance(&mut self, cycles: u32) {
        let Some(glance) = &mut self.glance else {
            return;
        };
        glance.cycles_left = glance.cycles_left.saturating_sub(cycles);
        if glance.cycles_left > 0 {
            return;
        }
        if self.unit.head() == glance.head && !self.unit.is_walking() {
            self.unit.look_ahead();
        }
        self.glance = None;
    }
}

/// A line put into packets: for whoever hears it as it is, and what goes around it.
struct Spoken {
    line: Packet,
    balloon: Balloon,
    /// The speaker's name with their rank, and without it again.
    title: Option<(Packet, Packet)>,
}

impl<C: Client> Room<C> {
    /// Somebody says something.
    pub(in crate::room) fn say(&mut self, visit: VisitId, mut line: Line) {
        let is_silenced = |speaker: &Visitor<C>| self.is_silenced(speaker, line.voice);
        if self.visitor(visit).is_some_and(is_silenced) {
            return;
        }
        if let Voice::Whisper(to) = line.voice
            && !self.visitors.iter().any(|v| v.profile.id == to)
        {
            return;
        }
        self.say_nothing(visit);
        if line.text.is_empty() {
            return;
        }

        if let Some(bubble) = self.team_bubble(visit) {
            line.bubble = bubble;
        }

        // Bots are asked for things in words the room may not like.
        let said = line.text.clone();
        line.text = self.censored(visit, line.text);
        // They answer before anybody sees what they were told, and also where nobody does.
        if !matches!(line.voice, Voice::Whisper(_)) {
            self.command_pets(visit, &said);
        }
        let heard = line.text.clone();
        line.text
            .truncate(line.text.trim_end_matches(is_space).len());
        if line.text.is_empty() {
            line.text.push(' ');
        }

        // Wired may take them out of the tent they have said it in.
        let is_whispered = matches!(line.voice, Voice::Whisper(_));
        let tent = self.tent_of(visit).filter(|_| !is_whispered);
        let stirs = line.stirs.filter(|_| !is_whispered);
        // Wired hears that something is whispered, and not what.
        let heard = if is_whispered { "" } else { &heard };
        let answer = if self.wired.hears_lines() {
            let who = Who::Visitor(visit);
            self.answer(&Event::said(who, heard, line.voice, line.bubble))
        } else {
            Answer::default()
        };
        let audience = answer.audience.filter(|_| !is_whispered);
        let is_heard = if answer.is_hidden {
            match &audience {
                Some(audience) => self.confide(visit, line, tent.as_ref(), audience),
                None => self.keep_to_oneself(visit, line),
            }
            !is_whispered
        } else {
            let mark = audience.as_ref().and_then(Audience::mark);
            let balloon = Balloon {
                mark,
                ..Balloon::default()
            };
            if !is_whispered && line.text.contains('@') {
                self.name_aloud(visit, line.text.clone());
            }
            self.utter(visit, line, balloon, tent.as_ref(), audience.as_ref())
        };
        self.answer_signals();
        if is_heard {
            self.overhear(visit, &said);
            stirs.inspect(|&chosen| self.stir_talkers(visit, chosen));
        }
    }

    /// Has the hotel see whom a line names. Whoever is called what a bot or a pet here is, is not meant.
    fn name_aloud(&mut self, visit: VisitId, text: String) {
        let bots = self
            .residents
            .iter()
            .map(|resident| resident.bot.name.clone());
        let pets = self
            .companions
            .iter()
            .map(|companion| companion.pet.name.clone());
        let beasts = bots.chain(pets).collect();
        self.ledger.enter(Entry::Called(visit, text, beasts));
    }

    /// Has wired hear a line that nobody else does.
    pub(in crate::room) fn say_to_wired(&mut self, visit: VisitId, text: &str) {
        let is_silenced = |speaker: &Visitor<C>| self.is_silenced(speaker, Voice::Talk);
        if self.visitor(visit).is_none_or(is_silenced) || !self.wired.hears_lines() {
            return;
        }
        let text = self.censored(visit, text.to_owned());
        self.answer(&Event::uttered(Who::Visitor(visit), &text));
        self.answer_signals();
    }

    /// What somebody says, without the words that the room does not want from them.
    fn censored(&self, visit: VisitId, text: String) -> String {
        let is_unfiltered = |speaker: &Visitor<C>| speaker.presence.is_unfiltered;
        if self.visitor(visit).is_some_and(is_unfiltered) {
            return text;
        }
        mask::censor(&text, &self.settings.chat.banned_words).into_owned()
    }

    /// Has somebody say something because wired has them do it. Whoever hears them talk does, but not wired itself, nor bots
    /// and pets. Whoever may not say anything does not, and words the room does not want are not in it.
    pub(in crate::room) fn dub(&mut self, visit: VisitId, mut line: Line, balloon: Balloon) {
        let is_silenced = |speaker: &Visitor<C>| self.is_silenced(speaker, line.voice);
        if self.visitor(visit).is_none_or(is_silenced) || self.is_kept_quiet(visit) {
            return;
        }
        line.text = self.censored(visit, line.text);
        let tent = self.tent_of(visit);
        self.utter(visit, line, balloon, tent.as_ref(), None);
    }

    /// Lets everybody hear a line who can, or only those of them whom wired says. Says whether bots and pets may hear it as
    /// well.
    fn utter(
        &mut self,
        visit: VisitId,
        line: Line,
        balloon: Balloon,
        tent: Option<&Tent>,
        audience: Option<&Audience>,
    ) -> bool {
        let Some(speaker) = self.visitor(visit) else {
            return false;
        };
        let Some(spoken) = self.put_into_packets(speaker, &line, balloon) else {
            return false;
        };
        let is_meant = |listener: &Visitor<C>| {
            listener.visit == visit || audience.is_none_or(|audience| audience.has(listener.visit))
        };
        let mut hearers = Vec::new();
        for (index, listener) in self.visitors.iter().enumerate() {
            if !is_meant(listener) {
                continue;
            }
            let is_outside = tent.is_some_and(|tent| !tent.contains(&listener.unit.position()));
            if !is_outside
                && self.reaches(speaker, listener, line.voice)
                && !listener.ears.are_shut_to(speaker.profile.id)
            {
                self.deliver(speaker, listener, &line, &spoken);
                hearers.push(index);
            }
        }
        if let Some(tent) = tent {
            self.tell_of_tent(speaker, &line, balloon, tent, is_meant);
        } else if audience.is_none() {
            self.show_outside(&spoken.line);
        }
        if let Voice::Whisper(to) = line.voice {
            self.repeat_whisper(speaker, to, line);
            return false;
        }

        let from = speaker.unit.position();
        self.have_glance(&hearers, from);
        true
    }

    /// Shows a line to whoever has said it and nobody else, for wired has heard it and wants no others to.
    fn keep_to_oneself(&self, visit: VisitId, mut line: Line) {
        if let Some(speaker) = self.visitor(visit) {
            line.voice = Voice::Whisper(speaker.profile.id);
            let style = &speaker.profile.name_style;
            self.tell_one(visit, packet::line(&line, speaker.unit.id(), style));
        }
    }

    /// The same, but whom wired says gets it as well, if they are near or in the same tent.
    fn confide(&mut self, visit: VisitId, mut line: Line, tent: Option<&Tent>, to: &Audience) {
        let Some(speaker) = self.visitor(visit) else {
            return;
        };
        line.voice = Voice::Whisper(speaker.profile.id);
        let balloon = Balloon {
            mark: to.mark(),
            ..Balloon::default()
        };
        let Some(spoken) = self.put_into_packets(speaker, &line, balloon) else {
            return;
        };
        // Nothing is said of what somebody is called with their rank.
        let spoken = Spoken {
            title: None,
            ..spoken
        };
        speaker.client.send(&spoken.line);
        let from = speaker.unit.position();
        let far = f64::from(self.settings.chat.distance);
        let mut hearers = Vec::new();
        for (index, listener) in self.visitors.iter().enumerate() {
            let at = listener.unit.position();
            let is_near = match tent {
                Some(tent) => tent.contains(&at),
                None => from.distance(at) <= far,
            };
            if listener.visit != visit
                && to.has(listener.visit)
                && is_near
                && !listener.ears.are_shut_to(speaker.profile.id)
            {
                self.deliver(speaker, listener, &line, &spoken);
                hearers.push(index);
            }
        }
        self.have_glance(&hearers, from);
    }

    /// Has some people look at whoever has said something.
    fn have_glance(&mut self, hearers: &[usize], at: Position) {
        for &index in hearers {
            // Whoever says it stands on the very square, which nobody looks at from there.
            if let Some(hearer) = self.visitors.get_mut(index) {
                hearer.glance_at(at);
            }
        }
    }

    /// Somebody has done with a line, whether it was said or not: they are awake, and not typing.
    pub(in crate::room) fn say_nothing(&mut self, visit: VisitId) {
        self.wake(Who::Visitor(visit));
        if let Some(speaker) = self.visitor(visit) {
            self.tell(packet::typing(speaker.unit.id(), false));
        }
    }

    /// Somebody starts or stops typing.
    pub(in crate::room) fn type_away(&self, visit: VisitId, is_typing: bool) {
        if let Some(visitor) = self.visitor(visit) {
            self.tell(packet::typing(visitor.unit.id(), is_typing));
        }
    }

    /// The hotel tells somebody something in a bubble of their own.
    pub(in crate::room) fn notify(&self, visit: VisitId, text: String) {
        self.notify_in(visit, text, NOTICE_BUBBLE);
    }

    /// The same, in one that looks like this.
    pub(in crate::room) fn notify_in(&self, visit: VisitId, text: String, bubble: i32) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        let notice = Line {
            voice: Voice::Whisper(visitor.profile.id),
            text,
            emotion: Emotion::None,
            bubble,
            colour: String::new(),
            stirs: None,
        };
        let packet = packet::line(&notice, visitor.unit.id(), &NameStyle::default());
        self.tell_one(visit, packet);
    }

    /// Somebody hears differently from now on.
    pub(in crate::room) fn hear(&mut self, visit: VisitId, ears: Ears) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.ears = ears;
        }
    }

    /// Tells the clients of the last to come in and of everybody else whom of each other they ignore.
    pub(in crate::room) fn tell_who_ignores_whom(&self) {
        let Some((newcomer, residents)) = self.visitors.split_last() else {
            return;
        };
        for resident in residents {
            for (one, other) in [(resident, newcomer), (newcomer, resident)] {
                if one.ears.ignored.contains(&other.profile.id) {
                    let packet = packet::ignoring(other.profile.id, packet::Ignoring::Begun);
                    self.tell_one(one.visit, packet);
                }
            }
        }
    }

    fn put_into_packets(
        &self,
        speaker: &Visitor<C>,
        line: &Line,
        balloon: Balloon,
    ) -> Option<Spoken> {
        let unit = speaker.unit.id();
        let profile = &speaker.profile;
        let Presence { titled_name, .. } = &speaker.presence;
        let named = |name: &str| self.sound(packet::named(profile.id, unit, name));
        Some(Spoken {
            line: self.sound(packet::line_in(line, unit, &profile.name_style, balloon))?,
            balloon,
            title: titled_name
                .as_deref()
                .and_then(|titled| Some((named(titled)?, named(&profile.name)?))),
        })
    }

    /// Whether a line said this way gets as far as somebody.
    fn reaches(&self, speaker: &Visitor<C>, listener: &Visitor<C>, voice: Voice) -> bool {
        if listener.visit == speaker.visit {
            return true;
        }
        match voice {
            Voice::Shout => true,
            Voice::Whisper(to) => listener.profile.id == to,
            Voice::Talk => {
                let (from, to) = (speaker.unit.position(), listener.unit.position());
                speaker.presence.carries
                    || listener.rights != Rights::None
                    || from.distance(to) <= f64::from(self.settings.chat.distance)
            }
        }
    }

    /// Sends somebody a line that has reached them.
    fn deliver(&self, speaker: &Visitor<C>, listener: &Visitor<C>, line: &Line, spoken: &Spoken) {
        let is_whispered = matches!(line.voice, Voice::Whisper(_));
        let title = spoken
            .title
            .as_ref()
            .filter(|_| is_whispered || !listener.ears.draws_old_chat);

        if let Some((titled, _)) = title {
            listener.client.send(titled);
        }
        match self.veiled(speaker, listener, line, spoken.balloon) {
            Some(veiled) => listener.client.send(&veiled),
            None => listener.client.send(&spoken.line),
        }
        if let Some((_, plain)) = title {
            listener.client.send(plain);
        }
    }

    /// The line as somebody gets it who does not want to read a word that is in it.
    fn veiled(
        &self,
        speaker: &Visitor<C>,
        listener: &Visitor<C>,
        line: &Line,
        balloon: Balloon,
    ) -> Option<Packet> {
        if listener.visit == speaker.visit || listener.ears.masked.is_empty() {
            return None;
        }
        let text = mask::veil(&line.text, &listener.ears.masked, &self.settings.chat.mask);
        if text == line.text {
            return None;
        }
        let veiled = Line {
            text: text.into_owned(),
            ..line.clone()
        };
        let style = &speaker.profile.name_style;
        self.sound(packet::line_in(&veiled, speaker.unit.id(), style, balloon))
    }

    /// Shows a whisper to those it is not between who may see it.
    fn repeat_whisper(&self, speaker: &Visitor<C>, to: i32, mut line: Line) {
        let mut others = self
            .visitors
            .iter()
            .filter(|v| v.ears.hears_whispers && v.visit != speaker.visit && v.profile.id != to)
            .peekable();
        let Some(target) = self.visitors.iter().find(|v| v.profile.id == to) else {
            return;
        };
        if others.peek().is_none() {
            return;
        }
        line.text = format!("To {}: {}", target.profile.name, line.text);
        let packet = packet::line(&line, speaker.unit.id(), &speaker.profile.name_style);
        if let Some(packet) = self.sound(packet) {
            others.for_each(|other| other.client.send(&packet));
        }
    }
}

/// What the reference implementation takes for space at the end of a line.
const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}
