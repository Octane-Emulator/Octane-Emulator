//! What people say, and whom they do not want to hear.

use octane_game::room::packet::{Ignoring, ignoring};
use octane_game::{Command, Echoes, Emotion, Goal, Line, Rights, Talker, Voice, WiredCommand};
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::chat::{self, Entry, Ignored, Said, Tone, Verdict, Wording, packet};
use crate::command::Typed;
use crate::habits::PIRATE;
use crate::session::Session;

/// Whoever holds this is never muted.
const NEVER_MUTED: &str = "acc_nomute";
/// Whoever holds this may say as much as they like at once.
pub(super) const NEVER_FLOODS: &str = "acc_chat_no_flood";
/// Whoever holds this is not ignored, unless the hotel lets its staff be.
const NOT_IGNORED: &str = "acc_unignorable";

/// What it counts for to ignore somebody.
const IGNORES: &str = "SelfModIgnoreSeen";

/// Something about to be said.
#[derive(Debug, Clone)]
pub(super) struct Utterance {
    /// How, and to whom.
    pub(super) voice: Voice,
    pub(super) wording: Wording,
    /// The colour it is written in, or nothing.
    pub(super) colour: String,
}

impl Hotel {
    /// Somebody says something in the room they are in.
    ///
    /// It is written down as they wrote it, whatever becomes of it then: a line is most worth having
    /// when nobody was to read it. Only a [command](crate::command) is not, which is nothing they
    /// say.
    pub(super) fn say(&mut self, id: ConnectionId, said: Said, now: Moment) {
        let Some((room, _)) = self.whereabouts(id) else {
            return;
        };
        let to = match &said.tone {
            Tone::Whisper(name) => self.somebody_in(room, name),
            Tone::Talk | Tone::Shout => None,
        };
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let mute_left = guest.account.chat.mute_left(now.seconds());
        if mute_left > 0 {
            session.send(packet::muted(mute_left));
            return;
        }
        let voice = match (said.tone, to) {
            (Tone::Talk, _) => Voice::Talk,
            (Tone::Shout, _) => Voice::Shout,
            (Tone::Whisper(_), Some(to)) => Voice::Whisper(to),
            (Tone::Whisper(_), None) => return,
        };

        let account = &guest.account;
        let wording = self
            .editor
            .word(&said.text, said.bubble, account, now.seconds());
        let entry = Entry {
            room,
            from: account.id,
            to,
            text: wording.written.clone(),
            at: now.seconds(),
        };
        let mute_for = self.house.chat.mute_for_reported;
        let is_news = wording.is_reported.is_some() && guest.pace.is_to_be_reported(now.instant);
        if let Some(word) = wording.is_reported.as_ref().filter(|_| is_news) {
            self.report_by_itself(id, "Automatic WordFilter", said.text.clone(), now);
            self.tell_staff_of(id, word);
        }
        if wording.is_reported.is_some() && self.keep_quiet(id, mute_for, now) {
            self.write_down_said(entry);
            return;
        }
        let utterance = Utterance {
            voice,
            wording,
            colour: said.colour,
        };
        // Only a command is not written down.
        if self.utter(id, room, utterance, now) {
            self.write_down_said(entry);
        }
    }

    /// Somebody says something, if they may. Says whether it was that, and not a command.
    pub(super) fn utter(
        &mut self,
        id: ConnectionId,
        room: i32,
        utterance: Utterance,
        now: Moment,
    ) -> bool {
        let Utterance {
            voice,
            wording,
            colour,
        } = utterance;
        // Whoever is in too much of a hurry has said nothing at all.
        if !self.has_paused(id, now) {
            return true;
        }
        // Whose view wired shows around may have no line to type in. They are told nothing.
        if self.is_gagged(id) {
            return true;
        }
        // It counts when somebody is there to hear it, whatever becomes of it.
        if !self.is_unseen(id)
            && self.open.get(&room).is_some_and(|open| open.crowd > 1)
            && let Some(user) = self.user_on(id)
        {
            self.strive(user, Goal::Talk, now);
        }
        // What somebody says counts even if they are muted, as in the emulator.
        if !wording.text.is_empty() && self.raids_with_words(id, now) {
            return true;
        }
        if self.is_hushed(id) {
            self.act(id, Command::SayNothing);
            return true;
        }

        if let Some(left) = self.hushed_for(id, now) {
            self.tell(id, packet::muted(left));
            self.act(id, Command::SayNothing);
            return true;
        }

        let verdict = self.pace(id, &wording, now);
        if verdict == Verdict::Said
            && self.house.habits.has_eggs
            && wording.text.eq_ignore_ascii_case(PIRATE)
        {
            self.act(id, Command::SayNothing);
            self.turn_pirate(id, now);
            return true;
        }
        if verdict == Verdict::Said
            && !matches!(voice, Voice::Whisper(_))
            && let Some(typed) = Typed::read(&wording.written)
            && let Some(instruction) = self.vocabulary.meaning(typed.word())
        {
            self.act(id, Command::SayNothing);
            if self.carry_out(id, instruction, &typed, now) {
                self.act(id, |visit| {
                    WiredCommand::HearCommand(visit, wording.text).into()
                });
                return false;
            }
        }
        if self.is_silenced_by_hiding(id) {
            self.act(id, Command::SayNothing);
            return true;
        }

        let stirs = self.stirred_by(id, wording.bubble);
        let line = Line {
            voice,
            text: wording.text,
            emotion: wording.emotion,
            bubble: wording.bubble,
            colour,
            stirs,
        };
        match verdict {
            Verdict::Said => self.act(id, |visit| Command::Say(visit, Box::new(line))),
            Verdict::Dropped | Verdict::Muted(_) => self.act(id, Command::SayNothing),
        }
        true
    }

    /// Has it written down what somebody has said, if the hotel keeps that.
    pub(super) fn write_down_said(&self, entry: Entry) {
        if self.house.chat.keeps_log {
            self.desk
                .note(key(entry.room), "what was said", move |store| {
                    store.log(&entry)
                });
        }
    }

    /// Whether somebody is in a room where only those with rights may say something, and is not one
    /// of them.
    pub(super) fn is_hushed(&self, id: ConnectionId) -> bool {
        self.guest(id).is_some_and(|guest| {
            guest.stay().is_some_and(|stay| {
                stay.rights == Rights::None
                    && self.open.get(&stay.room).is_some_and(|open| open.is_muted)
            }) && !guest.account.rank.holds(NEVER_MUTED)
        })
    }

    /// Whether somebody may say nothing in the room they are in, as wired shows their view of it around.
    fn is_gagged(&self, id: ConnectionId) -> bool {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        let visit = stay.and_then(|stay| self.visits.get(&stay.visit));
        visit.is_some_and(|visit| visit.is_gagged)
    }

    /// Mutes somebody for so many seconds more, unless they never are. Says whether it did. The room they are in is told as well.
    pub(super) fn keep_quiet(&mut self, id: ConnectionId, seconds: i32, now: Moment) -> bool {
        let Some(session) = self.sessions.get_mut(&id) else {
            return false;
        };
        let Some(guest) = session.guest() else {
            return false;
        };
        let account = &mut guest.account;
        if seconds <= 0 || account.rank.holds(NEVER_MUTED) {
            return false;
        }
        account.chat.mute(seconds, now.seconds());
        let (user, until) = (account.id, account.chat.muted_until);
        let left = account.chat.mute_left(now.seconds());
        session.send(packet::silenced(left));
        session.send(packet::muted(left));
        self.desk
            .note(key(user), "a mute", move |store| store.mute(user, until));
        self.act(id, |visit| Command::Silence(visit, until));
        true
    }

    /// Lets somebody speak again who was muted. It is not written down here.
    pub(super) fn let_talk(&mut self, id: ConnectionId) {
        if let Some(guest) = self.guest_mut(id) {
            guest.account.chat.unmute();
            self.act(id, |visit| Command::Silence(visit, 0));
        }
    }

    /// For how many seconds more somebody may say nothing in the room they are in, if they may not.
    pub(super) fn hushed_for(&self, id: ConnectionId, now: Moment) -> Option<i32> {
        let left = self.room_mute_left(id, now)?;
        let may_speak = self
            .guest(id)
            .is_some_and(|guest| guest.account.rank.holds(NEVER_MUTED));
        (!may_speak).then_some(left)
    }

    /// A line as somebody says it who has not written it themselves, in the bubble they have chosen.
    pub(super) fn line_of(
        &self,
        id: ConnectionId,
        voice: Voice,
        text: String,
        now: Moment,
    ) -> Line {
        let bubble = self.guest(id).map_or(0, |guest| {
            let account = &guest.account;
            let chosen = account.preferences.chat_bubble;
            self.editor.bubbles.shown(chosen, account, now.seconds())
        });
        Line {
            voice,
            emotion: Emotion::of(&text),
            text,
            bubble,
            colour: String::new(),
            stirs: self.stirred_by(id, bubble),
        }
    }

    /// The bubble somebody has chosen, if furniture hears what is said in this one.
    fn stirred_by(&self, id: ConnectionId, bubble: i32) -> Option<i32> {
        let is_heard = self.editor.bubbles.stirs_furniture(bubble);
        let guest = self.guest(id).filter(|_| is_heard)?;
        Some(guest.account.preferences.chat_bubble)
    }

    /// What furniture has to do with chat.
    pub(super) fn echoes(&self) -> Echoes {
        let talkers = self.house.talkers.iter().map(|(name, manner)| {
            let line = |at: i32| {
                let text = format!("{name}.message.{at}");
                self.texts.say(&text, &format!("{text} not found!"))
            };
            let bubble = self.editor.bubbles.known(manner.bubble);
            let talker = Talker {
                // One more than there are said to be.
                lines: (0..=manner.lines).map(line).collect(),
                bubble,
                gives_way: self.editor.bubbles.gives_way(bubble),
            };
            (name.clone(), talker)
        });
        Echoes {
            tent: self.texts.say("hotel.room.tent.prefix", "Tent"),
            heard_within: self.house.furniture_hears,
            talkers: talkers.collect(),
        }
    }

    /// Whether somebody has waited after their last line, as they have to. If they have, this one counts.
    fn has_paused(&mut self, id: ConnectionId, now: Moment) -> bool {
        let session = self.sessions.get_mut(&id);
        let guest = session.and_then(Session::guest);
        guest.is_some_and(|guest| {
            let rules = &self.house.chat.flood;
            guest.pace.has_paused(rules, now.instant)
        })
    }

    /// What becomes of a line, given how much somebody has been saying. They are muted for it if it
    /// is too much. One of which the filter has left nothing counts, and is not said.
    fn pace(&mut self, id: ConnectionId, wording: &Wording, now: Moment) -> Verdict {
        let Some(session) = self.sessions.get_mut(&id) else {
            return Verdict::Dropped;
        };
        let Some(guest) = session.guest() else {
            return Verdict::Dropped;
        };
        let rules = &self.house.chat.flood;
        let Some(stay) = guest.stay().copied() else {
            return Verdict::Dropped;
        };
        let verdict = if wording.written.is_empty() {
            Verdict::Dropped
        } else if guest.account.rank.holds(NEVER_FLOODS) {
            Verdict::Said
        } else {
            guest
                .pace
                .count(rules, stay.protection, stay.rights, now.instant, now.millis)
        };
        if let Verdict::Muted(seconds) = verdict {
            self.keep_quiet(id, seconds, now);
        }
        if verdict == Verdict::Said && wording.text.is_empty() {
            return Verdict::Dropped;
        }
        verdict
    }

    /// Whoever in a room is called this, however it is written.
    fn somebody_in(&self, room: i32, name: &str) -> Option<i32> {
        let guest = self.guest(self.person_in(room, name)?)?;
        Some(guest.account.id)
    }

    /// A client wants to know whom its user ignores.
    pub(super) fn list_ignored(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        if let Some(guest) = session.guest() {
            let packet = packet::ignored(&guest.account.chat.ignored);
            session.send(packet);
        }
    }

    /// Hears nothing more of a user for somebody, who need not be in the hotel. Whether they do not.
    fn hears_no_more_of(&mut self, id: ConnectionId, other: i32) -> bool {
        let Some(user) = self
            .sessions
            .get_mut(&id)
            .and_then(Session::guest)
            .map(|g| g.account.id)
        else {
            return false;
        };
        if other <= 0 || other == user {
            return false;
        }
        if !self.may_be_ignored(other) {
            let refusal = self.texts.say(
                "generic.error.ignore_higher_rank",
                "You can't ignore this user.",
            );
            self.act(id, |visit| Command::Notify(visit, refusal));
            return false;
        }
        let Some(session) = self.sessions.get_mut(&id) else {
            return false;
        };
        let Some(guest) = session.guest() else {
            return false;
        };
        let (told, no_longer) = match guest.account.chat.ignore(other) {
            Ignored::Already => {
                session.send(ignoring(other, Ignoring::Begun));
                return true;
            }
            Ignored::Newly => (Ignoring::Begun, None),
            Ignored::InPlaceOf(first) => (Ignoring::BegunInPlaceOfAnother, Some(first)),
        };
        session.send(ignoring(other, told));
        self.desk.note(key(user), "whom they ignore", move |store| {
            store.ignore(user, other, no_longer)
        });
        self.prick_ears(id);
        true
    }

    /// Somebody wants to hear nothing more of a user. To ask for that in a room is the only way that is an achievement.
    pub(super) fn ignore(&mut self, id: ConnectionId, other: i32, is_in_room: bool) {
        if self.hears_no_more_of(id, other) && is_in_room {
            self.achieve_once(id, IGNORES);
        }
    }

    /// Whether somebody may be ignored. Of those who are not in the hotel nothing is known, so they may.
    pub(super) fn may_be_ignored(&mut self, user: i32) -> bool {
        let guest = self
            .connections
            .get(&user)
            .and_then(|id| self.sessions.get_mut(id))
            .and_then(Session::guest);
        self.house.chat.staff_may_be_ignored
            || !guest.is_some_and(|guest| guest.account.rank.holds(NOT_IGNORED))
    }

    /// Somebody wants to hear a user again.
    pub(super) fn stop_ignoring(&mut self, id: ConnectionId, other: i32) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        if other <= 0 {
            return;
        }
        let user = guest.account.id;
        let was_ignored = guest.account.chat.stop_ignoring(other);
        session.send(ignoring(other, Ignoring::Ended));
        if was_ignored {
            self.desk.note(key(user), "whom they ignore", move |store| {
                store.stop_ignoring(user, other)
            });
            self.prick_ears(id);
        }
    }

    /// Tells the room somebody is in what they hear from now on.
    pub(super) fn prick_ears(&mut self, id: ConnectionId) {
        if let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) {
            let ears = Box::new(chat::ears(&guest.account));
            self.act(id, |visit| Command::Hear(visit, ears));
        }
    }

    /// Somebody chooses how their chat looks: to others in which bubble, to themselves how large.
    pub(super) fn choose_bubble(
        &mut self,
        id: ConnectionId,
        bubble: i32,
        text_size: Option<i32>,
        now: Moment,
    ) {
        let Some(guest) = self.sessions.get_mut(&id).and_then(Session::guest) else {
            return;
        };
        let account = &mut guest.account;
        if self
            .editor
            .bubbles
            .may_choose(bubble, account, now.seconds())
        {
            account.preferences.chat_bubble = self.editor.bubbles.known(bubble);
        }
        if text_size.is_some() {
            account.preferences.chat_text_size = text_size;
        }
        let (user, bubble) = (account.id, account.preferences.chat_bubble);
        self.desk
            .note(key(user), "how their chat looks", move |store| {
                store.choose_bubble(user, bubble, text_size)
            });
    }
}
