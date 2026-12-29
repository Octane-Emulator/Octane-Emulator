//! What comes of naming people in what is said aloud.

use std::collections::HashMap;

use polaris_game::{Command, VisitId};
use polaris_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment};
use crate::mention::records::Told;
use crate::mention::{
    Calling, Crowd, Hears, Mention, NAMES_EVERYBODY, NAMES_FRIENDS, Present, choose, packet,
};
use crate::session::MentionRequest;

/// The bubble in which somebody hears that they may not.
const NOTICE_BUBBLE: i32 = 1;

/// When people have last done something about naming people, in milliseconds. It outlasts their stay.
#[derive(Debug, Default)]
pub(super) struct Callers {
    /// Named somebody.
    named: HashMap<i32, i64>,
    /// Named more than one.
    crowds: HashMap<i32, i64>,
    /// Looked at who has named them.
    lists: HashMap<i32, i64>,
    /// Looked further back.
    pages: HashMap<i32, i64>,
}

/// Whether so long has not gone by yet.
fn is_soon(last: &HashMap<i32, i64>, user: i32, pause: i64, now: Moment) -> bool {
    last.get(&user)
        .is_some_and(|last| now.millis.saturating_sub(*last) < pause)
}

/// Forgets whoever has waited long enough, and keeps that this user has done it now.
fn mark(last: &mut HashMap<i32, i64>, user: i32, pause: i64, now: Moment) {
    last.retain(|_, last| now.millis.saturating_sub(*last) < pause);
    last.insert(user, now.millis);
}

impl Hotel {
    /// Something has been said aloud in a room that may name somebody, in a room with these bots and pets.
    pub(super) fn name_people(
        &mut self,
        room: i32,
        visit: VisitId,
        text: &str,
        beasts: &[String],
        now: Moment,
    ) {
        let Some(id) = self.visits.get(&visit).map(|visit| visit.id) else {
            return;
        };
        let care = &self.house.mentions;
        let Some(guest) = self.guest(id).filter(|_| care.is_on) else {
            return;
        };
        let account = &guest.account;
        let by = account.id;
        if is_soon(&self.callers.named, by, care.pause, now) {
            return;
        }
        let mut calling = Calling::read(text, &care.words);
        let is_allowed = match calling.crowd {
            Some(Crowd::Everybody) => account.rank.holds(NAMES_EVERYBODY),
            Some(Crowd::Friends) => account.rank.holds(NAMES_FRIENDS),
            Some(Crowd::Room) | None => true,
        };
        if !is_allowed {
            calling.crowd = None;
            let refusal = self.texts.say(
                "mentions.permission.denied",
                "You are not allowed to mention everyone or all your friends.",
            );
            self.act(id, |visit| Command::NotifyIn(visit, refusal, NOTICE_BUBBLE));
        }
        let is_crowd = calling.crowd.is_some();
        if (!is_crowd && calling.names.is_empty())
            || (is_crowd && is_soon(&self.callers.crowds, by, care.crowd_pause, now))
        {
            return;
        }

        let minds_blocks = self.house.trading.minds_blocks;
        let mut people: Vec<Present<'_>> = Vec::new();
        for session in self.connections.values() {
            let Some(them) = self.guest(*session) else {
                continue;
            };
            let chat = &them.account.chat;
            let shuns = chat.ignored.contains(&by) || (minds_blocks && chat.blocked.contains(&by));
            let likes = &them.account.preferences;
            people.push(Present {
                id: them.account.id,
                name: &them.account.name,
                is_here: them.stay().is_some_and(|stay| stay.room == room),
                is_friend: account.friends.friends.contains_key(&them.account.id),
                hears: if likes.shuns_mentions || shuns {
                    Hears::Nothing
                } else if likes.shuns_crowds {
                    Hears::Names
                } else {
                    Hears::Crowds
                },
            });
        }
        people.sort_unstable_by_key(|person| person.id);
        let chosen = choose(&calling, by, &people, beasts, care.most);
        if chosen.present.is_empty() && chosen.absent.is_empty() {
            return;
        }

        let name = self.open.get(&room).map(|open| open.record.name.clone());
        let told = Told {
            mention: Mention {
                id: 0,
                by,
                name: account.name.clone(),
                figure: account.figure.clone(),
                room,
                room_name: name.unwrap_or_default(),
                text: text.to_owned(),
                kind: i32::from(is_crowd),
                at: i32::try_from(now.seconds()).unwrap_or(i32::MAX),
                is_read: false,
            }
            .shortened(),
            present: chosen.present,
            absent: chosen.absent,
            most: care.most,
            minds_blocks,
        };
        if !told.present.is_empty() {
            self.has_named(by, is_crowd, now);
        }
        let mention = told.mention.clone();
        self.ask_then(
            key(by),
            move |store| store.name_people(&told),
            move |hotel, written, now| match written {
                Ok(written) => {
                    if !written.is_empty() {
                        hotel.has_named(by, is_crowd, now);
                    }
                    hotel.tell_named(&mention, &written);
                }
                Err(error) => tracing::error!(by, %error, "nobody can write down who is named"),
            },
        );
    }

    fn has_named(&mut self, by: i32, is_crowd: bool, now: Moment) {
        let care = &self.house.mentions;
        mark(&mut self.callers.named, by, care.pause, now);
        if is_crowd {
            mark(&mut self.callers.crowds, by, care.crowd_pause, now);
        }
    }

    fn tell_named(&mut self, mention: &Mention, written: &[(i32, i32)]) {
        for &(user, number) in written {
            if let Some(&id) = self.connections.get(&user) {
                let mention = Mention {
                    id: number,
                    ..mention.clone()
                };
                self.tell(id, packet::named(&mention));
            }
        }
    }

    /// Somebody asks who has named them, or is done with it.
    pub(super) fn look_up_mentions(
        &mut self,
        id: ConnectionId,
        request: MentionRequest,
        now: Moment,
    ) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let care = &self.house.mentions;
        match request {
            MentionRequest::List => {
                if is_soon(&self.callers.lists, user, care.list_pause, now) {
                    return;
                }
                mark(&mut self.callers.lists, user, care.list_pause, now);
                self.show_mentions(id, user, 0, now);
            }
            MentionRequest::Further(before) => {
                if is_soon(&self.callers.pages, user, care.page_pause, now) {
                    return;
                }
                mark(&mut self.callers.pages, user, care.page_pause, now);
                self.show_mentions(id, user, before, now);
            }
            MentionRequest::Read(which) => {
                self.desk
                    .note(key(user), "what they have read", move |store| {
                        store.read_mentions(user, which)
                    });
            }
            MentionRequest::Drop(which) => {
                self.desk
                    .note(key(user), "who named them no longer", move |store| {
                        store.drop_mention(user, which)
                    });
            }
            MentionRequest::Nothing => {}
        }
    }

    fn show_mentions(&self, id: ConnectionId, user: i32, before: i32, now: Moment) {
        let (count, days) = (self.house.mentions.page, self.house.mentions.kept_for);
        let old = now.seconds().saturating_sub(days.saturating_mul(86_400));
        self.ask_then(
            key(user),
            move |store| {
                if before == 0 && days > 0 {
                    store.clear_mentions(user, old)?;
                }
                store.mentions(user, before, count)
            },
            move |hotel, found, _| {
                let mut found = found.unwrap_or_else(|error| {
                    tracing::error!(user, %error, "nobody knows who has named them");
                    Vec::new()
                });
                let count = usize::try_from(count).unwrap_or_default();
                let has_more = found.len() > count;
                found.truncate(count);
                hotel.tell(id, packet::list(&found, has_more, before > 0));
            },
        );
    }
}
