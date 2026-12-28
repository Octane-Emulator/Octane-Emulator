//! What is done to people who do not behave.

use polaris_net::ConnectionId;

use super::entrance::key;
use super::moderation::{News, SUPPORT, level};
use super::{Hotel, Message, Moment, chat};
use crate::account::Ban;
use crate::command::packet::alert;
use crate::moderation::packet::{self, Clock, Verdict as Ending};
use crate::moderation::records::{Caution, Deed, NewBan, Reach, Sanction, Tally};
use crate::moderation::{Measure, Origin, Penalty, Subject, permits, until};
use crate::session::packet::{Dismissal, banned, dismissed};
use crate::session::{Order, Pick, Session, Term};
use crate::store::StoreError;

/// For how many hours somebody is muted when a moderator picks that.
const MUTED_FOR: i32 = 1;
/// How many others a ban reaches at most: behind a proxy everybody may be at one address.
const MOST_REACHED: usize = 50;
const SECONDS_IN_AN_HOUR: i32 = 3600;

/// Something that is to be done to somebody, who has been looked up.
#[derive(Debug)]
pub struct Case {
    /// Whoever wants it.
    by: ConnectionId,
    what: Errand,
    order: Order,
    /// Who it is, and what was done to them before.
    whom: Result<Option<(Subject, Vec<Sanction>)>, StoreError>,
}

#[derive(Debug)]
enum Errand {
    /// What a moderator has picked.
    Picked(Pick),
    /// What is usual.
    Usual,
    /// What is usual, and then these tickets are closed.
    Settle(Vec<i32>),
}

/// A ban that is to be.
#[derive(Debug, Clone)]
pub(super) struct Verdict {
    /// Why.
    pub(super) reason: String,
    /// For how many seconds.
    pub(super) seconds: i32,
    /// How far it reaches.
    pub(super) reach: Reach,
    /// What it is about, or -1.
    pub(super) topic: i32,
}

/// Whoever does something to somebody.
struct Staff {
    id: i32,
    name: String,
    rank: i32,
    address: String,
}

impl Hotel {
    /// A moderator tells somebody something.
    pub(super) fn alert_somebody(&self, id: ConnectionId, user: i32, text: &str) {
        let Some(by) = self.staff(id) else {
            return;
        };
        let Some(&whom) = self.connections.get(&user) else {
            self.tell_not_done(id, user);
            return;
        };
        if self.is_seeing_to(by.id, user) {
            self.tell(whom, packet::answer(text));
        } else if self.may_moderate(&by, whom) {
            self.tell(whom, packet::message(text));
        } else {
            self.tell(id, packet::result(user, false));
        }
    }

    /// A moderator has somebody leave the room they are in, and tells them why.
    pub(super) fn kick_out(&mut self, id: ConnectionId, order: &Order, now: Moment) {
        let Some(by) = self.staff(id) else {
            return;
        };
        let Some(&whom) = self.connections.get(&order.user) else {
            self.tell_not_done(id, order.user);
            return;
        };
        if self.stays(whom) || !self.may_moderate(&by, whom) {
            self.tell(id, packet::result(order.user, false));
            return;
        }
        if self.whereabouts(whom).is_some() {
            self.step_out(whom);
            self.tell(whom, polaris_game::room::packet::hotel_view());
        }
        self.tell(whom, packet::message(&order.text));
        self.enter(&by, order, "KICK", now);
        self.tell(id, packet::result(order.user, true));
    }

    fn staff(&self, id: ConnectionId) -> Option<Staff> {
        let session = self.sessions.get(&id)?;
        let account = &session.who()?.account;
        account.rank.holds(SUPPORT).then(|| Staff {
            id: account.id,
            name: account.name.clone(),
            rank: account.rank.id,
            address: session.caller.address.to_string(),
        })
    }

    fn may_moderate(&self, by: &Staff, whom: ConnectionId) -> bool {
        self.guest(whom)
            .is_some_and(|guest| self.ranks.may_act_on(by.rank, guest.account.rank.id))
    }

    /// Tells a moderator that something was not done, and if so that whoever it is about is not here.
    fn tell_not_done(&self, id: ConnectionId, user: i32) {
        self.tell(id, packet::result(user, false));
        if !self.connections.contains_key(&user) {
            let text = self
                .texts
                .say("generic.user.not_found", "%user% not found.")
                .replace("%user%", &self.house.watch.what_people_are);
            self.tell(id, packet::message(&text));
        }
    }

    /// A moderator picks what is to be done to somebody.
    pub(super) fn punish(&self, id: ConnectionId, pick: Pick, order: Order) {
        self.bring(id, Errand::Picked(pick), order);
    }

    /// A moderator does the usual to somebody.
    pub(super) fn punish_as_usual(&self, id: ConnectionId, order: Order) {
        self.bring(id, Errand::Usual, order);
    }

    /// A moderator does the usual to whoever a ticket is about, and is done with it and others.
    pub(super) fn settle_ticket(&self, id: ConnectionId, number: i32, with: Vec<i32>, topic: i32) {
        let Some(ticket) = self.watch.tickets.get(&number) else {
            return;
        };
        if self.theirs(id, vec![number]).is_empty() {
            let text = self.texts.say(
                "supporttools.not_ticket_owner",
                "You are not the moderator currently handling the ticket.",
            );
            self.tell(id, alert(&text));
            return;
        }
        let mut tickets: Vec<i32> = Vec::new();
        for ticket in with.into_iter().chain([number]) {
            if !tickets.contains(&ticket) {
                tickets.push(ticket);
            }
        }
        let order = Order {
            user: ticket.reported.0,
            text: String::new(),
            topic: if topic > 0 { topic } else { ticket.topic },
            ticket: number,
        };
        self.bring(id, Errand::Settle(tickets), order);
    }

    /// Has it looked up who something is to be done to.
    fn bring(&self, by: ConnectionId, what: Errand, order: Order) {
        let user = order.user;
        self.desk.ask(
            key(user),
            move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(None);
                };
                Ok(Some((whom, store.sanctions_on(user)?)))
            },
            move |whom| {
                let case = Case {
                    by,
                    what,
                    order,
                    whom,
                };
                Message::Moderation(by, Box::new(News::Brought(Box::new(case))))
            },
        );
    }

    /// Does to somebody what is to be done, if that is up to whoever wants it.
    pub(super) fn judge(&mut self, case: Case, now: Moment) {
        let Case {
            by: id,
            what,
            mut order,
            whom,
        } = case;
        let whom = whom.unwrap_or_else(|error| {
            tracing::error!(%error, "it could not be looked up who something is to be done to");
            None
        });
        let Some(by) = self.staff(id) else {
            return;
        };
        let user = order.user;
        let Some((whom, sanctions)) =
            whom.filter(|(whom, _)| self.ranks.may_act_on(by.rank, whom.rank))
        else {
            self.tell(id, packet::result(user, false));
            return;
        };
        let (is_done, name) = match what {
            Errand::Picked(pick) => self.carry_out_pick(&by, whom, pick, &order, now),
            Errand::Usual | Errand::Settle(_) => {
                let topic = self.watch.book.topic(order.topic);
                if topic.is_none() {
                    order.topic = 0;
                    if matches!(what, Errand::Usual) {
                        self.tell(id, packet::result(user, false));
                        return;
                    }
                }
                let level = self.house.watch.has_steps.then(|| level(&sanctions));
                let measure = Measure::due(&self.watch.book, topic, level);
                if !self.may_do(id, permits::needed_for(measure.penalty)) {
                    self.tell(id, packet::result(user, false));
                    return;
                }
                let is_done = self.carry_out_measure(&by, whom, &measure, &order, now);
                if !is_done {
                    self.tell_not_done(id, user);
                    return;
                }
                (is_done, measure.penalty.name())
            }
        };
        if is_done {
            self.enter(&by, &order, name, now);
        } else if name == Penalty::Warning.name() {
            self.tell_not_done(id, user);
            return;
        }
        self.tell(id, packet::result(user, is_done));
        if let Errand::Settle(tickets) = what {
            for ticket in self.theirs(id, tickets) {
                self.close_ticket(ticket, Some(Ending::Handled), true, now);
            }
        }
    }

    /// Does what a moderator has picked. Says whether it did, and what that is called.
    fn carry_out_pick(
        &mut self,
        by: &Staff,
        whom: Subject,
        pick: Pick,
        order: &Order,
        now: Moment,
    ) -> (bool, &'static str) {
        match pick {
            Pick::Warning => (
                self.warn(by, whom.user, &order.text, now),
                Penalty::Warning.name(),
            ),
            Pick::Mute => (
                self.mute_somebody(by, whom.user, &order.text, MUTED_FOR, now),
                Penalty::Mute.name(),
            ),
            Pick::Ban(term) => {
                let seconds = match term {
                    Term::Seconds(seconds) => seconds,
                    Term::ForEver => i32::try_from(now.seconds()).unwrap_or(i32::MAX),
                };
                let order = (order.text.as_str(), seconds, order.topic);
                self.banish(by, whom, order, Reach::Account, now);
                (true, Penalty::Ban.name())
            }
            Pick::BanComputer => {
                let seconds = i32::try_from(now.seconds()).unwrap_or(i32::MAX);
                // Where it is not known which one that is, others only share an address with them.
                let reach = if self.computer_of(&whom).is_empty() {
                    Reach::Account
                } else {
                    Reach::Machine
                };
                let order = (order.text.as_str(), seconds, order.topic);
                self.banish(by, whom, order, reach, now);
                (true, Penalty::Ban.name())
            }
            Pick::TradeLock(seconds) => {
                self.lock_trading(whom.user, &order.text, until(now.seconds(), seconds));
                (true, "TRADE_LOCK")
            }
        }
    }

    /// Does what is due. Says whether it did.
    fn carry_out_measure(
        &mut self,
        by: &Staff,
        whom: Subject,
        measure: &Measure,
        order: &Order,
        now: Moment,
    ) -> bool {
        let text = measure.reason(&order.text);
        let user = whom.user;
        if measure.origin == Origin::Preset {
            return match measure.penalty {
                Penalty::Warning => self.warn(by, user, &text, now),
                Penalty::Mute => self.mute_somebody(by, user, &text, measure.hours, now),
                Penalty::Ban => {
                    let order = (text.as_str(), measure.seconds(), order.topic);
                    self.banish(by, whom, order, Reach::Account, now);
                    true
                }
            };
        }

        // A step counts for whoever is not here as well.
        let muted_until =
            (measure.penalty == Penalty::Mute).then(|| until(now.seconds(), measure.seconds()));
        let sanction = Sanction::new(measure.origin, &text, muted_until, now.seconds());
        self.desk.note(key(user), "a sanction", move |store| {
            store.sanction(user, &sanction)
        });
        match measure.penalty {
            Penalty::Ban => {
                let order = (text.as_str(), measure.seconds(), order.topic);
                self.banish(by, whom, order, Reach::Account, now);
                return true;
            }
            Penalty::Mute => {
                // It is counted from the beginning of this second, so it is one second less.
                let left = muted_until
                    .unwrap_or(0)
                    .saturating_mul(1000)
                    .saturating_sub(now.millis)
                    .div_euclid(1000);
                let left = i32::try_from(left)
                    .ok()
                    .filter(|&left| left > 0)
                    .unwrap_or(SECONDS_IN_AN_HOUR);
                self.silence(user, left, now);
            }
            Penalty::Warning => {}
        }
        if measure.penalty == Penalty::Warning {
            self.tell_warning(user, &text);
        } else {
            self.tell_user(user, &text);
        }
        self.write_caution(by, user, measure.penalty, &text, measure.hours, now);
        true
    }

    /// Tells somebody something, wherever they are, if they are here.
    fn tell_user(&self, user: i32, text: &str) {
        if let Some(&id) = self.connections.get(&user) {
            self.tell(id, alert(text));
        }
    }

    /// Warns somebody, if they are here. Their client may show them the rules of the hotel once they have read it.
    fn tell_warning(&self, user: i32, text: &str) {
        if !self.house.watch.opens_rules {
            self.tell_user(user, text);
        } else if let Some(&id) = self.connections.get(&user) {
            self.tell(id, packet::caution_with(text, ""));
        }
    }

    fn warn(&self, by: &Staff, user: i32, text: &str, now: Moment) -> bool {
        if !self.connections.contains_key(&user) {
            return false;
        }
        self.tell_warning(user, text);
        self.write_caution(by, user, Penalty::Warning, text, 0, now);
        true
    }

    fn mute_somebody(
        &mut self,
        by: &Staff,
        user: i32,
        text: &str,
        hours: i32,
        now: Moment,
    ) -> bool {
        if !self.silence(user, hours.saturating_mul(SECONDS_IN_AN_HOUR), now) {
            return false;
        }
        self.tell_user(user, text);
        self.write_caution(by, user, Penalty::Mute, text, hours, now);
        true
    }

    /// Mutes somebody, who need not be here. Says whether it did: some are never muted.
    fn silence(&mut self, user: i32, seconds: i32, now: Moment) -> bool {
        let session = self
            .connections
            .get(&user)
            .and_then(|id| self.sessions.get_mut(id));
        if let Some(session) = session {
            return chat::mute(session, &self.desk, seconds, now);
        }
        let now = now.seconds();
        self.desk.note(key(user), "a mute", move |store| {
            store.mute_absent(user, seconds, now)
        });
        true
    }

    fn write_caution(
        &self,
        by: &Staff,
        user: i32,
        penalty: Penalty,
        reason: &str,
        hours: i32,
        now: Moment,
    ) {
        let caution = Caution {
            user,
            staff: by.id,
            penalty,
            reason: reason.to_owned(),
            hours,
        };
        let now = now.seconds();
        self.desk.note(key(user), "a caution", move |store| {
            store.caution(&caution, now)
        });
    }

    /// The computer somebody is at, or was last.
    fn computer_of(&self, whom: &Subject) -> String {
        let session = self.connections.get(&whom.user);
        let session = session.and_then(|id| self.sessions.get(id));
        session.map_or_else(
            || whom.machine.clone(),
            |session| session.caller.machine.clone(),
        )
    }

    /// Bans somebody because of what moderators have picked or what is due, and counts it.
    fn banish(
        &mut self,
        by: &Staff,
        whom: Subject,
        (reason, seconds, topic): (&str, i32, i32),
        reach: Reach,
        now: Moment,
    ) {
        self.count_up(whom.user, Tally::Bans);
        let verdict = Verdict {
            reason: reason.to_owned(),
            seconds,
            reach,
            topic,
        };
        self.ban((by.id, by.rank), whom, &verdict, now);
    }

    /// Bans somebody, and as far as it reaches those who are here from where they are. Whoever is
    /// here is shown out. Says how many there were, and how far it did reach.
    pub(super) fn ban(
        &mut self,
        by: (i32, i32),
        mut whom: Subject,
        verdict: &Verdict,
        now: Moment,
    ) -> (usize, Reach) {
        let user = whom.user;
        let id = self.connections.get(&user).copied();
        if let Some(session) = id.and_then(|id| self.sessions.get(&id)) {
            whom.address = session.caller.address.to_string();
            whom.machine.clone_from(&session.caller.machine);
        }
        let reach = match verdict.reach {
            Reach::Machine | Reach::Everything if whom.machine.is_empty() => Reach::Address,
            reach => reach,
        };
        let reach = match reach {
            Reach::Address | Reach::Everything if whom.address.is_empty() => Reach::Account,
            reach => reach,
        };
        tracing::info!(user, by = by.0, seconds = verdict.seconds, ?reach, "banned");

        // Nobody is reached through somebody who is not here.
        let others = if id.is_some() {
            self.reached(by, &whom, reach)
        } else {
            Vec::new()
        };
        if let Some(id) = id {
            let told = Ban {
                user: Some(user),
                reason: verdict.reason.clone(),
                until: now.seconds().saturating_add(verdict.seconds.into()),
            };
            self.tell(id, banned(user, &told, now.seconds()));
        }
        let mut count = 0_usize;
        for (id, whom) in std::iter::once((id, whom)).chain(others) {
            let user = whom.user;
            let ban = NewBan {
                whom,
                staff: by.0,
                at: now.seconds(),
                until: until(now.seconds(), verdict.seconds),
                reason: verdict.reason.clone(),
                reach,
                topic: verdict.topic,
            };
            self.desk
                .note(key(user), "a ban", move |store| store.banish(&ban));
            if let Some(id) = id {
                self.show_out_of_hotel(id, now);
            }
            count = count.saturating_add(1);
        }
        (count, reach)
    }

    /// Those who are here from where somebody is, and to whom whoever bans them may do that.
    fn reached(
        &self,
        by: (i32, i32),
        whom: &Subject,
        reach: Reach,
    ) -> Vec<(Option<ConnectionId>, Subject)> {
        let by_address = matches!(reach, Reach::Address | Reach::Everything);
        let by_machine = matches!(reach, Reach::Machine | Reach::Everything);
        let here = self.everybody().into_iter().filter_map(|id| {
            let session = self.sessions.get(&id)?;
            let account = &session.who()?.account;
            let subject = Subject {
                user: account.id,
                name: account.name.clone(),
                rank: account.rank.id,
                address: session.caller.address.to_string(),
                machine: session.caller.machine.clone(),
            };
            Some((Some(id), subject))
        });
        here.filter(|(_, other)| other.user != whom.user && other.user != by.0)
            .filter(|(_, other)| self.ranks.may_act_on(by.1, other.rank))
            .filter(|(_, other)| {
                by_address && other.address.eq_ignore_ascii_case(&whom.address)
                    || by_machine && other.machine.eq_ignore_ascii_case(&whom.machine)
            })
            .take(MOST_REACHED)
            .collect()
    }

    fn show_out_of_hotel(&mut self, id: ConnectionId, now: Moment) {
        self.check_out(id, now);
        if let Some(session) = self.sessions.get_mut(&id) {
            session.send(dismissed(Dismissal::Banned));
            session.dismiss();
        }
    }

    fn lock_trading(&mut self, user: i32, reason: &str, until: i64) {
        let why = reason.to_owned();
        self.desk.note(key(user), "a trade lock", move |store| {
            store.lock_trading(user, &why, until)
        });
        self.count_up(user, Tally::TradeLocks);
        if let Some(&id) = self.connections.get(&user) {
            if let Some(guest) = self.guest_mut(id) {
                guest.account.let_trade(false);
            }
            self.tell(id, alert(reason));
        }
    }

    /// Puts it in the hotel's book when something was done because of a ticket.
    fn enter(&self, by: &Staff, order: &Order, what: &str, now: Moment) {
        if order.ticket <= 0 {
            return;
        }
        let deed = Deed {
            staff: (by.id, by.name.clone()),
            action: "modtool.sanction".to_owned(),
            target: "user".to_owned(),
            id: order.user,
            label: String::new(),
            detail: format!(
                "type={what} issue={} topic={} ip={}",
                order.ticket, order.topic, by.address
            ),
            at: now.seconds(),
        };
        self.desk
            .note(key(by.id), "what staff have done", move |store| {
                store.enter(&deed)
            });
    }

    /// Gives a moderator who has just come in what they work with.
    pub(super) fn hand_out_tools(&self, id: ConnectionId, now: Moment) {
        let Some(account) = self.guest(id).map(|guest| &guest.account) else {
            return;
        };
        if account.rank.holds(SUPPORT) {
            let watch = &self.watch;
            let tickets = watch.tickets.values();
            let staff = (&account.rank, self.house.watch.asks_each);
            let tool = packet::tool(&watch.book, tickets, staff, now.seconds());
            self.tell(id, tool);
        }
    }

    /// Whoever has just come in still has what was done to them, and moderators their window.
    pub(super) fn pick_up_where_left(&mut self, id: ConnectionId, now: Moment) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let account = &mut guest.account;
        let sanctions = std::mem::take(&mut account.sanctions);
        let place = account.tool_window;
        let [_, _, width, _] = place;
        if width > 0 && account.rank.holds(SUPPORT) {
            self.tell(id, packet::window(place));
        }
        let Some(last) = sanctions.last() else {
            return;
        };
        let has_steps = self.house.watch.has_steps;
        let mut last = last.clone();
        let mut changed: Vec<Sanction> = Vec::new();
        let seconds = now.seconds();

        if has_steps && last.level > 0 && last.counts_until > seconds {
            let clock = Clock {
                now: seconds,
                timezone: &self.house.timezone,
            };
            self.tell(id, packet::standing(&self.watch.book, &sanctions, clock));
        } else if has_steps && last.level > 0 && last.counts_until != 0 {
            last.counts_until = 0;
        }

        // The lock may be from before the last thing that was done to them, and staff lock trading without steps too.
        let locked_until = sanctions
            .iter()
            .map(|sanction| sanction.trade_locked_until)
            .max()
            .unwrap_or(0);
        if locked_until > seconds {
            if last.trade_locked_until > seconds {
                self.let_trade(id, false);
            }
        } else if locked_until > 0 {
            last.trade_locked_until = 0;
            let earlier = sanctions.iter().filter(|earlier| earlier.id != last.id);
            for earlier in earlier.filter(|earlier| earlier.trade_locked_until > 0) {
                changed.push(Sanction {
                    trade_locked_until: 0,
                    ..earlier.clone()
                });
            }
            self.let_trade(id, true);
        }

        if has_steps && last.is_mute && last.muted_until > 0 {
            if last.muted_until <= seconds {
                last.muted_until = 0;
            } else if let Some(session) = self.sessions.get_mut(&id) {
                keep_silent(session, &self.desk, last.muted_until, now);
            }
        }
        if sanctions.last() != Some(&last) {
            changed.push(last);
        }
        if let Some(user) = self.guest(id).map(|guest| guest.account.id) {
            self.desk
                .note(key(user), "what was done to somebody", move |store| {
                    changed
                        .iter()
                        .try_for_each(|changed| store.set_sanction(changed))
                });
        }
    }

    /// Lets somebody trade, or not.
    fn let_trade(&mut self, id: ConnectionId, is_allowed: bool) {
        let Some(account) = self.guest_mut(id).map(|guest| &mut guest.account) else {
            return;
        };
        if account.may_trade == is_allowed {
            return;
        }
        account.let_trade(is_allowed);
        let user = account.id;
        self.desk
            .note(key(user), "whether they may trade", move |store| {
                store.allow_trading(user, is_allowed)
            });
    }
}

/// Mutes somebody until then, who usually is already.
fn keep_silent(session: &mut Session, desk: &crate::store::Desk, until: i64, now: Moment) {
    let Some(guest) = session.guest() else {
        return;
    };
    let from = guest.account.chat.muted_until.max(now.seconds());
    let missing = until.saturating_sub(from);
    chat::mute(session, desk, i32::try_from(missing).unwrap_or(0), now);
}
