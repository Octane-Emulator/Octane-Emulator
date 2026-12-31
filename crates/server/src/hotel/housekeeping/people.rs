//! Looking people up, and dealing with them.

use octane_game::room::packet::hotel_view;
use octane_net::ConnectionId;
use serde::Serialize;

use super::super::entrance::key;
use super::super::sanctions::Verdict;
use super::super::{Hotel, Moment};
use super::{Act, FAILED, INVALID, NOBODY, NOT_HERE, Operator, TOO_HIGH, TOO_LONG, Task};
use crate::account::packet as account_packet;
use crate::furniture::packet::{BADGE, things_are_new};
use crate::housekeeping::records::{RankChange, RankTerm};
use crate::housekeeping::{
    Citizen, KEYS, LONGEST_NAME, LONGEST_REASON, Target, fits, normal, on_one_line, packet, seconds,
};
use crate::market;
use crate::moderation::records::Reach;
use crate::purse::Currency;
use crate::rcon::json;
use crate::room::regime::UNKICKABLE;
use crate::shop::{NewBadge, notice, packet as shop};
use crate::store::{Store, StoreError};

const AN_HOUR: i32 = 3600;
const A_MINUTE: i32 = 60;
/// The longest somebody has a rank for a while: a year, in seconds.
const LONGEST_TERM: i32 = 365 * 24 * AN_HOUR;
/// The rank of those whose own is no longer there.
const FIRST_RANK: i32 = 1;

/// What new passwords are made of: nothing that looks like something else.
const LETTERS: &[u8; 55] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789";
/// How long they are.
const PASSWORD_LENGTH: usize = 12;
/// How much work it is to try one.
const COST: u32 = 10;

/// A new password as a website is told it.
#[derive(Serialize)]
struct NewPassword {
    password: String,
}

/// A password nobody can guess, and how it is kept.
fn new_password() -> Option<(String, String)> {
    let mut password = String::with_capacity(PASSWORD_LENGTH);
    while password.len() < PASSWORD_LENGTH {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).ok()?;
        // Four times as many numbers as there are letters. Whatever is over would favour the first.
        let letters = bytes
            .iter()
            .filter(|&&byte| usize::from(byte) < 4 * LETTERS.len());
        let letters = letters.filter_map(|&byte| LETTERS.get(usize::from(byte) % LETTERS.len()));
        let missing = PASSWORD_LENGTH.saturating_sub(password.len());
        password.extend(letters.take(missing).map(|&letter| char::from(letter)));
    }
    let hash = bcrypt::hash_with_result(&password, COST).ok()?;
    Some((password, hash.format_for_version(bcrypt::Version::TwoA)))
}

/// Whether nobody would be left who can say who may do what, if somebody went from one rank to another.
fn would_lock_out(
    store: &dyn Store,
    user: i32,
    (from, to): (i32, i32),
) -> Result<bool, StoreError> {
    for name in KEYS {
        let holders = super::desk::holders(store, name)?;
        if holders.contains(&from)
            && !holders.contains(&to)
            && store.count_ranked(&holders, user)? == 0
        {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Hotel {
    pub(super) fn find_citizen_called(&self, id: ConnectionId, name: &str, now: Moment) {
        let name = normal(name);
        if name.is_empty() || !fits(name, LONGEST_NAME) {
            return self.tell(id, packet::citizen(None, now.seconds()));
        }
        let here = self.person(name).and_then(|other| self.guest(other));
        if let Some(user) = here.map(|guest| guest.account.id) {
            return self.find_citizen(id, user, now);
        }
        let name = name.to_owned();
        let at = now.seconds();
        self.ask_then(
            id.get(),
            move |store| match store.user_called(&name)? {
                Some((user, _)) => store.citizen(user, at),
                None => Ok(None),
            },
            move |hotel, them, now| hotel.show_citizen(id, them, now),
        );
    }

    pub(super) fn find_citizen(&self, id: ConnectionId, user: i32, now: Moment) {
        if user <= 0 {
            return self.tell(id, packet::citizen(None, now.seconds()));
        }
        let at = now.seconds();
        self.ask_then(
            key(user),
            move |store| store.citizen(user, at),
            move |hotel, them, now| hotel.show_citizen(id, them, now),
        );
    }

    fn show_citizen(
        &self,
        id: ConnectionId,
        them: Result<Option<Citizen>, StoreError>,
        now: Moment,
    ) {
        let mut them = them.unwrap_or_else(|error| {
            tracing::error!(%error, "a user could not be looked up");
            None
        });
        if let Some(them) = &mut them {
            let session = self.connections.get(&them.id);
            let session = session.and_then(|id| self.sessions.get(id));
            // What the hotel knows itself is newer.
            if let Some((session, guest)) = session.and_then(|it| Some((it, it.who()?))) {
                let account = &guest.account;
                them.is_here = true;
                them.rank = account.rank.id;
                them.last_here = guest.came_at;
                them.address = session.caller.address.to_string();
                them.may_trade = account.may_trade;
                // What was written down of trading has been looked at when they came in.
                them.trade_locked_until = 0;
                them.achievement_score = account.achievement_score;
                them.muted_until = them.muted_until.max(account.chat.muted_until);
                let of = |currency| account.purse.amount(currency);
                them.money = [
                    of(Currency::CREDITS),
                    of(Currency::DUCKETS),
                    of(Currency::DIAMONDS),
                ];
            }
        }
        let rank = them.as_ref().and_then(|them| self.ranks.find(them.rank));
        let them = them.as_ref().map(|them| (them, rank));
        self.tell(id, packet::citizen(them, now.seconds()));
    }

    pub(super) fn bar(&self, by: Operator, user: i32, reason: &str, hours: i32) {
        const ACTION: &str = "user.ban";
        let reason = normal(reason).to_owned();
        if user <= 0 || hours <= 0 || !fits(&reason, LONGEST_REASON) {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let guard = self.guard(&by);
        self.have_done(
            Task::new(by, ACTION, key(user)),
            move |store| {
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                let subject = store.subject(user)?;
                Ok(subject.ok_or("housekeeping.error.ban_failed"))
            },
            move |hotel, by, subject, now| {
                let detail = format!("hours={hours} reason={}", on_one_line(&reason));
                let verdict = Verdict {
                    reason,
                    seconds: seconds(hours, AN_HOUR),
                    reach: Reach::Account,
                    topic: 0,
                };
                hotel.ban((by.user, by.rank), subject, &verdict, now);
                Act::new(Target::User(user), detail)
            },
        );
    }

    pub(super) fn unbar(&self, by: Operator, user: i32, now: Moment) {
        const ACTION: &str = "user.unban";
        if user <= 0 {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let guard = self.guard(&by);
        // Those of the highest rank may lift each other's.
        let highest = by.rank.saturating_sub(i32::from(!guard.is_highest()));
        let remark = self.texts.say("unbanned", "unbanned");
        let (staff, at) = (by.user, now.seconds());
        self.have_done(
            Task::new(by, ACTION, key(user)),
            move |store| {
                let Some(them) = store.subject(user)? else {
                    return Ok(Err(NOBODY));
                };
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                let were_any = store.lift_bans(&them.name, (staff, highest), &remark, at)?;
                Ok(were_any
                    .then_some(them.name)
                    .ok_or("housekeeping.error.no_active_ban"))
            },
            move |_, _, name, _| Act::new(Target::User(user), format!("username={name}")),
        );
    }

    /// Somebody who is in the hotel, for something to be done to them that needs them to be.
    fn within_reach(&self, by: &Operator, user: i32) -> Result<ConnectionId, &'static str> {
        let id = self.connections.get(&user).copied().ok_or(NOT_HERE)?;
        let rank = self.guest(id).map(|guest| guest.account.rank.id);
        if rank.is_some_and(|rank| self.guard(by).may(rank)) {
            Ok(id)
        } else {
            Err(TOO_HIGH)
        }
    }

    /// Tells somebody why something is done to them, if there is anything to say.
    fn tell_why(&self, id: ConnectionId, reason: &str) {
        if !reason.is_empty() {
            self.put_before(id, reason);
        }
    }

    pub(super) fn mute_citizen(
        &mut self,
        by: &Operator,
        user: i32,
        reason: &str,
        minutes: i32,
        now: Moment,
    ) {
        const ACTION: &str = "user.mute";
        let reason = normal(reason);
        if user <= 0 || minutes <= 0 || !fits(reason, LONGEST_REASON) {
            return self.refuse_act(by, ACTION, INVALID);
        }
        let id = match self.within_reach(by, user) {
            Ok(id) => id,
            Err(why) => return self.refuse_act(by, ACTION, why),
        };
        self.keep_quiet(id, seconds(minutes, A_MINUTE), now);
        self.tell_why(id, reason);
        let detail = format!("minutes={minutes} reason={}", on_one_line(reason));
        self.finish_act(by, ACTION, &Act::new(Target::User(user), detail), now);
    }

    pub(super) fn show_away(&mut self, by: &Operator, user: i32, reason: &str, now: Moment) {
        const ACTION: &str = "user.kick";
        let reason = normal(reason);
        if user <= 0 || !fits(reason, LONGEST_REASON) {
            return self.refuse_act(by, ACTION, INVALID);
        }
        let id = match self.within_reach(by, user) {
            Ok(id) => id,
            Err(why) => return self.refuse_act(by, ACTION, why),
        };
        let stays = self
            .guest(id)
            .is_some_and(|guest| guest.account.rank.holds(UNKICKABLE));
        if stays {
            return self.refuse_act(by, ACTION, "housekeeping.error.target_unkickable");
        }
        if self.whereabouts(id).is_some() {
            self.step_out(id);
            self.tell(id, hotel_view());
        }
        self.tell_why(id, reason);
        let detail = format!("reason={}", on_one_line(reason));
        self.finish_act(by, ACTION, &Act::new(Target::User(user), detail), now);
    }

    pub(super) fn cut_off(&mut self, by: &Operator, user: i32, reason: &str, now: Moment) {
        const ACTION: &str = "user.disconnect";
        let reason = normal(reason);
        if user <= 0 || !fits(reason, LONGEST_REASON) {
            return self.refuse_act(by, ACTION, INVALID);
        }
        let id = match self.within_reach(by, user) {
            Ok(id) => id,
            Err(why) => return self.refuse_act(by, ACTION, why),
        };
        self.tell_why(id, reason);
        let detail = format!("reason={}", on_one_line(reason));
        self.finish_act(by, ACTION, &Act::new(Target::User(user), detail), now);
        self.check_out(id, now);
        if let Some(session) = self.sessions.get_mut(&id) {
            session.dismiss();
        }
    }

    pub(super) fn promote(&self, by: Operator, user: i32, rank: i32, lasts: i32, now: Moment) {
        const ACTION: &str = "user.set_rank";
        if user <= 0 || rank <= 0 || !(0..=LONGEST_TERM).contains(&lasts) {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let Some(new) = self.ranks.find(rank) else {
            return self.refuse_act(&by, ACTION, "housekeeping.error.rank_not_found");
        };
        let guard = self.guard(&by);
        if !guard.may(rank) {
            return self.refuse_act(&by, ACTION, TOO_HIGH);
        }
        let here = self.connections.get(&user).and_then(|&id| self.guest(id));
        let here = here.map(|guest| &guest.account.rank);
        let badges = here.map(|old| (old.badge.clone(), new.badge.clone()));
        let known = here.map(|old| old.id);
        let at = now.seconds();
        let until = (lasts > 0).then(|| at.saturating_add(lasts.into()));
        let giver = (by.user, by.name.clone());
        self.have_done(
            Task::new(by, ACTION, key(user)),
            move |store| {
                let before = match known {
                    Some(rank) => rank,
                    None => store.rank_of(user)?.unwrap_or(0),
                };
                if before <= 0 {
                    return Ok(Err(NOBODY));
                }
                if !guard.may(before) {
                    return Ok(Err(TOO_HIGH));
                }
                if would_lock_out(store, user, (before, rank))? {
                    return Ok(Err("housekeeping.error.lockout"));
                }
                let term = match until {
                    Some(until) => Some(RankTerm {
                        until,
                        then: store.rank_to_return_to(user)?.unwrap_or(before),
                        why: "housekeeping".to_owned(),
                    }),
                    None => None,
                };
                let badge = store.set_rank(&RankChange {
                    user,
                    rank,
                    by: giver,
                    via: "housekeeping".to_owned(),
                    term,
                    badges,
                    at,
                })?;
                Ok(Ok((before, badge)))
            },
            move |hotel, _, (before, badge), now| {
                hotel.give_rank(user, rank, badge.as_ref(), now);
                let until = until.map_or_else(String::new, |until| format!(" until={until}"));
                let detail = format!("fromRankId={before} rankId={rank}{until}");
                Act::new(Target::User(user), detail)
            },
        );
    }

    /// Somebody has another rank from now on, and is told if they are here.
    pub(in crate::hotel) fn give_rank(
        &mut self,
        user: i32,
        rank: i32,
        badge: Option<&NewBadge>,
        now: Moment,
    ) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let Some(rank) = self.ranks.find(rank).cloned() else {
            return;
        };
        let name = rank.name.clone();
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let before = guest.account.rank.badge.clone();
        guest.hold(&rank);
        let has_lost_one = guest.lose_badge(&before);
        if let Some(badge) = badge {
            let received = self.texts.say(
                "commands.generic.cmd_badge.received",
                "Yahoooo! You've received a badge!",
            );
            self.badge_here(id, badge, "");
            self.tell(id, things_are_new(&[(BADGE, vec![badge.id])]));
            self.tell(id, notice::badge_notice(&badge.code, &received));
        }
        if has_lost_one {
            self.show_badges(id);
        }
        if let Some(account) = self.guest(id).map(|guest| &guest.account) {
            self.tell(id, account_packet::permissions(account, now.seconds()));
            self.tell(id, account_packet::perks(account, &self.house));
        }
        self.hand_out_tools(id, now);
        self.refresh_rights(id, now);
        let care = &self.house.shop;
        self.tell(id, shop::renewed());
        self.tell_builder(id, now);
        self.tell(id, shop::discount(care));
        self.tell(id, market::packet::settings(&self.house.market));
        self.tell(id, shop::gifts(&self.shop, care));
        self.tell(id, self.recycler_prizes());
        let told = self
            .texts
            .say("commands.generic.cmd_give_rank.new_rank", "");
        self.put_before(id, &told.replace("id", &name));
    }

    /// Has those go back to the rank they had whose other one is over.
    pub(super) fn end_ranks(&self, now: Moment) {
        let at = now.seconds();
        self.ask_then(
            super::super::moderation::WATCH,
            move |store| store.ranks_over(at),
            |hotel, over, now| match over {
                Ok(over) => {
                    for (user, rank) in over {
                        hotel.end_rank(user, rank, now);
                    }
                }
                Err(error) => tracing::error!(%error, "nobody's rank ends"),
            },
        );
    }

    fn end_rank(&self, user: i32, rank: i32, now: Moment) {
        let rank = self
            .ranks
            .find(rank)
            .or_else(|| self.ranks.find(FIRST_RANK));
        let Some(rank) = rank else {
            return;
        };
        let here = self.connections.get(&user).and_then(|&id| self.guest(id));
        let change = RankChange {
            user,
            rank: rank.id,
            by: (0, "system".to_owned()),
            via: "temporary rank ended".to_owned(),
            term: None,
            badges: here.map(|guest| (guest.account.rank.badge.clone(), rank.badge.clone())),
            at: now.seconds(),
        };
        let rank = rank.id;
        self.ask_then(
            key(user),
            move |store| {
                // It may have been given to them for longer meanwhile, or another for good.
                let is_over = store
                    .ranks_over(change.at)?
                    .iter()
                    .any(|&(who, _)| who == user);
                if is_over {
                    store.set_rank(&change).map(Some)
                } else {
                    Ok(None)
                }
            },
            move |hotel, badge, now| match badge {
                Ok(Some(badge)) => hotel.give_rank(user, rank, badge.as_ref(), now),
                Ok(None) => {}
                Err(error) => tracing::error!(user, %error, "a rank that is over stays"),
            },
        );
    }

    pub(super) fn forbid_trading(
        &self,
        by: Operator,
        user: i32,
        hours: i32,
        reason: &str,
        now: Moment,
    ) {
        const ACTION: &str = "user.trade_lock";
        let reason = normal(reason).to_owned();
        if user <= 0 || hours <= 0 || !fits(&reason, LONGEST_REASON) {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let guard = self.guard(&by);
        let until = now
            .seconds()
            .saturating_add(seconds(hours, AN_HOUR).into())
            .min(i32::MAX.into());
        let why = reason.clone();
        self.have_done(
            Task::new(by, ACTION, key(user)),
            move |store| {
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                let is_there = store.forbid_trading(user, &why, until)?;
                Ok(is_there.then_some(()).ok_or(NOBODY))
            },
            move |hotel, _, (), _| {
                if let Some(&id) = hotel.connections.get(&user) {
                    if let Some(guest) = hotel.guest_mut(id) {
                        guest.account.let_trade(false);
                    }
                    hotel.tell_why(id, &reason);
                }
                let reason = on_one_line(&reason);
                let detail = format!("hours={hours} lockedUntil={until} reason={reason}");
                Act::new(Target::User(user), detail)
            },
        );
    }

    /// Gives somebody another password, which only whoever asked for it is told.
    pub(super) fn reset_password(&self, by: Operator, user: i32) {
        const ACTION: &str = "user.reset_password";
        if user <= 0 {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let guard = self.guard(&by);
        self.have_done(
            Task::new(by, ACTION, key(user)),
            move |store| {
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                let Some((password, hash)) = new_password() else {
                    return Ok(Err("housekeeping.error.hash_failed"));
                };
                let is_there = store.set_password(user, &hash)?;
                Ok(is_there.then_some(password).ok_or(NOBODY))
            },
            move |hotel, by, password, now| {
                // Whoever had the old one may be in. Whoever is at the window has yet to read the new one there.
                if hotel.here(user).is_some_and(|id| by.window() != Some(id)) {
                    hotel.sign_out(user, now);
                }
                let mut act = Act::new(Target::User(user), "password_reset=1");
                act.says = if by.window().is_some() {
                    password
                } else {
                    json(&NewPassword { password })
                };
                act
            },
        );
    }

    pub(super) fn edit_notes(
        &self,
        by: Operator,
        action: &str,
        (user, note): (i32, i32),
        text: &str,
        now: Moment,
    ) {
        let (what, text) = (normal(action), normal(text).to_owned());
        let action = format!("user.note.{what}");
        let is_new = what == "add";
        // Whether there is such a user is looked at first.
        let fault = if user <= 0 {
            Some(NOBODY)
        } else if !is_new && what != "delete" || is_new && text.is_empty() {
            Some(INVALID)
        } else if is_new && !fits(&text, LONGEST_REASON) {
            Some(TOO_LONG)
        } else {
            None
        };
        let (author, at) = ((by.user, by.name.clone()), now.seconds());
        // A website may take away anybody's.
        let whose = by.window().map(|_| by.user);
        let length = text.encode_utf16().count();
        self.have_done(
            Task {
                failure: "housekeeping.error.note_failed",
                ..Task::new(by, action, key(user))
            },
            move |store| {
                if user <= 0 || store.rank_of(user)?.is_none() {
                    return Ok(Err(NOBODY));
                }
                if let Some(fault) = fault {
                    return Ok(Err(fault));
                }
                if is_new {
                    store.add_note(user, (author.0, &author.1), &text, at)?;
                    return Ok(Ok(()));
                }
                let is_theirs = store.drop_note(note, user, whose)?;
                Ok(is_theirs.then_some(()).ok_or(if whose.is_some() {
                    "housekeeping.error.note_not_yours"
                } else {
                    "housekeeping.error.note_not_found"
                }))
            },
            move |_, _, (), _| {
                let detail = if is_new {
                    format!("note_length={length}")
                } else {
                    format!("note_id={note}")
                };
                Act::new(Target::User(user), detail).numbered(0)
            },
        );
    }
}

impl Task {
    /// Something to do that has nothing of its own to say when it fails.
    pub(super) fn new(by: Operator, action: impl Into<String>, key: u64) -> Self {
        Self {
            by,
            action: action.into(),
            key,
            failure: FAILED,
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "the tests are to fail then")]
mod tests {
    use super::{LETTERS, new_password};

    #[test]
    fn a_new_password_opens_what_is_kept_of_it() {
        let (password, hash) = new_password().unwrap();
        assert_eq!(password.len(), 12);
        assert!(password.bytes().all(|letter| LETTERS.contains(&letter)));
        assert!(hash.starts_with("$2a$10$"), "{hash}");
        assert!(bcrypt::verify(&password, &hash).unwrap());
        assert_ne!(new_password().unwrap().0, password);
    }
}
