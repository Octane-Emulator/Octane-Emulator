//! What the hotel does by its own small choices. See [`habits`](crate::habits).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use polaris_game::VisitId;
use polaris_game::room::{Command, Line, Order, Voice};
use polaris_net::ConnectionId;

use super::chat::Utterance;
use super::entrance::key;
use super::{Hotel, Moment};
use crate::chat::Wording;
use crate::command::packet::staff_notice;
use crate::friend::STAFF_CHAT;
use crate::habits::{SINGS_IN, SONG};
use polaris_game::room::chat::Emotion;

/// Who is to be greeted, and who sings.
#[derive(Debug, Default)]
pub(super) struct Ceremonies {
    /// Whom to greet when. The wait is the same for all, so they are in order but for one changed meanwhile.
    greetings: VecDeque<(Instant, ConnectionId)>,
    singers: Vec<Singer>,
}

#[derive(Debug, Clone, Copy)]
struct Singer {
    id: ConnectionId,
    visit: VisitId,
    /// Which line is next, and when.
    line: usize,
    at: Instant,
}

impl Ceremonies {
    /// When the next of it is to happen.
    pub(super) fn wakes_at(&self) -> impl Iterator<Item = Instant> {
        let greetings = self.greetings.iter().map(|&(at, _)| at);
        greetings.chain(self.singers.iter().map(|singer| singer.at))
    }
}

impl Hotel {
    /// Tells somebody something that is for them alone, in the window the hotel has chosen for that.
    pub(super) fn put_before(&self, id: ConnectionId, text: &str) {
        self.tell(id, self.house.habits.window.show(text));
    }

    /// Somebody has come in anew: they are to be greeted, and to have some searches to begin with.
    pub(super) fn welcome(&mut self, id: ConnectionId, now: Moment) {
        if let Some(welcome) = &self.house.habits.welcome
            && let Some(at) = now.instant.checked_add(welcome.after)
        {
            self.ceremonies.greetings.push_back((at, id));
        }
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if !account.navigator.lacks_first {
            return;
        }
        let user = account.id;
        self.ask_then(
            key(user),
            move |store| store.give_first_searches(user),
            move |hotel, given, _| match given {
                Ok(given) => {
                    if let Some(guest) = hotel.guest_mut(id).filter(|g| g.account.id == user) {
                        guest.account.navigator.lacks_first = false;
                        guest.account.navigator.searches.extend(given);
                        hotel.show_searches(id);
                    }
                }
                Err(error) => tracing::error!(user, %error, "no searches to begin with"),
            },
        );
    }

    /// Greets those whose time has come, and has those sing whose next line it is.
    pub(super) fn hold_ceremonies(&mut self, now: Moment) {
        let mut greeted = Vec::new();
        self.ceremonies.greetings.retain(|&(at, id)| {
            let is_due = at <= now.instant;
            greeted.extend(is_due.then_some(id));
            !is_due
        });
        for id in greeted {
            self.greet_by_name(id);
        }
        let singers = std::mem::take(&mut self.ceremonies.singers);
        for singer in singers {
            let goes_on = if singer.at <= now.instant {
                self.sing_on(singer, now)
            } else {
                Some(singer)
            };
            self.ceremonies.singers.extend(goes_on);
        }
    }

    fn greet_by_name(&self, id: ConnectionId) {
        let (Some(welcome), Some(guest)) = (&self.house.habits.welcome, self.guest(id)) else {
            return;
        };
        let pieces = welcome.pieces(&guest.account.name);
        self.tell(id, welcome.window.show_all(&pieces));
    }

    /// Somebody is a pirate, and sings of it. Whoever sings already goes on.
    pub(super) fn turn_pirate(&mut self, id: ConnectionId, now: Moment) {
        let Some((_, visit)) = self.whereabouts(id) else {
            return;
        };
        if self.ceremonies.singers.iter().any(|singer| singer.id == id) {
            return;
        }
        self.have(id, Order::Sing);
        self.ceremonies.singers.push(Singer {
            id,
            visit,
            line: 0,
            at: now.instant,
        });
    }

    /// Has somebody sing their next line, and says when the one after it comes, if there is one.
    fn sing_on(&mut self, mut singer: Singer, now: Moment) -> Option<Singer> {
        let (room, visit) = self.whereabouts(singer.id)?;
        if visit != singer.visit {
            return None;
        }
        while singer.at <= now.instant {
            let guest = self.guest(singer.id)?;
            let is_muted = guest.account.chat.mute_left(now.seconds()) > 0;
            let line = SONG.get(singer.line).filter(|_| !is_muted);
            let Some(&line) = line else {
                self.have(singer.id, Order::StopSinging);
                return None;
            };
            if !line.is_empty() {
                let wording = Wording {
                    text: line.to_owned(),
                    is_reported: None,
                    emotion: Emotion::of(line),
                    bubble: SINGS_IN,
                    written: line.to_owned(),
                };
                let utterance = Utterance {
                    voice: Voice::Shout,
                    wording,
                    colour: String::new(),
                };
                self.utter(singer.id, room, utterance, now);
            }
            singer.line = singer.line.saturating_add(1);
            if singer.line >= SONG.len() {
                self.have(singer.id, Order::StopSinging);
                return None;
            }
            let length = u64::try_from(line.len()).unwrap_or_default();
            let pause = Duration::from_millis(length.saturating_mul(100));
            singer.at = singer.at.checked_add(pause)?;
        }
        Some(singer)
    }

    /// Somebody says of themselves that they are after crocodiles, and is one to whoever is in the room. They
    /// themselves are told what they have said.
    pub(super) fn spot_crocodile(&self, id: ConnectionId, words: String) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let line = Line {
            voice: Voice::Whisper(guest.account.id),
            emotion: Emotion::of(&words),
            text: words,
            bubble: self.editor.bubbles.warns_in(&guest.account),
            colour: String::new(),
            stirs: None,
        };
        self.act(id, |visit| Command::Crickey(visit, Box::new(line)));
    }

    /// The staff read who has used which word that is reported.
    pub(super) fn tell_staff_of(&self, id: ConnectionId, word: &str) {
        if !self.house.habits.tells_staff {
            return;
        }
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let text = self.texts.say(
            "warning.auto.report",
            "%user% triggered wordfilter using: %word%",
        );
        let text = text
            .replace("%user%", &account.name)
            .replace("%word%", word);
        self.tell_holders(STAFF_CHAT, &staff_notice(account.id, &text));
    }
}
