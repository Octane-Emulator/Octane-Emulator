//! What friends write to each other.
//!
//! There are two ways to do so. The older one is a line in the console: it is kept for whoever is away.
//! The other is of conversations, which are read again later, and of which the client gives each letter
//! a number to hear whether it got there. Both write into the same conversations.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use octane_game::Goal;
use octane_net::ConnectionId;

use super::entrance::key;
use super::housekeeping::later;
use super::{Hotel, Message, Moment};
use crate::chat::shorten;
use crate::command::Typed;
use crate::command::packet::staff_chat;
use crate::friend::letter::{
    Addressee, Conversation, Draft, LONGEST, Letter, PICTURE, Page, Read, Sent, TEXT, Undelivered,
    Unsent, Waiting, page, read, read_all_with,
};
use crate::friend::post::{self, Delivery};
use crate::friend::{STAFF, STAFF_CHAT};
use crate::habbicon::Album;
use crate::navigator::trim;
use crate::session::LetterRequest;
use crate::store::{Store, StoreError};

/// How soon somebody may write again, to whomever.
const BETWEEN_LETTERS: Duration = Duration::from_millis(750);
/// How often what is too old is thrown away.
pub(super) const BETWEEN_CLEANINGS: Duration = Duration::from_secs(3_600);
/// The key at the desk for throwing away what is too old. Nobody waits for it.
const CLEANING: u64 = u64::MAX - 15;
/// How long the hotel remembers for whom it has made conversations of the log.
const REMEMBERS_FOR: Duration = Duration::from_secs(12 * 3_600);

/// For whom the hotel has made conversations of the log, and when.
pub(super) type BroughtAlong = HashMap<i32, Instant>;

/// Something that was sent in a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parcel {
    to: Addressee,
    number: i32,
    kind: i32,
    text: String,
    extra: String,
}

/// What was sent, and what whoever sent it has if it was a habbicon.
type Shown = (Sent, Option<Box<Album>>);

/// What somebody is to be told of a conversation, once it is known.
#[derive(Debug)]
pub enum Answer {
    /// Which ones they are in.
    Conversations(Result<Vec<Conversation>, StoreError>),
    /// What was written in one, if they are in it.
    Page(i32, Result<Option<Page>, StoreError>),
    /// How far they have read, and with whom, if that is somebody who is to know.
    Read(Option<i32>, Result<Option<Read>, StoreError>),
    /// What became of something they have sent, which their client knows by this number.
    Sent(i32, Result<Result<Shown, Unsent>, StoreError>),
    /// What was kept for them.
    HandedOver(Result<Vec<Waiting>, StoreError>),
    /// Something is kept for this friend of theirs.
    Kept(i32, Result<(), StoreError>),
}

impl Hotel {
    /// Somebody writes something, or asks what was written.
    pub(super) fn correspond(&mut self, id: ConnectionId, request: LetterRequest, now: Moment) {
        let Some(user) = self.user_on(id) else {
            return;
        };
        match request {
            LetterRequest::Write { to, text } => self.write(id, to, &text, now),
            LetterRequest::HandOver => self.ask_letters(user, Store::hand_over, Answer::HandedOver),
            LetterRequest::Invite { friends, text } => self.invite(id, &friends, &text, now),
            LetterRequest::Type { to, does } => {
                let is_friend = |friend: &ConnectionId| {
                    self.guest(id)
                        .is_some_and(|guest| guest.account.friends.has(to))
                        .then_some(*friend)
                };
                if let Some(friend) = self.connections.get(&to).and_then(is_friend) {
                    self.tell(friend, post::types(user, does));
                }
            }
            LetterRequest::ReadAllWith(other) => {
                self.bring_along(user, now);
                self.ask_letters(
                    user,
                    move |store, user| read_all_with(store, user, other),
                    move |read| Answer::Read(Some(other), read),
                );
            }
            LetterRequest::Read {
                conversation,
                letter,
            } => self.ask_letters(
                user,
                move |store, user| read(store, user, conversation, letter),
                |read| Answer::Read(None, read),
            ),
            LetterRequest::Conversations => {
                self.bring_along(user, now);
                self.ask_letters(user, Store::conversations, Answer::Conversations);
            }
            LetterRequest::Page {
                conversation,
                before,
                most,
            } => self.ask_letters(
                user,
                move |store, user| page(store, user, conversation, before, most),
                move |page| Answer::Page(conversation, page),
            ),
            LetterRequest::Send {
                conversation,
                user: other,
                number,
                kind,
                text,
                extra,
            } => {
                let is_staff = self.is_staff(id);
                let parcel = Addressee::new(conversation, other, is_staff).map(|to| Parcel {
                    to,
                    number,
                    kind,
                    text: shorten(trim(&text), LONGEST).to_owned(),
                    extra,
                });
                if let Err(why) = self.send(id, parcel, now) {
                    self.tell(id, post::unsent(number, why));
                }
            }
        }
    }

    fn ask_letters<T: Send + 'static>(
        &self,
        user: i32,
        question: impl FnOnce(&dyn Store, i32) -> Result<T, StoreError> + Send + 'static,
        answer: impl FnOnce(Result<T, StoreError>) -> Answer + Send + 'static,
    ) {
        self.desk.ask(
            key(user),
            move |store| question(store, user),
            move |found| Message::Corresponded {
                user,
                answer: answer(found),
            },
        );
    }

    fn is_staff(&self, id: ConnectionId) -> bool {
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(STAFF_CHAT))
    }

    /// Makes conversations of what somebody has in the log, unless that was done lately.
    fn bring_along(&mut self, user: i32, now: Moment) {
        let is_known = |at: &Instant| now.instant.saturating_duration_since(*at) < REMEMBERS_FOR;
        if self.brought_along.get(&user).is_some_and(is_known) {
            return;
        }
        self.brought_along.retain(|_, at| is_known(at));
        self.brought_along.insert(user, now.instant);
        self.desk.ask(
            key(user),
            move |store| store.bring_letters_along(user),
            move |done| Message::BroughtAlong { user, done },
        );
    }

    /// Conversations were made of what somebody has in the log.
    pub(super) fn brought_along(&mut self, user: i32, done: Result<(), StoreError>) {
        if let Err(error) = done {
            tracing::error!(%error, "what was written before is not among the conversations");
            self.brought_along.remove(&user);
        }
    }

    /// Whether somebody writes again too soon. If they do not, this counts.
    fn writes_too_fast(&mut self, id: ConnectionId, now: Moment) -> bool {
        let Some(guest) = self.guest_mut(id) else {
            return true;
        };
        let is_too_fast = guest
            .wrote_at
            .is_some_and(|at| now.instant.saturating_duration_since(at) < BETWEEN_LETTERS);
        if !is_too_fast {
            guest.wrote_at = Some(now.instant);
        }
        is_too_fast
    }

    pub(super) fn is_muted(&self, id: ConnectionId, now: Moment) -> bool {
        self.guest(id)
            .is_none_or(|guest| guest.account.chat.mute_left(now.seconds()) > 0)
    }

    /// What is left of a text without the words the hotel does not want to read. Whoever has written
    /// one that is muted for is.
    pub(super) fn reword(&mut self, id: ConnectionId, text: &str, now: Moment) -> String {
        let (text, mutes) = self.editor.reword(text);
        self.mute_for_words(id, mutes, now);
        text
    }

    /// The same where nothing about anybody can change meanwhile: they are muted right after this.
    pub(super) fn cleaned(&self, id: ConnectionId, text: &str) -> String {
        self.mute_for_text(id, text);
        self.editor.censor(text)
    }

    /// Has somebody muted for what they have written, right after this.
    pub(super) fn mute_for_text(&self, id: ConnectionId, text: &str) {
        let (_, mutes) = self.editor.reword(text);
        if !mutes.is_empty() {
            let mute = later(move |hotel, now| hotel.mute_for_words(id, mutes, now));
            // Nobody is left to do it when the hotel has closed.
            drop(self.inbox.send(mute));
        }
    }

    /// Mutes somebody for each word they should not have written.
    pub(super) fn mute_for_words(
        &mut self,
        id: ConnectionId,
        mutes: impl IntoIterator<Item = i32>,
        now: Moment,
    ) {
        for seconds in mutes {
            self.keep_quiet(id, seconds, now);
        }
    }

    /// Somebody writes a line to a friend, or to the staff.
    fn write(&mut self, id: ConnectionId, to: i32, text: &str, now: Moment) {
        let typed = shorten(trim(text), LONGEST).to_owned();
        let is_somebody = to > 0 || (to == STAFF && self.is_staff(id));
        if typed.is_empty() || !is_somebody {
            return;
        }
        let refusal = if self.is_muted(id, now) {
            Some(Undelivered::Muted)
        } else if self.writes_too_fast(id, now) {
            Some(Undelivered::TooFast)
        } else if self
            .guest(id)
            .is_none_or(|guest| !guest.account.friends.has(to))
        {
            Some(Undelivered::NoFriend)
        } else {
            None
        };
        if let Some(why) = refusal {
            return self.tell(id, post::undelivered(why, to, &typed));
        }
        if to == STAFF {
            return self.write_to_staff(id, &typed, now);
        }
        let Some(from) = self.user_on(id) else {
            return;
        };
        self.strive(from, Goal::WriteToFriend, now);
        let mut text = typed.clone();
        if self.house.friends.filters {
            text = self.reword(id, &typed, now);
            if text != typed {
                self.tell(id, post::worded(to, &typed, &text, now.seconds()));
            }
        }
        let keeps_log = self.house.friends.keeps_log;
        let line = text.clone();
        // It is in the conversation before the other hears of it, who may look at once.
        self.desk.ask(
            key(from),
            move |store| {
                let draft = Draft {
                    from,
                    kind: TEXT,
                    text,
                    extra: None,
                };
                if keeps_log {
                    let kept = draft.send_to(to, store, now.seconds());
                    store.log_letter(from, to, &draft.text, now.seconds())?;
                    kept.map(drop)
                } else {
                    draft.send_to(to, store, now.seconds()).map(drop)
                }
            },
            move |kept| Message::Written {
                from,
                to,
                text: line,
                at: now.seconds(),
                kept,
            },
        );
    }

    /// A line for a friend is in the conversation of the two, or could not be. They hear it all the same.
    pub(super) fn written(
        &self,
        (from, to): (i32, i32),
        text: String,
        at: i64,
        kept: Result<(), StoreError>,
    ) {
        if let Err(error) = kept {
            tracing::error!(%error, "what somebody wrote is in no conversation");
        }
        let Some(&there) = self.connections.get(&to) else {
            self.desk.ask(
                key(to),
                move |store| store.keep_letter(to, from, &text, at),
                move |kept| Message::Corresponded {
                    user: from,
                    answer: Answer::Kept(to, kept),
                },
            );
            return;
        };
        self.tell(there, post::written(from, &text, Delivery::Now));
        let is_hidden = self
            .guest(there)
            .is_some_and(|guest| guest.account.preferences.privacy.hides_online);
        if is_hidden && let Some(&id) = self.connections.get(&from) {
            self.tell(id, post::kept_for(to));
        }
    }

    /// Somebody of the staff writes a line for all the others, or types a command where they do.
    fn write_to_staff(&mut self, id: ConnectionId, text: &str, now: Moment) {
        if text.starts_with(':') {
            if let Some(typed) = Typed::read(text)
                && let Some(instruction) = self.vocabulary.meaning(typed.word())
            {
                self.carry_out(id, instruction, &typed, now);
            }
            return;
        }
        let Some(author) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let line = staff_chat(text, author.id, &author.name, &author.figure);
        let others = self.connections.values().copied();
        self.tell_each(
            others.filter(|&other| other != id && self.is_staff(other)),
            &line,
        );
    }

    /// Asks friends to come to where somebody is.
    fn invite(&mut self, id: ConnectionId, friends: &[i32], text: &str, now: Moment) {
        let text = shorten(trim(text), LONGEST);
        if text.is_empty() || self.is_muted(id, now) {
            return;
        }
        let text = self.reword(id, text, now);
        let text = shorten(trim(&text), LONGEST);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let mut asked = HashSet::new();
        let mut missed = Vec::new();
        let mut is_heard = false;
        let user = guest.account.id;
        for &friend in friends {
            if !asked.insert(friend) || friend <= 0 || !guest.account.friends.has(friend) {
                continue;
            }
            let there = self.connections.get(&friend).copied().filter(|&there| {
                self.guest(there)
                    .is_some_and(|guest| !guest.account.preferences.privacy.blocks_room_invites)
            });
            match there {
                Some(there) => {
                    self.tell(there, post::invited(user, text));
                    is_heard = true;
                }
                None => missed.push(friend),
            }
        }
        if is_heard {
            self.strive(user, Goal::InviteFriends, now);
        }
        if !missed.is_empty() {
            self.tell(id, post::not_invited(&missed));
        }
    }

    /// Somebody sends something in a conversation, or begins one with it.
    fn send(
        &mut self,
        id: ConnectionId,
        parcel: Option<Parcel>,
        now: Moment,
    ) -> Result<(), Unsent> {
        if self.is_muted(id, now) {
            return Err(Unsent::Failed);
        }
        let parcel = parcel.ok_or(Unsent::Unfit)?;
        if ![TEXT, PICTURE].contains(&parcel.kind) {
            return Err(Unsent::Unfit);
        }
        if self.writes_too_fast(id, now) {
            return Err(Unsent::Failed);
        }
        let guest = self.guest(id).ok_or(Unsent::Failed)?;
        let user = guest.account.id;
        let friends = &guest.account.friends;
        match parcel.to {
            Addressee::User(other) if !friends.has(other) => return Err(Unsent::NotAllowed),
            Addressee::Staff if !friends.has(STAFF) => return Err(Unsent::NotAllowed),
            Addressee::Staff => return self.send_to_staff(id, &parcel, now),
            _ => {}
        }
        let friends: HashSet<i32> = friends.friends.keys().copied().collect();
        let text = if self.house.friends.filters && parcel.kind == TEXT {
            self.reword(id, &parcel.text, now)
        } else {
            parcel.text
        };
        let keeps_log = self.house.friends.keeps_log;
        let (to, number) = (parcel.to, parcel.number);
        let draft = Draft {
            from: user,
            kind: parcel.kind,
            text,
            extra: Some(parcel.extra),
        };
        self.ask_letters(
            user,
            move |store, user| {
                let (millis, now) = (now.millis, now.seconds());
                let sent = match to {
                    Addressee::Conversation(conversation) => {
                        draft.send_in(conversation, &friends, store, now)?
                    }
                    Addressee::User(other) => {
                        let sent = draft.send_to(other, store, now)?;
                        if let Ok(sent) = sent.as_ref()
                            && keeps_log
                        {
                            let line = sent.picture.as_ref();
                            let line = line.map(|icon| format!(":{}:", icon.name));
                            let line = line.as_ref().unwrap_or(&draft.text);
                            store.log_letter(user, other, line, now)?;
                        }
                        sent
                    }
                    Addressee::Staff => Err(Unsent::NotAllowed),
                };
                let shown = sent.as_ref().ok().and_then(|sent| sent.picture.as_ref());
                let album = shown.map(|icon| store.use_icon(user, icon.id, millis));
                let album = album.transpose().unwrap_or_else(|error| {
                    tracing::warn!(user, %error, "it is not written down that a habbicon was used");
                    None
                });
                Ok(sent.map(|sent| (sent, album.flatten().map(Box::new))))
            },
            move |sent| Answer::Sent(number, sent),
        );
        Ok(())
    }

    /// What the staff write is in no conversation, and has no number.
    fn send_to_staff(
        &mut self,
        id: ConnectionId,
        parcel: &Parcel,
        now: Moment,
    ) -> Result<(), Unsent> {
        if parcel.kind != TEXT || parcel.text.is_empty() || !parcel.extra.is_empty() {
            return Err(Unsent::Unfit);
        }
        self.write_to_staff(id, &parcel.text, now);
        let letter = Letter {
            id: 0,
            conversation: 0,
            from: 0,
            kind: TEXT,
            text: String::new(),
            extra: String::new(),
            at: now.seconds(),
        };
        self.tell(id, post::noted(parcel.number, &letter));
        Ok(())
    }

    /// Something about somebody's conversations is known.
    pub(super) fn corresponded(&self, user: i32, answer: Answer, now: Moment) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let failed = |error: StoreError| {
            tracing::error!(%error, "what somebody has written or read is not known");
        };
        match answer {
            Answer::Conversations(Ok(conversations)) => {
                self.tell(id, post::conversations(&conversations));
            }
            Answer::Page(conversation, Ok(Some(page))) => {
                self.tell(id, post::page(conversation, &page));
            }
            Answer::Read(with, Ok(Some(read))) => {
                for member in &read.members {
                    if let Some(&there) = self.connections.get(member) {
                        self.tell(there, post::read_up_to(user, &read));
                        if with == Some(*member) {
                            self.tell(there, post::has_read(user));
                        }
                    }
                }
            }
            Answer::Sent(number, Ok(Ok((sent, album)))) => {
                self.tell(id, post::noted(number, &sent.letter));
                for other in &sent.to {
                    if let Some(&there) = self.connections.get(other) {
                        self.tell(there, post::letter(&sent.letter));
                    }
                }
                if let Some(album) = album {
                    self.tell(id, crate::habbicon::packet::own(&album));
                }
            }
            Answer::Sent(number, Ok(Err(why))) => self.tell(id, post::unsent(number, why)),
            Answer::Sent(number, Err(error)) => {
                failed(error);
                self.tell(id, post::unsent(number, Unsent::Failed));
            }
            Answer::HandedOver(Ok(waiting)) => {
                let Some(guest) = self.guest(id) else {
                    return;
                };
                for letter in waiting {
                    if guest.account.friends.has(letter.from) {
                        let ago = Delivery::Late(now.seconds().saturating_sub(letter.at));
                        self.tell(id, post::written(letter.from, &letter.text, ago));
                    }
                }
            }
            Answer::Kept(friend, Ok(())) => self.tell(id, post::kept_for(friend)),
            Answer::Page(_, Ok(None)) | Answer::Read(_, Ok(None)) => {}
            Answer::Conversations(Err(error))
            | Answer::Page(_, Err(error))
            | Answer::Read(_, Err(error))
            | Answer::HandedOver(Err(error))
            | Answer::Kept(_, Err(error)) => failed(error),
        }
    }

    /// Has what is too old thrown away, once it is time again.
    pub(super) fn clean_up(&mut self, now: Moment) {
        if now.instant < self.cleans_at {
            return;
        }
        let next = now.instant.checked_add(BETWEEN_CLEANINGS);
        self.cleans_at = next.unwrap_or(now.instant);
        self.codes_tried
            .retain(|_, tries| !tries.are_over(now.instant));
        self.throw_away_old();
    }

    /// Has some of what is too old thrown away, and then some more, until there is none. Whatever else is asked of the
    /// database comes in between.
    fn throw_away_old(&self) {
        self.ask_then(
            CLEANING,
            Store::throw_away_old_letters,
            |hotel, is_more, _| match is_more {
                Ok(true) => hotel.throw_away_old(),
                Ok(false) => {}
                Err(error) => tracing::error!(%error, "what is too old is not thrown away"),
            },
        );
    }
}
