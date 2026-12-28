//! Looking into and changing what somebody may do, whatever their rank says, by typing it.

use polaris_net::ConnectionId;

use super::Typist;
use crate::account::{Grant, Rank};
use crate::command::Typed;
use crate::command::packet::alert;
use crate::hotel::entrance::key;
use crate::hotel::{Hotel, Moment};
use crate::housekeeping::records::{RankChange, RankTerm};
use crate::moderation::Subject;
use crate::permission::records::OwnChange;
use crate::permission::{self, Own};
use crate::shop::NewBadge;
use crate::store::StoreError;

/// How many of the last things that were done are listed.
const LISTED: i32 = 15;

const USAGE: &str = ":perm check <user> <key> | log [user] | list <user> \
    | set <user> <key> <0|1|2> [30m|12h|7d|2w|perm] [reason] | unset <user> <key> \
    | rank <user> <rank> <30m|12h|7d|2w> [reason]";

const NOT_BELOW: &str = "You can only change users below your rank.";

/// Everything from an argument on. The lines people type end in a space.
fn rest(typed: &Typed, from: usize) -> String {
    let text = typed.text(from);
    text.strip_suffix(' ').unwrap_or(&text).to_owned()
}

/// What came of giving somebody a rank for a while: the rank they go back to and their badge, or why it was not done.
type Lent = Result<(i32, Option<NewBadge>), &'static str>;

impl Hotel {
    /// Does what is asked of who may do what.
    pub(super) fn see_to_permissions(&self, by: &Typist, typed: &Typed, now: Moment) {
        let word = typed.argument(0).unwrap_or_default().to_lowercase();
        let arguments = (typed.argument(1), typed.argument(2), typed.argument(3));
        match (word.as_str(), arguments) {
            ("check", (Some(name), Some(key), _)) => self.explain_permission(by, name, key),
            ("log", (name, _, _)) => self.list_permission_deeds(by, name),
            ("list", (Some(name), _, _)) => self.list_own_permissions(by, name),
            ("set", (Some(name), Some(key), Some(value))) => {
                self.set_own_permission(by, typed, (name, key, value), now);
            }
            ("unset", (Some(name), Some(key), _)) => self.unset_own_permission(by, name, key, now),
            ("rank", (Some(name), Some(rank), Some(time))) => {
                self.lend_rank_by(by, typed, (name, rank, time), now);
            }
            _ => self.notify(by.id, USAGE.to_owned()),
        }
    }

    /// Finds who goes by a name, and says so when nobody does.
    fn find_who(
        &self,
        by: &Typist,
        name: &str,
        then: impl FnOnce(&mut Self, &Typist, Subject, Moment) + Send + 'static,
    ) {
        let called = name.to_owned();
        self.ask_who(by, name, move |hotel, by, whom, now| match whom {
            Some(whom) => then(hotel, by, whom, now),
            None => hotel.notify(by.id, format!("No user called {called}.")),
        });
    }

    fn may_change(&self, by: &Typist, whom: &Subject) -> bool {
        whom.user != by.user && self.ranks.may_act_on(by.rank, whom.rank)
    }

    fn show_lines(&self, id: ConnectionId, lines: &[String]) {
        self.tell(id, alert(&lines.join("\r")));
    }

    fn explain_permission(&self, by: &Typist, name: &str, which: &str) {
        let which = which.to_owned();
        self.find_who(by, name, move |hotel, by, whom, now| {
            let (id, user) = (by.id, whom.user);
            hotel.ask_then(
                key(user),
                move |store| store.own_permissions(&[user], now.seconds()),
                move |hotel, own, _| {
                    let own = own.unwrap_or_else(|error| {
                        tracing::error!(user, %error, "what somebody may do cannot be read");
                        Vec::new()
                    });
                    let own = own.iter().map(|(_, own)| own).find(|own| own.key == which);
                    let Some(rank) = hotel.ranks.find(whom.rank) else {
                        return;
                    };
                    let is_known = hotel.is_permission(&which);
                    let is_here = hotel.connections.contains_key(&user);
                    let zone = &hotel.house.timezone;
                    let lines = permission::explained(
                        (&whom.name, &which),
                        rank,
                        own,
                        (is_known, is_here),
                        zone,
                    );
                    hotel.show_lines(id, &lines);
                },
            );
        });
    }

    /// Whether any rank has a value for a permission.
    fn is_permission(&self, key: &str) -> bool {
        let mut ranks = self.ranks.iter();
        ranks.any(|rank| rank.permissions.contains_key(key))
    }

    fn list_permission_deeds(&self, by: &Typist, name: Option<&str>) {
        let show = |hotel: &Self, id: ConnectionId, whose: Option<(i32, String)>| {
            let user = whose.as_ref().map(|&(user, _)| user);
            hotel.ask_then(
                key(user.unwrap_or_default()),
                move |store| store.permission_deeds(user, LISTED),
                move |hotel, deeds, _| {
                    let deeds = deeds.unwrap_or_else(|error| {
                        tracing::error!(%error, "what was done to permissions cannot be read");
                        Vec::new()
                    });
                    let title = whose.map_or_else(
                        || "Permission audit (newest first)".to_owned(),
                        |(_, name)| format!("Permission audit for {name}"),
                    );
                    let mut lines = vec![title];
                    let zone = &hotel.house.timezone;
                    lines.extend(deeds.iter().map(|deed| permission::line(deed, zone)));
                    if deeds.is_empty() {
                        lines.push("Nothing recorded yet.".to_owned());
                    }
                    hotel.show_lines(id, &lines);
                },
            );
        };
        let Some(name) = name else {
            return show(self, by.id, None);
        };
        // They are called as was typed, and not as they write it themselves.
        let called = name.to_owned();
        self.find_who(by, name, move |hotel, by, whom, _| {
            show(hotel, by.id, Some((whom.user, called)));
        });
    }

    fn list_own_permissions(&self, by: &Typist, name: &str) {
        self.find_who(by, name, move |hotel, by, whom, now| {
            let (id, user) = (by.id, whom.user);
            hotel.ask_then(
                key(user),
                move |store| {
                    let own = store.own_permissions(&[user], now.seconds())?;
                    Ok((own, store.rank_on_loan(user)?))
                },
                move |hotel, found: Result<_, StoreError>, _| match found {
                    Ok((own, loan)) => {
                        let own: Vec<Own> = own.into_iter().map(|(_, own)| own).collect();
                        let zone = &hotel.house.timezone;
                        let lines = permission::listed(&whom.name, &own, loan.as_ref(), zone);
                        hotel.show_lines(id, &lines);
                    }
                    Err(error) => {
                        tracing::error!(user, %error, "what somebody may do cannot be read");
                    }
                },
            );
        });
    }

    fn set_own_permission(
        &self,
        by: &Typist,
        typed: &Typed,
        (name, which, value): (&str, &str, &str),
        now: Moment,
    ) {
        let Some(grant) = permission::grant(value) else {
            let text = "The value is 0 (deny), 1 (allow) or 2 (only with room rights).";
            return self.notify(by.id, text.to_owned());
        };
        if !self.is_permission(which) {
            let text = format!("No rank defines {which}. Check the key name.");
            return self.notify(by.id, text);
        }
        let holds = |permission: &str| {
            let guest = self.guest(by.id);
            guest.is_some_and(|guest| guest.account.rank.holds(permission))
        };
        if grant != Grant::Denied && !holds(which) {
            return self.notify(
                by.id,
                "You can only grant keys you hold yourself.".to_owned(),
            );
        }
        let time = typed.argument(4);
        let lasts = time
            .and_then(permission::duration)
            .filter(|&lasts| lasts >= 0);
        let reason = rest(typed, if lasts.is_some() { 5 } else { 4 });
        let lasts = lasts.unwrap_or_default();
        let time = time.filter(|_| lasts > 0).unwrap_or("permanent");
        let change = OwnChange {
            user: 0,
            key: which.to_owned(),
            own: Some(Own {
                key: which.to_owned(),
                grant,
                until: permission::end(now.seconds(), lasts),
                reason,
                by: by.name.clone(),
            }),
            by: (by.user, by.name.clone()),
            via: format!("perm {time}"),
            at: now.seconds(),
        };
        self.find_who(by, name, move |hotel, by, whom, _| {
            hotel.change_permission(by, whom, change);
        });
    }

    fn unset_own_permission(&self, by: &Typist, name: &str, which: &str, now: Moment) {
        let change = OwnChange {
            user: 0,
            key: which.to_owned(),
            own: None,
            by: (by.user, by.name.clone()),
            via: "perm".to_owned(),
            at: now.seconds(),
        };
        self.find_who(by, name, move |hotel, by, whom, _| {
            hotel.change_permission(by, whom, change);
        });
    }

    /// Changes what somebody has of their own, if whoever asks may do that to them.
    fn change_permission(&self, by: &Typist, whom: Subject, change: OwnChange) {
        if !self.may_change(by, &whom) {
            return self.notify(by.id, NOT_BELOW.to_owned());
        }
        let (id, user) = (by.id, whom.user);
        let change = OwnChange { user, ..change };
        let told = change.clone();
        self.ask_then(
            key(user),
            move |store| {
                let is_done = store.change_own_permission(&change)?;
                Ok((is_done, store.own_permissions(&[user], change.at)?))
            },
            move |hotel, done: Result<_, StoreError>, now| {
                let (name, key) = (&whom.name, &told.key);
                let text = match (done, &told.own) {
                    (Ok((true, own)), set) => {
                        let own = own.into_iter().map(|(_, own)| own).collect();
                        hotel.come_to_own(user, own, now);
                        match set {
                            Some(set) => {
                                let until = permission::until(set.until, &hotel.house.timezone);
                                format!("{name}: {key} = {}, {until}.", set.value())
                            }
                            None => format!("{name}: {key} follows the rank again."),
                        }
                    }
                    (Ok((false, _)), _) => format!("{name} has no own value for {key}."),
                    (Err(error), set) => {
                        tracing::error!(user, %error, "what somebody may do stays as it was");
                        let what = if set.is_some() { "save" } else { "remove" };
                        format!("Could not {what} it; see the emulator log.")
                    }
                };
                hotel.notify(id, text);
            },
        );
    }

    /// Gives somebody a rank until some time, after which they have the one from before again.
    fn lend_rank_by(
        &self,
        by: &Typist,
        typed: &Typed,
        (name, which, time): (&str, &str, &str),
        now: Moment,
    ) {
        let rank = match which.parse() {
            Ok(number) => self.ranks.find(number),
            Err(_) => self.rank_called(which),
        };
        let Some(rank) = rank.cloned() else {
            return self.notify(by.id, format!("No rank {which}."));
        };
        let Some(lasts) = permission::duration(time).filter(|&lasts| lasts > 0) else {
            let text = "Give a time like 30m, 12h, 7d or 2w. For a lasting rank use :give_rank.";
            return self.notify(by.id, text.to_owned());
        };
        let term = RankTerm {
            until: permission::end(now.seconds(), lasts),
            then: 0,
            why: rest(typed, 4),
        };
        let time = time.to_owned();
        self.find_who(by, name, move |hotel, by, whom, now| {
            if !hotel.may_change(by, &whom) || !hotel.ranks.may_act_on(by.rank, rank.id) {
                let text = "You can only give ranks below yours, to users below your rank.";
                return hotel.notify(by.id, text.to_owned());
            }
            hotel.lend_rank_to(by, whom, rank, (term, time), now);
        });
    }

    fn lend_rank_to(
        &self,
        by: &Typist,
        whom: Subject,
        rank: Rank,
        (term, time): (RankTerm, String),
        now: Moment,
    ) {
        let (id, user, until) = (by.id, whom.user, term.until);
        let here = self.here(user).and_then(|id| self.guest(id));
        let badges = here.map(|guest| (guest.account.rank.badge.clone(), rank.badge.clone()));
        // Those whose ranks they may give: what is there already may end on a higher one.
        let ranks = self.ranks.iter().map(|rank| rank.id);
        let may_give: Vec<i32> = ranks
            .filter(|&other| self.ranks.may_act_on(by.rank, other))
            .collect();
        let mut change = RankChange {
            user,
            rank: rank.id,
            by: (by.user, by.name.clone()),
            via: time,
            term: None,
            badges,
            at: now.seconds(),
        };
        self.ask_then(
            key(user),
            move |store| {
                let before = store.rank_to_return_to(user)?;
                if before.is_some_and(|before| !may_give.contains(&before)) {
                    return Ok(Err(
                        "A temporary rank set by a higher rank is running; it ends on a rank above yours.",
                    ));
                }
                let then = before.unwrap_or(whom.rank);
                change.term = Some(RankTerm { then, ..term });
                Ok(Ok((then, store.set_rank(&change)?)))
            },
            move |hotel, lent: Result<Lent, StoreError>, now| {
                let text = match lent {
                    Ok(Ok((then, badge))) => {
                        hotel.give_rank(user, rank.id, badge.as_ref(), now);
                        let until = permission::until(until, &hotel.house.timezone);
                        let (name, rank) = (&whom.name, &rank.name);
                        format!("{name} is {rank} {until}, then rank {then} again.")
                    }
                    Ok(Err(why)) => why.to_owned(),
                    Err(error) => {
                        tracing::error!(user, %error, "a rank is not lent");
                        "Could not give the rank; see the emulator log.".to_owned()
                    }
                };
                hotel.notify(id, text);
            },
        );
    }
}
