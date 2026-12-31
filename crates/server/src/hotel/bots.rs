//! The bots people have, and what they do with those in their room.

use std::fmt::Write;

use octane_game::room::Licence;
use std::sync::Arc;

use octane_game::room::bot::{Account, BotEntry, BotRules, Briefing, Lesson, Phrases};
use octane_game::room::packet::{BotRefusal, bot_refused};
use octane_game::{BotId, Command, Position, Rights, VisitId};
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::bot::{Visitor, packet, read_patter};
use crate::chat::UNFILTERED;
use crate::chat::settle;
use crate::store::StoreError;

/// Whoever holds this may put bots down and pick them up in rooms of others.
const DECORATES: &str = "acc_placefurni";
/// Whoever holds this may have as many as they like, in a room and of their own.
pub(super) const HAS_ANY_NUMBER: &str = "acc_unlimited_bots";

impl Hotel {
    /// A client wants to know what bots somebody has.
    pub(super) fn list_bots(&mut self, id: ConnectionId, now: Moment) {
        self.read_belongings_again(id, now);
        self.show_bots(id);
    }

    pub(super) fn show_bots(&mut self, id: ConnectionId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let packet = session
            .guest()
            .and_then(|guest| guest.bots.list())
            .map(|bots| packet::inventory(&bots));
        if let Some(packet) = packet {
            session.send(packet);
        }
    }

    /// Somebody puts a bot of theirs in the room they are in.
    pub(super) fn place_bot(&mut self, id: ConnectionId, bot: BotId, at: Position) {
        let Some((room, visit)) = self.whereabouts(id) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let rank = &guest.account.rank;
        let licence = Licence {
            anywhere: rank.holds(DECORATES),
            without_limit: rank.holds(HAS_ANY_NUMBER),
        };
        if let Some(bot) = guest.bots.send(bot, visit) {
            self.tell_room(room, Command::PlaceBot(visit, Box::new(bot), at, licence));
        }
    }

    /// Somebody takes a bot out of the room they are in.
    pub(super) fn pick_up_bot(&mut self, id: ConnectionId, bot: BotId) {
        let Some((_, visit)) = self.whereabouts(id) else {
            return;
        };
        let coming = self.visits.get(&visit).map_or(0, |v| v.fetching.bots);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let rank = &guest.account.rank;
        let licence = Licence {
            anywhere: rank.holds(DECORATES),
            without_limit: rank.holds(HAS_ANY_NUMBER)
                || guest.bots.len().saturating_add(coming) < self.house.bots.per_person,
        };
        if let Some(visit) = self.visits.get_mut(&visit) {
            visit.fetching.bots = coming.saturating_add(1);
        }
        self.act(id, |visit| Command::TakeBot(visit, bot, licence));
    }

    /// Somebody changes something about a bot in the room they are in, by the client's number for
    /// it. That is for whoever runs the room.
    pub(super) fn teach_bot(&self, id: ConnectionId, bot: BotId, skill: i32, text: &str) {
        let runs_the_room = self
            .guest(id)
            .and_then(|guest| guest.stay())
            .is_some_and(|stay| stay.rights == Rights::Owner);
        if !runs_the_room {
            return;
        }
        let lesson = match skill {
            1 => Some(Lesson::Look),
            2 => read_patter(text, &self.house.bots.patter, |line| {
                self.editor.censor(line)
            })
            .map(Lesson::Patter),
            3 => Some(Lesson::Roam),
            4 => Some(Lesson::Dance),
            5 => {
                let name = self.name_for_bot(text);
                if name.is_none()
                    && let Some(session) = self.sessions.get(&id)
                {
                    session.send(bot_refused(BotRefusal::BadName));
                }
                name.map(Lesson::Name)
            }
            9 => self.motto_for_bot(id, text).map(Lesson::Motto),
            11 => Some(Lesson::Turn),
            _ => None,
        };
        if let Some(lesson) = lesson {
            self.act(id, |visit| Command::Teach(visit, bot, Box::new(lesson)));
        }
    }

    /// What a bot is called that somebody gives this name, if it may be called that.
    fn name_for_bot(&self, name: &str) -> Option<String> {
        let is_fit = !name.trim().is_empty()
            && name.encode_utf16().count() <= self.house.bots.name_length
            && !name.contains(['<', '>'])
            && self.editor.censor(name).to_lowercase() == name.to_lowercase();
        is_fit.then(|| name.to_owned())
    }

    /// What a bot has to say about itself that somebody gives this motto, if it is not too long.
    fn motto_for_bot(&self, id: ConnectionId, motto: &str) -> Option<String> {
        if motto.encode_utf16().count() > self.house.bots.motto_length {
            return None;
        }
        let motto = settle(motto)?;
        let is_unfiltered = self.guest(id)?.account.rank.holds(UNFILTERED);
        Some(if is_unfiltered {
            motto
        } else {
            self.cleaned(id, &motto)
        })
    }

    /// Something has become of a bot in a room.
    pub(super) fn bot_entered(&mut self, room: i32, entry: BotEntry) {
        match entry {
            BotEntry::MovedIn(_, lodger) => {
                let bot = lodger.bot;
                if let Some(session) = self.session_of(bot.owner.id) {
                    session.send(packet::removed(bot.id));
                    if let Some(guest) = session.guest() {
                        guest.bots.remove(bot.id);
                    }
                }
            }
            BotEntry::Refused(visit, bot) => {
                // Whoever has left meanwhile has everything back already.
                if let Some(id) = self.visits.get(&visit).map(|visit| visit.id)
                    && let Some(guest) = self.guest_mut(id)
                {
                    guest.bots.keep(bot);
                }
            }
            BotEntry::Changed(_) => {}
            BotEntry::MovedOut(bot) => {
                if let Some(session) = self.session_of(bot.owner.id) {
                    session.send(packet::added(&bot));
                    if let Some(guest) = session.guest() {
                        guest.bots.add(*bot);
                    }
                }
            }
            BotEntry::Kept(visit) => self.tell_of_limit(visit),
            BotEntry::OwnerIsHere(visit) => self.find_callers(room, visit),
        }
    }

    /// Tells somebody that they have as many bots as they may keep.
    fn tell_of_limit(&self, visit: VisitId) {
        if let Some(visit) = self.visits.get(&visit) {
            self.put_before(visit.id, &self.bot_limit());
        }
    }

    /// What somebody is told who has as many bots as they may keep.
    pub(super) fn bot_limit(&self) -> String {
        self.texts
            .say(
                "error.bots.max.inventory",
                "You can't buy or pickup anymore bots until you place some, the maximum amount of \
                 bots you are allowed is %amount%.",
            )
            .replace("%amount%", &self.house.bots.per_person.to_string())
    }

    /// Has it looked up who has called on somebody since they were last in the hotel.
    fn find_callers(&self, room: i32, visit: VisitId) {
        let owner = self
            .visits
            .get(&visit)
            .and_then(|visit| self.guest(visit.id));
        if let Some(owner) = owner {
            let (user, since) = (owner.account.id, owner.account.last_here);
            self.desk.ask(
                key(room),
                move |store| store.visitors(room, user, since),
                move |callers| Message::CallersFound { room, callers },
            );
        }
    }

    /// Who has called is known: the doormen of the room are told what to tell its owner.
    pub(super) fn callers_found(&self, room: i32, callers: Result<Vec<Visitor>, StoreError>) {
        match callers {
            Ok(callers) => {
                let briefing = Box::new(self.briefing(&callers));
                self.tell_room(room, Command::Brief(briefing));
            }
            Err(error) => tracing::error!(room, %error, "nobody knows who has called"),
        }
    }

    fn briefing(&self, callers: &[Visitor]) -> Briefing {
        if callers.is_empty() {
            return Briefing {
                greeting: self.texts.say(
                    "bots.visitor.no_visits",
                    "There were no visitors when you were away.",
                ),
                account: None,
            };
        }
        let count = callers.len().to_string();
        let password = self.texts.say("generic.yes", "Yes");
        let at = self.texts.say("generic.time.at", "at");
        let mut list = String::new();
        for caller in callers {
            let date = self.house.bots.dates.write(caller.at, &self.house.timezone);
            // Writing to a text cannot fail.
            let _ = write!(list, "\r{} {at} {date}", caller.name);
        }
        Briefing {
            greeting: self
                .texts
                .say(
                    "bots.visitor.visits",
                    "There were %count% visits since the last time you were away. If you want me to \
                     tell them say %positive%",
                )
                .replace("%count%", &count)
                .replace("%positive%", &password),
            account: Some(Account {
                password,
                text: self
                    .texts
                    .say("bots.visitor.list", "Last %count% visits were: %list%")
                    .replace("%count%", &count)
                    .replace("%list%", &list),
            }),
        }
    }

    /// What holds for the bots of a room that is opening.
    pub(super) fn bot_rules(&self) -> BotRules {
        let care = &self.house.bots;
        let mut serving = care.serving.clone();
        serving.menu = self.menu.clone();
        serving.manners = Arc::clone(&self.manners);
        let otherwise = Phrases::default();
        BotRules {
            limit: care.per_room,
            may_walk: true,
            stroll: care.stroll,
            reopens_menu: care.reopens_menu,
            greetings: care.greetings.clone(),
            serving,
            phrases: Phrases {
                served: self.texts.say("bots.butler.given", &otherwise.served),
                user_name: self
                    .texts
                    .say("wired.variable.username", &otherwise.user_name),
                credits: self.texts.say("wired.variable.credits", &otherwise.credits),
                duckets: self.texts.say("wired.variable.pixels", &otherwise.duckets),
                points: self.texts.say("wired.variable.points", &otherwise.points),
                owner: self.texts.say("wired.variable.owner", &otherwise.owner),
                item_count: self
                    .texts
                    .say("wired.variable.item_count", &otherwise.item_count),
                name: self.texts.say("wired.variable.name", &otherwise.name),
                room_name: self
                    .texts
                    .say("wired.variable.roomname", &otherwise.room_name),
                user_count: self
                    .texts
                    .say("wired.variable.user_count", &otherwise.user_count),
            },
        }
    }
}
