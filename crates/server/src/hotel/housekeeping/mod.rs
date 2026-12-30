//! What staff do from their own window in the client.
//!
//! Each of them is told what came of it, and what was done is written down with who did it. What takes
//! the database is asked in one go, by the clerk who writes about whatever it is done to: who may do it to
//! whom, and that it is done. What there is to tell others comes after that.

mod closing;
mod desk;
mod economy;
mod people;
mod rooms;
mod sheets;
mod site;

use std::collections::HashMap;
use std::fmt;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use octane_game::Command;
use octane_net::ConnectionId;

use super::{Hotel, Message, Moment};
use crate::house::House;
use crate::housekeeping::maintenance::TICK;
use crate::housekeeping::{Maintenance, Target, WINDOW, deed, packet};
use crate::rcon::errand::refusal;
use crate::rcon::{Outcome, Reply, Waiting};
use crate::session::HousekeepingRequest;
use crate::store::{Store, StoreError};
pub(super) use closing::Countdown;

const INVALID: &str = "housekeeping.error.invalid_input";
const TOO_LONG: &str = "housekeeping.error.input_too_long";
const NOT_ALLOWED: &str = "housekeeping.error.no_permission";
const LOCKED_DOWN: &str = "housekeeping.error.lockdown";
const TOO_HIGH: &str = "housekeeping.error.rank_too_high";
const NOBODY: &str = "housekeeping.error.user_not_found";
const NOT_HERE: &str = "housekeeping.error.user_offline";
const NO_ROOM: &str = "housekeeping.error.room_not_found";
const FAILED: &str = "housekeeping.error.db_failed";

/// What staff have changed about how the hotel is run, and what is still to come of that.
#[derive(Debug)]
pub(super) struct Office {
    /// Whether nobody but those of the highest rank may use the window.
    is_locked_down: bool,
    /// Whether the hotel is closed.
    pub(super) maintenance: Maintenance,
    /// When it will be, if that is said.
    countdown: Option<Countdown>,
    /// Which rooms are muted, and until when, in seconds since 1970.
    pub(super) mutes: HashMap<i32, i64>,
    /// Who wants which room deleted, and what is written down of it then.
    deleting: HashMap<i32, (Operator, Act)>,
    /// When it is next looked whose rank is over.
    looks_at: Instant,
}

impl Office {
    /// As the hotel opens.
    pub(super) fn new(house: &House, now: Instant) -> Self {
        Self {
            is_locked_down: house.is_locked_down,
            maintenance: house.maintenance.clone(),
            countdown: None,
            mutes: HashMap::new(),
            deleting: HashMap::new(),
            looks_at: now.checked_add(TICK).unwrap_or(now),
        }
    }

    /// When there is next something to do, as far as that is known.
    pub(super) fn wakes_at(&self, now: Moment) -> Option<Instant> {
        let first = self.mutes.values().min();
        let unmutes = first.and_then(|&until| {
            let left = u64::try_from(until.saturating_sub(now.seconds())).unwrap_or(0);
            now.instant
                .checked_add(std::time::Duration::from_secs(left))
        });
        let countdown = self.countdown.as_ref().map(|countdown| countdown.next);
        [Some(self.looks_at), unmutes, countdown]
            .into_iter()
            .flatten()
            .min()
    }
}

/// How the hotel goes on once the database has answered.
pub struct Rest(Box<GoOn>);

type GoOn = dyn FnOnce(&mut Hotel, Moment) + Send;

/// What the hotel does once a room is through with the command that this is in, or has not got it.
struct Afterwards {
    hotel: Sender<Message>,
    then: Option<Box<GoOn>>,
}

impl Drop for Afterwards {
    fn drop(&mut self) {
        if let Some(then) = self.then.take() {
            // Nobody is left to hear it when the hotel has closed.
            drop(self.hotel.send(Message::Housekeeping(Rest(then))));
        }
    }
}

/// Something for the hotel to do, once this gets to it.
pub(super) fn later(then: impl FnOnce(&mut Hotel, Moment) + Send + 'static) -> Message {
    Message::Housekeeping(Rest(Box::new(then)))
}

impl fmt::Debug for Rest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Rest")
    }
}

/// Where whoever has something done is told what came of it.
#[derive(Debug, Clone)]
enum Seat {
    /// At the window.
    Window(ConnectionId),
    /// On the hotel's own website, which is told once.
    Site(Arc<Mutex<Option<Waiting>>>),
}

/// Whoever is at the window, or the hotel's own website.
#[derive(Debug, Clone)]
struct Operator {
    seat: Seat,
    user: i32,
    name: String,
    rank: i32,
    /// Where they are.
    address: String,
}

impl Operator {
    /// The connection of whoever is at the window.
    const fn window(&self) -> Option<ConnectionId> {
        match self.seat {
            Seat::Window(id) => Some(id),
            Seat::Site(_) => None,
        }
    }

    /// Answers a website, unless it has been.
    fn answer(site: &Mutex<Option<Waiting>>, reply: Reply) {
        let waiting = site.lock().ok().and_then(|mut site| site.take());
        if let Some(waiting) = waiting {
            waiting.tell(reply);
        }
    }
}

/// Who may do something to whom.
#[derive(Debug, Clone, Copy)]
struct Guard {
    /// Whether it is the website, which may do anything to anybody.
    is_site: bool,
    /// The rank of whoever is at the window.
    rank: i32,
    /// The highest there is.
    highest: i32,
}

impl Guard {
    /// Whether they may do something to somebody of a rank, or give it to somebody.
    const fn may(self, rank: i32) -> bool {
        self.is_site
            || self.rank > 0
                && rank > 0
                && self.highest > 0
                && (rank < self.rank || self.is_highest() && rank <= self.rank)
    }

    /// Whether theirs is the highest there is.
    const fn is_highest(self) -> bool {
        self.is_site || self.rank >= self.highest
    }

    /// Whether they may do something to this user. Somebody there is not stands in nobody's way.
    fn may_target(self, store: &dyn Store, user: i32) -> Result<bool, StoreError> {
        Ok(self.is_site || user > 0 && store.rank_of(user)?.is_none_or(|rank| self.may(rank)))
    }
}

/// Something that is to be done.
struct Task {
    by: Operator,
    /// What it is called.
    action: String,
    /// What it is about, for the desk.
    key: u64,
    /// What is said when the database does not take it.
    failure: &'static str,
}

/// What was done: what is written down of it, and what whoever did it is told.
#[derive(Debug, Clone)]
struct Act {
    action: String,
    target: Target,
    label: String,
    detail: String,
    /// The number they are told.
    number: i32,
    /// What they are told besides.
    says: String,
}

impl Act {
    /// Something done to this, with this to say about it.
    fn new(target: Target, detail: impl Into<String>) -> Self {
        Self {
            action: String::new(),
            target,
            label: String::new(),
            detail: detail.into(),
            number: match target {
                Target::User(number) | Target::Room(number) => number,
                Target::Hotel(_) => 0,
            },
            says: String::new(),
        }
    }

    /// What it was done to is called this.
    fn labelled(mut self, label: &str) -> Self {
        label.clone_into(&mut self.label);
        self
    }

    /// They are told this number instead.
    const fn numbered(mut self, number: i32) -> Self {
        self.number = number;
        self
    }
}

/// What came of asking the database for something: that, or why it is not to be.
type Answer<T> = Result<Result<T, &'static str>, StoreError>;

impl Hotel {
    /// Somebody does something in the window, if they may.
    pub(super) fn keep_house(
        &mut self,
        id: ConnectionId,
        request: HousekeepingRequest,
        now: Moment,
    ) {
        let Some(by) = self.operator(id) else {
            return;
        };
        if let Err(why) = self.may_use(&by, request.area()) {
            return self.tell(id, packet::result("housekeeping.denied", Err(why), ""));
        }
        match request {
            HousekeepingRequest::FindByName(name) => self.find_citizen_called(id, &name, now),
            HousekeepingRequest::FindUser(user) => self.find_citizen(id, user, now),
            HousekeepingRequest::FindRoom(room) => self.find_premises(id, room, now),
            HousekeepingRequest::SearchRooms {
                name,
                is_whole,
                most,
            } => self.search_premises(id, &name, is_whole, most, now),
            HousekeepingRequest::Overview => self.show_overview(id, now),
            HousekeepingRequest::Log(most) => self.show_log(id, most),
            HousekeepingRequest::Sheet {
                name,
                target,
                reveals,
            } => self.show_sheet(id, &by, (&name, target), reveals, now),
            request => self.see_to(by, request, now),
        }
    }

    /// Does what is asked, for somebody who may ask it.
    fn see_to(&mut self, by: Operator, request: HousekeepingRequest, now: Moment) {
        match request {
            // Those who look something up have been seen to.
            HousekeepingRequest::FindByName(_)
            | HousekeepingRequest::FindUser(_)
            | HousekeepingRequest::FindRoom(_)
            | HousekeepingRequest::SearchRooms { .. }
            | HousekeepingRequest::Overview
            | HousekeepingRequest::Log(_)
            | HousekeepingRequest::Sheet { .. } => {}
            HousekeepingRequest::Ban(user, reason, hours) => {
                self.bar(by, user, &reason, hours);
            }
            HousekeepingRequest::Unban(user) => self.unbar(by, user, now),
            HousekeepingRequest::Mute(user, reason, minutes) => {
                self.mute_citizen(&by, user, &reason, minutes, now);
            }
            HousekeepingRequest::Kick(user, reason) => self.show_away(&by, user, &reason, now),
            HousekeepingRequest::Disconnect(user, reason) => {
                self.cut_off(&by, user, &reason, now);
            }
            HousekeepingRequest::SetRank {
                user,
                rank,
                seconds,
            } => self.promote(by, user, rank, seconds, now),
            HousekeepingRequest::LockTrading(user, hours, reason) => {
                self.forbid_trading(by, user, hours, &reason, now);
            }
            HousekeepingRequest::ResetPassword(user) => self.reset_password(by, user),
            HousekeepingRequest::EditNotes {
                action,
                user,
                note,
                text,
            } => self.edit_notes(by, &action, (user, note), &text, now),
            HousekeepingRequest::SetOpen(room, is_open) => self.open_up(by, room, is_open, now),
            HousekeepingRequest::MuteRoom(room, minutes) => {
                self.mute_premises(by, room, minutes, now);
            }
            HousekeepingRequest::EmptyRoom(room) => self.empty_premises(by, room, now),
            HousekeepingRequest::HandOver(room, to) => self.hand_over_room(by, room, to, now),
            HousekeepingRequest::DeleteRoom(room) => self.tear_down(by, room, now),
            HousekeepingRequest::SetRoom(wish) => self.set_premises(by, &wish, now),
            HousekeepingRequest::GiveCredits(user, amount) => self.grant(by, user, None, amount),
            HousekeepingRequest::GiveCurrency {
                user,
                currency,
                amount,
            } => self.grant(by, user, Some(currency), amount),
            HousekeepingRequest::GiveItems {
                user,
                article,
                count,
            } => self.grant_items(by, user, article, count),
            HousekeepingRequest::SetClub(user, days) => self.set_club(by, user, days, now),
            HousekeepingRequest::Alert(what, whom) => self.address(&by, &what, &whom, now),
            HousekeepingRequest::Reload(what) => self.reload(by, &what, now),
            HousekeepingRequest::LiftBan(ban) => self.revoke_ban(by, ban, now),
            HousekeepingRequest::Maintain {
                action,
                message,
                minutes,
            } => self.maintain(&by, &action, &message, minutes, now),
            HousekeepingRequest::EditWords {
                action,
                word,
                replacement,
            } => self.edit_words(by, &action, &word, &replacement),
            HousekeepingRequest::SetPermission {
                permission,
                rank,
                value,
            } => self.permit(by, &permission, rank, value),
            HousekeepingRequest::LockDown(is_on) => self.lock_down(by, is_on),
            HousekeepingRequest::RemovePicture(picture, bars) => {
                self.take_picture_down(by, picture, bars);
            }
        }
    }

    /// Sees to what is due by now: rooms that may talk again, the hotel closing, ranks that are over.
    pub(super) fn keep_time(&mut self, now: Moment) {
        self.lift_room_mutes(now);
        self.count_down(now);
        if self.office.looks_at <= now.instant {
            self.office.looks_at = now.instant.checked_add(TICK).unwrap_or(now.instant);
            self.end_ranks(now);
        }
    }

    /// Goes on with what waited for the database.
    pub(super) fn go_on(&mut self, rest: Rest, now: Moment) {
        rest.0(self, now);
    }

    fn operator(&self, id: ConnectionId) -> Option<Operator> {
        let session = self.sessions.get(&id)?;
        let account = &session.who()?.account;
        Some(Operator {
            seat: Seat::Window(id),
            user: account.id,
            name: account.name.clone(),
            rank: account.rank.id,
            address: session.caller.address.to_string(),
        })
    }

    fn may_use(&self, by: &Operator, area: Option<&str>) -> Result<(), &'static str> {
        if !self.holds(by, WINDOW) {
            return Err(NOT_ALLOWED);
        }
        if self.office.is_locked_down && !self.guard(by).is_highest() {
            return Err(LOCKED_DOWN);
        }
        if area.is_some_and(|area| !self.holds(by, area)) {
            return Err(NOT_ALLOWED);
        }
        Ok(())
    }

    fn holds(&self, by: &Operator, permission: &str) -> bool {
        let Some(id) = by.window() else {
            return true;
        };
        self.guest(id)
            .is_some_and(|guest| guest.account.rank.holds(permission))
    }

    fn guard(&self, by: &Operator) -> Guard {
        Guard {
            is_site: by.window().is_none(),
            rank: by.rank,
            highest: self.ranks.iter().map(|rank| rank.id).max().unwrap_or(0),
        }
    }

    /// Asks the database something, and goes on with the answer.
    pub(super) fn ask_then<T: Send + 'static>(
        &self,
        key: u64,
        question: impl FnOnce(&dyn Store) -> Result<T, StoreError> + Send + 'static,
        then: impl FnOnce(&mut Self, Result<T, StoreError>, Moment) + Send + 'static,
    ) {
        self.desk.ask(key, question, move |answer| {
            Message::Housekeeping(Rest(Box::new(move |hotel, now| then(hotel, answer, now))))
        });
    }

    /// Has a room write down everything as it is, if it is open, and goes on after that.
    pub(in crate::hotel) fn once_written_down(
        &self,
        room: i32,
        then: impl FnOnce(&mut Self, Moment) + Send + 'static,
    ) {
        let done = Afterwards {
            hotel: self.inbox.clone(),
            then: Some(Box::new(then)),
        };
        self.tell_room(room, Command::WriteDown(Box::new(done)));
    }

    /// Has the database do something, if it is to be. After that whoever wanted it is told, and it is
    /// written down.
    fn have_done<T: Send + 'static>(
        &self,
        task: Task,
        work: impl FnOnce(&dyn Store) -> Answer<T> + Send + 'static,
        then: impl FnOnce(&mut Self, &Operator, T, Moment) -> Act + Send + 'static,
    ) {
        let Task {
            by,
            action,
            key,
            failure,
        } = task;
        self.ask_then(key, work, move |hotel, answer, now| match answer {
            Ok(Ok(done)) => {
                let act = then(hotel, &by, done, now);
                hotel.finish_act(&by, &action, &act, now);
            }
            Ok(Err(why)) => hotel.refuse_act(&by, &action, why),
            Err(error) => {
                tracing::error!(action, %error, "it could not be done");
                hotel.refuse_act(&by, &action, failure);
            }
        });
    }

    fn refuse_act(&self, by: &Operator, action: &str, why: &str) {
        match &by.seat {
            Seat::Window(id) => self.tell(*id, packet::result(action, Err(why), "")),
            Seat::Site(site) => Operator::answer(site, refusal(why)),
        }
    }

    /// Something is done.
    fn finish_act(&self, by: &Operator, action: &str, act: &Act, now: Moment) {
        match &by.seat {
            Seat::Window(id) => {
                self.tell(*id, packet::result(action, Ok(act.number), &act.says));
            }
            Seat::Site(site) => {
                Operator::answer(site, Reply::new(Outcome::Done, act.says.clone()));
            }
        }
        let logged_as = if act.action.is_empty() {
            action
        } else {
            &act.action
        };
        self.write_act(by, (logged_as, act.target, &act.label), &act.detail, now);
    }

    fn write_act(&self, by: &Operator, what: (&str, Target, &str), detail: &str, now: Moment) {
        self.write_act_of((by.user, &by.name), &by.address, what, detail, now);
    }

    fn write_act_of(
        &self,
        (user, name): (i32, &str),
        address: &str,
        what: (&str, Target, &str),
        detail: &str,
        now: Moment,
    ) {
        let deed = deed(
            (user, name.to_owned()),
            address,
            what,
            detail,
            now.seconds(),
        );
        tracing::info!(
            user,
            action = deed.action,
            target = deed.target,
            id = deed.id,
            "done"
        );
        self.desk.note(
            super::entrance::key(user),
            "what staff have done",
            move |store| store.enter(&deed),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Guard;

    #[test]
    fn those_of_the_highest_rank_may_do_so_to_each_other() {
        let guard = |rank| Guard {
            is_site: false,
            rank,
            highest: 7,
        };
        assert!(guard(7).may(7));
        assert!(guard(6).may(5));
        assert!(!guard(6).may(6));
        assert!(!guard(6).may(7));
        assert!(!guard(7).may(0));
        assert!(!guard(0).may(0));
    }
}
