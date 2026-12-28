//! Guides and guardians. See [`guide`](crate::guide).

use polaris_net::ConnectionId;

use super::moderation::WATCH;
use super::tickets::file;
use super::{Hotel, Moment};
use crate::achievement::Step;
use crate::chat::shorten;
use crate::guide::packet::{self, Receipt};
use crate::guide::{
    Effect, GUIDES, Guides, HAS_TOOL, JUDGES, News, Request, Suspect, TooSoon, Who,
};
use crate::moderation::packet as watch;
use crate::moderation::{Handling, Kind, Line, Ticket};
use crate::navigator::trimmed;
use crate::session::GuideRequest;
use crate::store::StoreError;

/// How long what somebody says to a guide can be, and what they ask for.
const LONGEST: usize = 255;
/// How long until what is over is looked through again, in milliseconds.
const TIDIED_EVERY: i64 = 600_000;
/// What the database is told about sessions, one after the other.
const SESSIONS: u64 = u64::MAX - 6;

/// Those on duty, and when what is over is looked through.
#[derive(Debug)]
pub(super) struct Duty {
    guides: Guides<ConnectionId>,
    tidied_at: i64,
}

impl Duty {
    pub(super) fn new(guides: Guides<ConnectionId>, now: Moment) -> Self {
        Self {
            guides,
            tidied_at: now.millis,
        }
    }

    /// When something happens by itself again.
    pub(super) fn wakes_at(&self, now: Moment) -> Option<std::time::Instant> {
        let tidies = self.tidied_at.saturating_add(TIDIED_EVERY);
        let next = self.guides.next_alarm().map_or(tidies, |at| at.min(tidies));
        let left = u64::try_from(next.saturating_sub(now.millis)).unwrap_or(0);
        now.instant
            .checked_add(std::time::Duration::from_millis(left))
    }
}

type Effects = Vec<Effect<ConnectionId>>;

impl Hotel {
    fn who(&self, id: ConnectionId) -> Option<Who<ConnectionId>> {
        let user = self.user_on(id)?;
        Some(Who { key: id, user })
    }

    /// A guide or a guardian asks something, or somebody who needs one.
    pub(super) fn attend_guide(&mut self, id: ConnectionId, request: GuideRequest, now: Moment) {
        use GuideRequest as Asked;
        let Some(who) = self.who(id) else { return };
        let guides = &mut self.duty.guides;
        let at = now.millis;
        let effects = match request {
            Asked::OnDuty {
                shows,
                helps,
                judges,
            } => {
                self.go_on_duty(who, (shows, helps), judges);
                return;
            }
            Asked::Help(request) => {
                self.look_for_help(who, request, now);
                return;
            }
            Asked::Say(text) => {
                self.say_to_partner(who, &text, now);
                return;
            }
            Asked::Report(text) => {
                self.report_partner(who, text, now);
                return;
            }
            Asked::Visit => {
                self.visit_newcomer(id);
                return;
            }
            Asked::Invite => {
                self.invite_newcomer(id);
                return;
            }
            Asked::OffDuty => guides.go_off_duty(who),
            Asked::Cancel => guides.cancel(who, at),
            Asked::Answer(accepts) => guides.answer_newcomer(who, accepts, at),
            Asked::Types(is_typing) => guides.types(who, is_typing),
            Asked::Close => guides.close(who, at),
            Asked::Recommend(recommends) => guides.recommend(who, recommends),
            Asked::Judge(accepts) => guides.answer_call(who, accepts, at),
            Asked::Vote(Some(vote)) => guides.vote(who, vote, at),
            Asked::Vote(None) => return,
            Asked::CloseCase => guides.close_case(who),
        };
        self.let_happen(effects, now);
    }

    fn go_on_duty(&mut self, who: Who<ConnectionId>, (shows, helps): (bool, bool), judges: bool) {
        let Some(guest) = self.guest(who.key) else {
            return;
        };
        let rank = &guest.account.rank;
        if !rank.holds(HAS_TOOL) {
            return;
        }
        let guides = rank.holds(GUIDES);
        let judges = judges && rank.holds(JUDGES);
        let does = (shows && guides, helps && guides);
        let effects = self.duty.guides.go_on_duty(who, does, judges);
        for effect in effects {
            self.tell_of(&effect);
        }
    }

    fn look_for_help(&mut self, who: Who<ConnectionId>, mut request: Request, now: Moment) {
        let Some(guest) = self.guest(who.key) else {
            return;
        };
        let text = shorten(trimmed(&request.text), LONGEST);
        request.text = self.editor.censor_for(text, &guest.account);
        let effects = self.duty.guides.ask_for_help(who, request, now.millis);
        self.let_happen(effects, now);
    }

    fn say_to_partner(&mut self, who: Who<ConnectionId>, text: &str, now: Moment) {
        let text = shorten(trimmed(text), LONGEST);
        if text.is_empty() || !self.duty.guides.may_say(who, now.millis) {
            return;
        }
        let Some(guest) = self.guest(who.key) else {
            return;
        };
        let text = self.editor.censor_for(text, &guest.account);
        let effects = self.duty.guides.say(who, &text);
        self.let_happen(effects, now);
    }

    fn visit_newcomer(&self, id: ConnectionId) {
        if let Some(newcomer) = self.duty.guides.newcomer_of(id) {
            let room = self.whereabouts(newcomer.key).map_or(0, |(room, _)| room);
            self.tell(id, packet::room_of(room));
        }
    }

    fn invite_newcomer(&self, id: ConnectionId) {
        let room = self.whereabouts(id).map(|(room, _)| room);
        let Some(both) = self.duty.guides.both(id) else {
            return;
        };
        if let Some(room) = room.and_then(|room| self.open.get(&room)) {
            for one in both {
                self.tell(one.key, packet::invited(room.record.id, &room.record.name));
            }
        }
    }

    /// A guide or a newcomer reports the other, which ends the session.
    fn report_partner(&mut self, who: Who<ConnectionId>, text: String, now: Moment) {
        let (other, effects) = self.duty.guides.report(who, now.millis);
        self.let_happen(effects, now);
        let Some(other) = other else { return };
        self.report_on_behalf(
            Kind::GUIDES,
            (who.user, self.person_named(who.key)),
            (other.user, self.person_named(other.key)),
            text,
            now,
        );
        self.tell(who.key, watch::call_taken(""));
        for id in [who.key, other.key] {
            self.hear_of(id, &News::Detached);
            self.hear_of(id, &News::Ended(true));
        }
    }

    fn person_named(&self, id: ConnectionId) -> String {
        self.guest(id)
            .map_or_else(String::new, |guest| guest.account.name.clone())
    }

    /// Makes a call for help out of what guides and guardians have come upon.
    fn report_on_behalf(
        &self,
        kind: Kind,
        by: (i32, String),
        whom: (i32, String),
        text: String,
        now: Moment,
    ) {
        let mut ticket = Ticket::new(kind, by, whom, now.seconds());
        ticket.text = text;
        self.ask_then(
            WATCH,
            move |store| Ok::<_, StoreError>(file(store, ticket)),
            |hotel, ticket, now| {
                if let Ok(ticket) = ticket {
                    hotel.tell_watch(&ticket, now);
                    hotel.watch.tickets.insert(ticket.id, ticket);
                }
            },
        );
    }

    fn hear_of(&self, id: ConnectionId, news: &News<ConnectionId>) {
        let people = match news {
            News::Begun { newcomer, guide } => [newcomer.key, guide.key],
            _ => [id, id],
        };
        let people = people.map(|one| {
            self.guest(one).map_or(("", ""), |guest| {
                (guest.account.name.as_str(), guest.account.figure.as_str())
            })
        });
        self.tell(id, packet::news(news, people, &self.house.timezone));
    }

    fn tell_of(&self, effect: &Effect<ConnectionId>) {
        if let Effect::Tell(id, news) = effect {
            self.hear_of(*id, news);
        }
    }

    /// Does what comes of something guides or guardians have done.
    fn let_happen(&mut self, effects: Effects, now: Moment) {
        for effect in effects {
            match effect {
                Effect::Tell(id, news) => self.hear_of(id, &news),
                Effect::Counts(who, what) => self.achieve(who.user, what, Step::By(1)),
                Effect::Remember(past) => {
                    self.desk
                        .note(SESSIONS, "what became of a newcomer", move |store| {
                            store.remember_guiding(&past)
                        });
                }
                Effect::Forward { by, whom } => {
                    self.report_on_behalf(Kind::GUARDIANS, by, whom, String::new(), now);
                }
            }
        }
    }

    /// Does what guides and guardians had time for until now.
    pub(super) fn tend_guides(&mut self, now: Moment) {
        let effects = self.duty.guides.ring(now.millis);
        self.let_happen(effects, now);
        if now.millis.saturating_sub(self.duty.tidied_at) >= TIDIED_EVERY {
            self.duty.tidied_at = now.millis;
            let effects = self.duty.guides.tidy(now.millis);
            self.let_happen(effects, now);
        }
    }

    /// Somebody leaves the hotel, whatever they were at.
    pub(super) fn leave_duty(&mut self, id: ConnectionId, now: Moment) {
        if let Some(who) = self.who(id) {
            let effects = self.duty.guides.leave(who, now.millis);
            self.let_happen(effects, now);
        }
    }

    /// Somebody wants to know whether they can report a bully now.
    pub(super) fn ask_to_report(&self, id: ConnectionId, now: Moment) {
        let answer = match self.duty.guides.reported_by(id, now.millis) {
            Ok(None) => watch::may_report(),
            Ok(Some(pending)) => packet::may_not_report(Some(&pending)),
            Err(TooSoon) => packet::may_not_report(None),
        };
        self.tell(id, answer);
    }

    /// Whether guardians see to a report of somebody in the same room, for this kind of topic.
    pub(super) fn is_for_guardians(&self, id: ConnectionId, room: i32, how: Handling) -> bool {
        how == Handling::Guardians
            && self.duty.guides.has_guardians()
            && self.whereabouts(id).is_some_and(|(own, _)| own == room)
    }

    /// Has guardians look at somebody in the same room, with what was said there.
    pub(super) fn put_on_trial(&self, id: ConnectionId, whom: ConnectionId, room: i32) {
        if self.duty.guides.is_on_trial(whom) {
            self.tell(id, packet::reported(Receipt::Known));
            return;
        }
        self.ask_then(
            WATCH,
            move |store| store.room_log(room),
            move |hotel, lines, now| match lines {
                Ok(lines) => hotel.open_trial(id, whom, room, lines, now),
                Err(error) => tracing::error!(%error, "nobody knows what was said in a room"),
            },
        );
    }

    fn open_trial(
        &mut self,
        id: ConnectionId,
        whom: ConnectionId,
        room: i32,
        lines: Vec<Line>,
        now: Moment,
    ) {
        let (Some(by), Some(who)) = (self.who(id), self.who(whom)) else {
            return;
        };
        let receipt = if self.duty.guides.is_on_trial(whom) {
            Receipt::Known
        } else if lines.is_empty() {
            Receipt::NoChat
        } else {
            let room = self.open.get(&room);
            let suspect = Suspect {
                who,
                name: self.person_named(whom),
                figure: self
                    .guest(whom)
                    .map_or_else(String::new, |guest| guest.account.figure.clone()),
                room: room.map_or_else(String::new, |room| room.record.name.clone()),
            };
            let by = (by, self.person_named(id));
            let effects = self.duty.guides.accuse(by, suspect, lines, now.millis);
            self.let_happen(effects, now);
            Receipt::Taken
        };
        self.tell(id, packet::reported(receipt));
    }
}
