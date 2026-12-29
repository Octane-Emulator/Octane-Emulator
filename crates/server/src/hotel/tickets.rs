//! Calls for help: who makes them, who sees to them, and what comes of them.

use std::sync::Arc;
use std::time::{Duration, Instant};

use octane_game::furniture::Nature;
use octane_net::ConnectionId;

use super::entrance::key;
use super::moderation::{News, Sight, WATCH, level};
use super::{Hotel, Message, Moment};
use crate::camera::photographer;
use crate::command::packet::alert;
use crate::furniture::{Catalogue, StoredItem};
use crate::moderation::packet::{self, SEES_TICKETS, Verdict};
use crate::moderation::records::Tally;
use crate::moderation::{Condition, Handling, Kind, Ticket};
use crate::session::{About, Call};
use crate::store::{Store, StoreError};

/// How long moderators have before a call is answered by itself that need not be theirs.
const ANSWERED_AFTER: Duration = Duration::from_secs(30);

/// Whoever holds this hears what is for all the staff.
const HEARS_ALERTS: &str = "cmd_staffalert";

/// The topic of a call for help that nobody has made.
const NOTICED: i32 = 28;

const BULLYING: &str = "Bullying (the user is no longer in the reporter's room)";

/// A call that is answered by itself, unless somebody takes it before.
#[derive(Debug)]
pub(super) struct Answering {
    /// When.
    pub(super) at: Instant,
    ticket: i32,
    caller: ConnectionId,
    ignores: bool,
    reply: String,
}

/// A call for help that was written down, or could not be.
#[derive(Debug)]
pub struct Filed {
    /// Who has made it, if it was somebody.
    user: Option<i32>,
    /// What there is to say to it, and what comes of it.
    reply: String,
    handling: Handling,
    /// The call. `None` when what it is about is not there.
    ticket: Result<Option<Ticket>, StoreError>,
}

/// Completes a call with what it is about. `None` when there is no such thing.
fn complete(
    store: &dyn Store,
    mut ticket: Ticket,
    about: &About,
    catalogue: &Catalogue,
) -> Result<Option<Ticket>, StoreError> {
    match *about {
        About::Room {
            user: Some(user), ..
        }
        | About::Letters(user) => {
            let Some(whom) = store.subject(user)? else {
                return Ok(None);
            };
            ticket.reported = (whom.user, whom.name);
        }
        // Whose room it is, is known where it is known at all.
        About::Room { user: None, .. } => {}
        About::Photo { room, item } => {
            let is_photo = |stored: &StoredItem| {
                let article = catalogue.article(stored.article);
                let nature = article.map(|article| article.definition.kind.nature);
                stored.place.room == room && nature == Some(Nature::Photo)
            };
            let Some(photo) = store.copy(item)?.filter(is_photo) else {
                return Ok(None);
            };
            // Whoever took it is to blame for it, not whoever has it on the wall.
            let whom = match photographer(&photo.state) {
                Some(user) => store.subject(user)?,
                None => None,
            };
            let whom = match whom {
                Some(whom) => Some(whom),
                None => store.subject(photo.owner)?,
            };
            let Some(whom) = whom else {
                return Ok(None);
            };
            ticket.reported = (whom.user, whom.name);
            ticket.photo = item;
        }
        About::Thread {
            guild,
            thread,
            post,
        } => {
            let Some(found) = store
                .thread(thread, i64::MAX)?
                .filter(|found| found.guild == guild)
            else {
                return Ok(None);
            };
            ticket.reported = found.opener;
            if let Some(post) = post {
                let Some(post) = store.post(thread, post)? else {
                    return Ok(None);
                };
                ticket.reported = (post.user, post.name);
                ticket.post = post.id;
            }
            ticket.guild = guild;
            ticket.thread = thread;
        }
    }
    Ok(Some(ticket))
}

/// Writes a call down. One that cannot be is seen to all the same, without a number.
pub(super) fn file(store: &dyn Store, mut ticket: Ticket) -> Ticket {
    ticket.id = store.file_ticket(&ticket).unwrap_or_else(|error| {
        tracing::error!(%error, "a call for help could not be written down");
        0
    });
    ticket
}

impl Hotel {
    /// Somebody calls for help.
    pub(super) fn call(&mut self, id: ConnectionId, call: Call, now: Moment) {
        if self.is_unheard(id, now) {
            return;
        }
        let Some(guest) = self.guest(id) else {
            return;
        };
        let by = (guest.account.id, guest.account.name.clone());
        let topic = self.watch.book.topic(call.topic);
        let (mut reply, handling) = topic.map_or_else(Default::default, |topic| {
            (topic.reply.clone(), topic.handling)
        });
        // Only a friend may write what nobody has a name for.
        if topic.is_none() && !matches!(call.about, About::Letters(_)) {
            return;
        }
        let mut ticket = Ticket::new(Kind::NORMAL, by, (0, String::new()), now.seconds());
        let user = ticket.sender.0;
        let mut handling = Some(handling);
        match call.about {
            About::Room { user: whom, room } => {
                if whom == Some(user) {
                    return;
                }
                ticket.room = room;
                if whom.is_none() {
                    ticket.kind = Kind::ROOM;
                    if let Some(open) = self.open.get(&room) {
                        let room = &open.record;
                        ticket.reported = (room.owner_id, room.owner_name.clone());
                    }
                }
            }
            About::Letters(whom) => {
                let is_theirs = |&(by, _): &(i32, String)| by == whom || by == user;
                if whom == user || !call.picked.iter().all(is_theirs) {
                    return;
                }
                ticket.kind = Kind::LETTERS;
                handling = None;
            }
            About::Photo { room, .. } => {
                if !self.open.contains_key(&room) {
                    return;
                }
                ticket.kind = Kind::PHOTO;
                ticket.room = room;
                handling = None;
                reply = String::new();
            }
            About::Thread { .. } => {
                ticket.kind = Kind::FORUM;
                handling = None;
            }
        }
        if self.is_waiting_for_help(id, user) {
            return;
        }
        if let About::Room {
            user: Some(whom),
            room,
        } = call.about
            && let Some(whom) = self.user_in(room, whom)
            && self.is_for_guardians(id, room, handling.unwrap_or_default())
        {
            self.put_on_trial(id, whom, room);
            return;
        }
        ticket.topic = call.topic;
        ticket.text = call.text;
        ticket.picked = call.picked;
        self.file_call(id, ticket, call.about, reply, handling.unwrap_or_default());
    }

    /// Whether nobody listens to somebody, who is told so.
    fn is_unheard(&self, id: ConnectionId, now: Moment) -> bool {
        let Some(guest) = self.guest(id) else {
            return true;
        };
        let is_mute = guest.account.chat.mute_left(now.seconds()) > 0;
        if is_mute {
            self.tell(id, packet::not_listened_to());
        }
        is_mute
    }

    /// Whether somebody has called before and nobody has seen to it, which they are reminded of.
    fn is_waiting_for_help(&self, id: ConnectionId, user: i32) -> bool {
        let open = self.open_calls(user);
        if !open.is_empty() {
            self.tell(id, packet::open_calls(&open));
            return true;
        }
        self.watch.calling.contains(&user)
    }

    /// What somebody has called for help about that nobody has taken. What they have appealed against does not keep
    /// them from calling for help once more.
    fn open_calls(&self, user: i32) -> Vec<&Ticket> {
        let tickets = self.watch.tickets.values();
        let mut open: Vec<&Ticket> = tickets
            .filter(|ticket| ticket.sender.0 == user && ticket.condition == Condition::Open)
            .filter(|ticket| !ticket.is_appealed())
            .collect();
        open.sort_by_key(|ticket| ticket.id);
        open
    }

    fn file_call(
        &mut self,
        id: ConnectionId,
        ticket: Ticket,
        about: About,
        reply: String,
        handling: Handling,
    ) {
        let user = ticket.sender.0;
        self.watch.calling.insert(user);
        let catalogue = Arc::clone(&self.catalogue);
        self.desk.ask(
            WATCH,
            move |store| {
                Ok(complete(store, ticket, &about, &catalogue)?.map(|ticket| file(store, ticket)))
            },
            move |ticket| {
                let filed = Filed {
                    user: Some(user),
                    reply,
                    handling,
                    ticket,
                };
                Message::Moderation(id, Box::new(News::Filed(Box::new(filed))))
            },
        );
    }

    /// Somebody says that they are bullied. Guardians look at that as long as both are in the room, and moderators
    /// otherwise.
    pub(super) fn report_bully(&mut self, id: ConnectionId, whom: i32, room: i32, now: Moment) {
        if self.is_unheard(id, now) {
            return;
        }
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let by = (account.id, account.name.clone());
        if whom <= 0 || room <= 0 || whom == by.0 {
            return;
        }
        if self.whereabouts(id).is_some_and(|(own, _)| own == room)
            && let Some(whom) = self.user_in(room, whom)
        {
            self.put_on_trial(id, whom, room);
            return;
        }
        if self.is_waiting_for_help(id, by.0) {
            return;
        }
        let mut ticket = Ticket::new(Kind::NORMAL, by, (whom, String::new()), now.seconds());
        ticket.room = room;
        BULLYING.clone_into(&mut ticket.text);
        let about = About::Room {
            user: Some(whom),
            room,
        };
        self.file_call(id, ticket, about, String::new(), Handling::Moderators);
    }

    /// Tells moderators that somebody has asked for what their client has no button for.
    pub(super) fn report_forgery(
        &self,
        id: ConnectionId,
        text: &str,
        with: &[(&str, &str)],
        now: Moment,
    ) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let mut text = self
            .texts
            .say(text, "")
            .replace("%username%", &account.name);
        for (sign, value) in with {
            text = text.replace(sign, value);
        }
        self.report_words(id, text, now);
    }

    /// The same, in words that are not the hotel's to choose.
    pub(super) fn report_words(&self, id: ConnectionId, text: String, now: Moment) {
        let user = self.guest(id).map(|guest| guest.account.id);
        tracing::warn!(user, what = text, "asks for what is not theirs");
        if self.house.watch.reports_forgery {
            self.report_by_itself(id, "Scripter", text, now);
        }
    }

    /// Makes a call for help about somebody that nobody has made.
    pub(super) fn report_by_itself(&self, id: ConnectionId, by: &str, text: String, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let whom = (account.id, account.name.clone());
        let by = (0, by.to_owned());
        let mut ticket = Ticket::new(Kind::AUTOMATIC, by, whom, now.seconds());
        ticket.text = text;
        ticket.topic = NOTICED;
        self.desk.ask(
            WATCH,
            move |store| Ok(Some(file(store, ticket))),
            move |ticket| {
                let filed = Filed {
                    user: None,
                    reply: String::new(),
                    handling: Handling::Moderators,
                    ticket,
                };
                Message::Moderation(id, Box::new(News::Filed(Box::new(filed))))
            },
        );
    }

    /// A call for help is written down.
    pub(super) fn filed(&mut self, id: ConnectionId, filed: Filed, now: Moment) {
        let Filed {
            user,
            reply,
            handling,
            ticket,
        } = filed;
        if let Some(user) = user {
            self.watch.calling.remove(&user);
        }
        let ticket = match ticket {
            Ok(Some(ticket)) => ticket,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(%error, "it could not be looked up what a call for help is about");
                return;
            }
        };
        self.tell_watch(&ticket, now);
        if user.is_some() {
            self.tell(id, packet::call_taken(&reply));
            if handling != Handling::Moderators
                && let Some(at) = now.instant.checked_add(ANSWERED_AFTER)
            {
                self.watch.answers.push_back(Answering {
                    at,
                    ticket: ticket.id,
                    caller: id,
                    ignores: handling == Handling::Ignore,
                    reply,
                });
            }
        }
        self.watch.tickets.insert(ticket.id, ticket);
    }

    /// Shows a ticket to all who see to them.
    pub(super) fn tell_watch(&self, ticket: &Ticket, now: Moment) {
        self.tell_holders(SEES_TICKETS, &packet::ticket(ticket, now.seconds()));
    }

    /// Answers the calls whose time has come and that nobody has taken.
    pub(super) fn answer_calls(&mut self, now: Moment) {
        while self
            .watch
            .answers
            .front()
            .is_some_and(|answering| answering.at <= now.instant)
        {
            let Some(answering) = self.watch.answers.pop_front() else {
                return;
            };
            let Answering {
                ticket,
                caller,
                ignores,
                reply,
                ..
            } = answering;
            let Some(open) = self
                .watch
                .tickets
                .get(&ticket)
                .filter(|ticket| ticket.condition == Condition::Open)
            else {
                continue;
            };
            let whom = open.reported.0;
            if self.guest(caller).is_some() {
                if ignores {
                    self.ignore(caller, whom, false);
                }
                self.tell(caller, packet::message(&reply));
            }
            self.close_ticket(ticket, None, true, now);
        }
    }

    /// Is done with a ticket. Whoever called hears how it ended, where that is said.
    pub(super) fn close_ticket(
        &mut self,
        ticket: i32,
        verdict: Option<Verdict>,
        is_acted_on: bool,
        now: Moment,
    ) {
        let Some(mut ticket) = self.watch.tickets.remove(&ticket) else {
            return;
        };
        ticket.close(is_acted_on, now.seconds());
        let sender = ticket.sender.0;
        if let Some(verdict) = verdict
            && let Some(&id) = self.connections.get(&sender)
        {
            self.tell(id, packet::closed(verdict));
        }
        self.tell_watch(&ticket, now);
        self.tell_holders(SEES_TICKETS, &packet::ticket_gone(ticket.id));
        self.desk
            .note(WATCH, "how a call for help ended", move |store| {
                if verdict == Some(Verdict::Abusive) {
                    store.count_up(sender, Tally::AbusiveCalls)?;
                }
                store.set_ticket(&ticket)
            });
    }

    /// Somebody wants to know what they have called for help about.
    pub(super) fn list_open_calls(&self, id: ConnectionId) {
        if let Some(guest) = self.guest(id) {
            let open = self.open_calls(guest.account.id);
            self.tell(id, packet::open_calls(&open));
        }
    }

    /// Somebody needs no help any more.
    pub(super) fn withdraw_calls(&mut self, id: ConnectionId, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let open: Vec<i32> = self.open_calls(user).iter().map(|open| open.id).collect();
        for ticket in open {
            self.close_ticket(ticket, None, false, now);
        }
        self.tell(id, packet::calls_withdrawn());
    }

    /// A moderator takes tickets.
    pub(super) fn pick(&mut self, id: ConnectionId, tickets: Vec<i32>, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        let by = (account.id, account.name.clone());
        for number in tickets {
            let Some(ticket) = self.watch.tickets.get_mut(&number).filter(|_| number > 0) else {
                let text = self.texts.say(
                    "support.ticket.picked.failed",
                    "Picking issue failedd: <br>Ticket already picked or does not exist!",
                );
                self.put_before(id, &text);
                continue;
            };
            if ticket.condition == Condition::Picked {
                let told = [
                    packet::ticket(ticket, now.seconds()),
                    packet::picked_by_another(ticket),
                ];
                for told in told {
                    self.tell(id, told);
                }
                continue;
            }
            let (topic, whom) = (ticket.topic, ticket.reported.0);
            self.hand_ticket_to(number, by.clone(), now);
            self.show_due(id, (number, -1), topic, whom);
        }
    }

    /// Somebody is at a ticket from now on.
    pub(super) fn hand_ticket_to(&mut self, number: i32, by: (i32, String), now: Moment) {
        if let Some(ticket) = self.watch.tickets.get_mut(&number) {
            ticket.moderator = by;
            ticket.condition = Condition::Picked;
            self.keep_ticket(number, now);
        }
    }

    /// Nobody is at a ticket any more.
    pub(super) fn put_ticket_back(&mut self, number: i32, now: Moment) {
        if let Some(ticket) = self.watch.tickets.get_mut(&number) {
            ticket.moderator = (0, String::new());
            ticket.condition = Condition::Open;
            self.keep_ticket(number, now);
        }
    }

    /// A moderator lets go of tickets.
    pub(super) fn release(&mut self, id: ConnectionId, tickets: Vec<i32>, now: Moment) {
        for number in self.theirs(id, tickets) {
            self.put_ticket_back(number, now);
        }
    }

    /// A moderator is done with tickets.
    pub(super) fn close(&mut self, id: ConnectionId, how: i32, tickets: Vec<i32>, now: Moment) {
        let verdict = match how {
            1 => Verdict::Useless,
            2 => Verdict::Abusive,
            _ => Verdict::Handled,
        };
        for ticket in self.theirs(id, tickets) {
            let is_acted_on = verdict == Verdict::Handled;
            self.close_ticket(ticket, Some(verdict), is_acted_on, now);
        }
    }

    /// Those of these tickets a moderator is at.
    pub(super) fn theirs(&self, id: ConnectionId, mut tickets: Vec<i32>) -> Vec<i32> {
        let moderator = self.guest(id).map(|guest| guest.account.id);
        tickets.retain(|ticket| {
            let ticket = self.watch.tickets.get(ticket);
            ticket
                .zip(moderator)
                .is_some_and(|(ticket, moderator)| ticket.is_with(moderator))
        });
        tickets
    }

    /// Shows a ticket that has changed to all who see to them, and has it written down.
    fn keep_ticket(&self, number: i32, now: Moment) {
        let Some(ticket) = self.watch.tickets.get(&number).cloned() else {
            return;
        };
        self.tell_watch(&ticket, now);
        self.desk
            .note(WATCH, "how far a call for help is", move |store| {
                store.set_ticket(&ticket)
            });
    }

    /// A ticket is about something else than it says, or somebody wants to know what is due.
    pub(super) fn change_topic(
        &mut self,
        id: ConnectionId,
        number: i32,
        user: i32,
        topic: i32,
        now: Moment,
    ) {
        let mut whom = user;
        if number > 0 {
            if self.theirs(id, vec![number]).is_empty() {
                return;
            }
            let Some(ticket) = self.watch.tickets.get(&number) else {
                return;
            };
            whom = ticket.reported.0;
            if topic <= 0 {
                self.show_due(id, (number, user), ticket.topic, whom);
                return;
            }
        }
        if self.watch.book.topic(topic).is_none() {
            return;
        }
        if let Some(ticket) = self.watch.tickets.get_mut(&number)
            && number > 0
            && ticket.topic != topic
        {
            ticket.topic = topic;
            self.keep_ticket(number, now);
        }
        self.show_due(id, (number, user), topic, whom);
    }

    /// Tells a moderator what is due to somebody for something, for a ticket or a user.
    fn show_due(&self, id: ConnectionId, (ticket, user): (i32, i32), topic: i32, whom: i32) {
        let has_steps = self.house.watch.has_steps && whom > 0;
        self.look(id, move |store| {
            let level = if has_steps {
                Some(level(&store.sanctions_on(whom)?))
            } else {
                None
            };
            Ok(Some(Sight::Due {
                ticket,
                user,
                topic,
                level,
            }))
        });
    }

    /// Somebody does not agree with what became of a call for help. It is back with the moderators, and all the staff
    /// are told.
    pub(super) fn appealed(&mut self, id: ConnectionId, ticket: Ticket, now: Moment) {
        let number = ticket.id;
        self.tell_watch(&ticket, now);
        self.watch.tickets.insert(number, ticket);
        let Some(guest) = self.guest(id) else {
            return;
        };
        let title = self.texts.say("commands.generic.cmd_staffalert.title", "");
        let text = self
            .texts
            .say(
                "help.report.appeal.staffalert",
                "%username% appealed report #%id%.",
            )
            .replace("%username%", &guest.account.name)
            .replace("%id%", &number.to_string());
        self.tell_holders(HEARS_ALERTS, &alert(&format!("{title}\r\n{text}")));
    }

    /// The ticket this moderator is at that this user has made.
    pub(super) fn is_seeing_to(&self, moderator: i32, user: i32) -> bool {
        self.watch.tickets.values().any(|ticket| {
            ticket.condition == Condition::Picked
                && ticket.is_with(moderator)
                && ticket.sender.0 == user
        })
    }

    /// Has it written down that something was done to somebody, once more.
    pub(super) fn count_up(&self, user: i32, what: Tally) {
        self.desk
            .note(key(user), "how often something was done", move |store| {
                store.count_up(user, what)
            });
    }
}
