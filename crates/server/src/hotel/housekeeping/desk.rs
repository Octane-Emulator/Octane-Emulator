//! The hotel itself: how it is doing, what is said to those in it, and what it goes by.

use octane_net::ConnectionId;

use super::super::moderation::WATCH;
use super::super::{Hotel, Moment};
use super::{Act, INVALID, NO_ROOM, NOT_ALLOWED, NOT_HERE, Operator, TOO_HIGH, TOO_LONG, Task};
use crate::account::Grant;
use crate::command::packet::hotel_alert;
use crate::housekeeping::{
    KEYS, LONGEST_ALERT, Tallies, Target, fits, may_pass_on, normal, on_one_line, packet,
};
use crate::knowledge::{Lesson, Subject};
use crate::store::{Store, StoreError};

/// How much of the log is shown at most.
const MOST_LINES: i32 = 500;
/// How long a word may be that the hotel does not want to read.
const LONGEST_WORD: usize = 256;
/// And what is read in its place.
const LONGEST_REPLACEMENT: usize = 16;
/// The setting that says whether nobody but those of the highest rank may use the window.
const LOCKDOWN: &str = "housekeeping.lockdown";
/// Whoever holds this may say which words the hotel does not want to read.
const FILTERS_WORDS: &str = "cmd_filterword";
/// Whoever holds this may say who may do what.
const CHANGES_PERMISSIONS: &str = "cmd_update_permissions";
/// Whoever holds this is told what is for the staff.
const STAFF: &str = "cmd_staffalert";

/// The ranks that have something of a permission, as the database has it.
pub(super) fn holders(store: &dyn Store, permission: &str) -> Result<Vec<i32>, StoreError> {
    let permission = store.permission(permission)?.unwrap_or_default();
    let ranks = permission.ranks.into_iter();
    Ok(ranks
        .filter(|&(_, value)| value > 0)
        .map(|(rank, _)| rank)
        .collect())
}

/// For whom something is that is said: a word, and who or which where there is more than one.
fn recipient(whom: &str) -> (&str, &str) {
    let whom = normal(whom);
    match whom.split_once(':') {
        Some((scope, target)) => (scope, normal(target)),
        None if whom.is_empty() => ("hotel", ""),
        None => (whom, ""),
    }
}

/// What it is called to take somebody's picture.
const REMOVES_PICTURE: &str = "profile_image.remove";

impl Hotel {
    /// Says something to everybody, to somebody, in a room or to the staff.
    pub(super) fn address(&self, by: &Operator, what: &str, whom: &str, now: Moment) {
        const ACTION: &str = "hotel.alert";
        let what = normal(what);
        let (scope, target) = recipient(whom);
        if what.is_empty() {
            return self.refuse_act(by, ACTION, "housekeeping.error.alert_empty");
        }
        if !fits(what, LONGEST_ALERT) {
            return self.refuse_act(by, ACTION, TOO_LONG);
        }
        let (people, target, label) = match scope {
            "hotel" => {
                let mut people = self.everybody();
                people.retain(|&id| {
                    self.guest(id)
                        .is_some_and(|guest| !guest.account.preferences.blocks_alerts)
                });
                (people, Target::Hotel(0), String::new())
            }
            "user" => {
                let them = self.person(target);
                let Some((id, them)) = them.and_then(|id| Some((id, self.guest(id)?))) else {
                    return self.refuse_act(by, ACTION, NOT_HERE);
                };
                let name = them.account.name.clone();
                (vec![id], Target::User(them.account.id), name)
            }
            "room" => {
                let room = target.parse().unwrap_or(0);
                let Some(open) = self.open.get(&room) else {
                    return self.refuse_act(by, ACTION, "housekeeping.error.room_not_active");
                };
                let name = open.record.name.clone();
                (self.people_in(room), Target::Room(room), name)
            }
            "staff" => (self.holders(STAFF), Target::Hotel(0), String::new()),
            _ => return self.refuse_act(by, ACTION, INVALID),
        };
        let reached = i32::try_from(people.len()).unwrap_or(i32::MAX);
        let text = format!("{what}\r\n-{}", by.name);
        self.tell_each(people, &hotel_alert(&text, ""));
        let detail = format!("reached={reached} message={}", on_one_line(what));
        let mut act = Act::new(target, detail).labelled(&label).numbered(reached);
        if scope != "hotel" {
            act.action = format!("{ACTION}.{scope}");
        }
        self.finish_act(by, ACTION, &act, now);
    }

    pub(super) fn show_overview(&self, id: ConnectionId, now: Moment) {
        let at = now.seconds();
        self.ask_then(
            WATCH,
            move |store| store.tallies(at),
            move |hotel, tallies, now| {
                let (here, tallies, open_for) = hotel.figures(tallies, now);
                hotel.tell(
                    id,
                    packet::overview(here, &tallies, open_for, super::site::VERSION),
                );
            },
        );
    }

    /// How many people and rooms with people in them there are, what the database has counted, and for how many
    /// seconds the hotel has been open.
    pub(super) fn figures(
        &self,
        tallies: Result<Tallies, StoreError>,
        now: Moment,
    ) -> ((i32, i32), Tallies, i32) {
        let tallies = tallies.unwrap_or_else(|error| {
            tracing::error!(%error, "the hotel could not be counted");
            Tallies::default()
        });
        let count = |number: usize| i32::try_from(number).unwrap_or(i32::MAX);
        let here = (count(self.connections.len()), count(self.crowds().count()));
        let open_for = now.instant.saturating_duration_since(self.opened_at);
        let open_for = i32::try_from(open_for.as_secs()).unwrap_or(i32::MAX);
        (here, tallies, open_for)
    }

    pub(super) fn show_log(&self, id: ConnectionId, most: i32) {
        let most = most.clamp(1, MOST_LINES);
        self.ask_then(
            id.get(),
            move |store| store.deeds(most),
            move |hotel, lines, _| {
                let lines = lines.unwrap_or_else(|error| {
                    tracing::error!(%error, "the log could not be read");
                    Vec::new()
                });
                hotel.tell(id, packet::log(&lines));
            },
        );
    }

    /// Has something read again that the hotel goes by.
    pub(super) fn reload(&mut self, by: Operator, what: &str, now: Moment) {
        let action = format!("hotel.reload.{what}");
        let (permission, subject) = match what {
            "catalog" => ("cmd_update_catalogue", Subject::Assortment),
            "texts" => ("cmd_update_texts", Subject::Texts),
            "permissions" => (CHANGES_PERMISSIONS, Subject::Ranks),
            "navigator" => ("cmd_update_navigator", Subject::Directory),
            "wordfilter" => ("cmd_update_wordfilter", Subject::Words),
            "items" => ("cmd_update_items", Subject::Furniture),
            "config" => ("cmd_update_config", Subject::Rules),
            _ => return self.refuse_act(&by, &action, "housekeeping.error.reload_unknown"),
        };
        if !self.holds(&by, permission) {
            return self.refuse_act(&by, &action, NOT_ALLOWED);
        }
        let act = Act::new(Target::Hotel(0), format!("target={what}"));
        if subject == Subject::Assortment
            && by.window().is_some_and(|id| !self.may_restock(id, now))
        {
            return self.finish_act(&by, &action, &act, now);
        }
        self.ask_then(
            super::super::entrance::key(by.user),
            move |store| subject.learn(store),
            move |hotel, lesson, now| {
                let is_learnt = lesson.is_ok();
                hotel.heed(&by, subject, lesson, now);
                if is_learnt {
                    hotel.finish_act(&by, &action, &act, now);
                } else {
                    hotel.refuse_act(&by, &action, "housekeeping.error.reload_failed");
                }
            },
        );
    }

    /// Goes by something that has been read again. Whoever is at the window hears of it.
    fn heed(
        &mut self,
        by: &Operator,
        subject: Subject,
        lesson: Result<Lesson, StoreError>,
        now: Moment,
    ) {
        match (by.window(), lesson) {
            (Some(id), lesson) => self.learnt(id, subject, lesson, now),
            (None, Ok(lesson)) => {
                let who = (by.user, by.name.clone());
                self.note_ranks(who, "update_permissions", &lesson, now);
                self.go_by(lesson, now);
            }
            (None, Err(error)) => tracing::error!(?subject, %error, "it could not be read again"),
        }
    }

    /// Lifts a ban, by its number.
    pub(super) fn revoke_ban(&self, by: Operator, ban: i32, now: Moment) {
        const ACTION: &str = "ban.revoke";
        const NONE: &str = "housekeeping.error.no_active_ban";
        if ban <= 0 {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let (guard, at) = (self.guard(&by), now.seconds());
        self.have_done(
            Task::new(by, ACTION, WATCH),
            move |store| {
                let Some(user) = store.banned_by(ban, at)?.filter(|&user| user > 0) else {
                    return Ok(Err(NONE));
                };
                if !guard.may_target(store, user)? {
                    return Ok(Err(TOO_HIGH));
                }
                Ok(store.revoke_ban(ban, at)?.then_some(user).ok_or(NONE))
            },
            move |_, _, user, _| Act::new(Target::User(user), format!("ban={ban}")).numbered(ban),
        );
    }

    /// Takes a picture that somebody has put on their profile, and perhaps has them put up no more.
    pub(super) fn take_picture_down(&self, by: Operator, picture: i32, bars: bool) {
        if picture <= 0 {
            return self.refuse_act(&by, REMOVES_PICTURE, INVALID);
        }
        let (guard, album) = (self.guard(&by), self.house.album.clone());
        let operator = by.user;
        self.have_done(
            Task::new(by, REMOVES_PICTURE, WATCH),
            move |store| {
                let Some(likeness) = store.likeness(picture)? else {
                    return Ok(Err(INVALID));
                };
                if !guard.may_target(store, likeness.user)? {
                    return Ok(Err(TOO_HIGH));
                }
                album.remove(store, &likeness, operator)?;
                if bars {
                    store.bar_likeness(likeness.user, true)?;
                }
                Ok(Ok(likeness.user))
            },
            move |_, _, user, _| {
                let bars = if bars { " block=1" } else { "" };
                let detail = format!("picture={picture}{bars}");
                Act::new(Target::User(user), detail).numbered(picture)
            },
        );
    }

    /// Has the hotel not want to read a word, or not mind it any more.
    pub(super) fn edit_words(&self, by: Operator, action: &str, word: &str, replacement: &str) {
        let what = normal(action);
        let action = format!("hotel.wordfilter.{what}");
        if !self.holds(&by, FILTERS_WORDS) {
            return self.refuse_act(&by, &action, NOT_ALLOWED);
        }
        let (word, replacement) = (normal(word).to_owned(), normal(replacement));
        if word.is_empty() || !fits(&word, LONGEST_WORD) {
            return self.refuse_act(&by, &action, INVALID);
        }
        if !fits(replacement, LONGEST_REPLACEMENT) {
            return self.refuse_act(&by, &action, TOO_LONG);
        }
        let is_new = match what {
            "add" => true,
            "remove" => false,
            _ => return self.refuse_act(&by, &action, INVALID),
        };
        let replacement = if replacement.is_empty() {
            self.house.chat.mask.clone()
        } else {
            replacement.to_owned()
        };
        let mut detail = format!("word={}", on_one_line(&word));
        if is_new {
            detail.extend([" replacement=", &on_one_line(&replacement)]);
        }
        self.have_done(
            Task {
                failure: "housekeeping.error.wordfilter_failed",
                ..Task::new(by, action, WATCH)
            },
            move |store| {
                if is_new {
                    store.add_word(&word, &replacement)?;
                } else if !store.drop_word(&word)? {
                    return Ok(Err("housekeeping.error.word_not_found"));
                }
                Ok(Ok(Subject::Words.learn(store)))
            },
            move |hotel, by, lesson, now| {
                hotel.heed(by, Subject::Words, lesson, now);
                Act::new(Target::Hotel(0), detail)
            },
        );
    }

    /// Has a rank have so much of a permission.
    pub(super) fn permit(&self, by: Operator, name: &str, rank: i32, value: i32) {
        const ACTION: &str = "hotel.permission.set";
        if !self.holds(&by, CHANGES_PERMISSIONS) {
            return self.refuse_act(&by, ACTION, NOT_ALLOWED);
        }
        let guard = self.guard(&by);
        if !guard.may(rank) {
            return self.refuse_act(&by, ACTION, TOO_HIGH);
        }
        let name = normal(name).to_owned();
        if name.is_empty() || self.ranks.find(rank).is_none() {
            return self.refuse_act(&by, ACTION, INVALID);
        }
        let own = by
            .window()
            .and_then(|id| self.guest(id))
            .and_then(|guest| guest.account.rank.permissions.get(&name).copied())
            .unwrap_or(Grant::Denied);
        let passes_on = guard.is_highest() || may_pass_on(own, value);
        let detail = format!(
            "permission={} rank={rank} value={value}",
            on_one_line(&name)
        );
        self.have_done(
            Task {
                failure: "housekeeping.error.permission_failed",
                ..Task::new(by, ACTION, WATCH)
            },
            move |store| {
                let permission = store.permission(&name)?;
                if permission.is_none_or(|it| !(0..=it.most).contains(&value)) {
                    return Ok(Err(INVALID));
                }
                if !passes_on {
                    return Ok(Err(NOT_ALLOWED));
                }
                if KEYS.contains(&name.as_str()) && value == 0 {
                    let mut others = holders(store, &name)?;
                    others.retain(|&other| other != rank);
                    if store.count_ranked(&others, 0)? == 0 {
                        return Ok(Err("housekeeping.error.lockout"));
                    }
                }
                store.set_permission(&name, rank, value)?;
                Ok(Ok(Subject::Ranks.learn(store)))
            },
            move |hotel, by, lesson, now| {
                hotel.heed(by, Subject::Ranks, lesson, now);
                Act::new(Target::Hotel(rank), detail)
            },
        );
    }

    /// Has nobody but those of the highest rank use the window, or everybody again.
    pub(super) fn lock_down(&self, by: Operator, is_on: bool) {
        const ACTION: &str = "hotel.lockdown";
        if !self.guard(&by).is_highest() {
            return self.refuse_act(&by, ACTION, TOO_HIGH);
        }
        let value = if is_on { "1" } else { "0" };
        self.have_done(
            Task::new(by, ACTION, WATCH),
            move |store| store.keep_settings(&[(LOCKDOWN, value.to_owned())]).map(Ok),
            move |hotel, _, (), _| {
                hotel.office.is_locked_down = is_on;
                let mut act = Act::new(Target::Hotel(0), "").numbered(i32::from(is_on));
                act.action = format!("{ACTION}{}", if is_on { ".on" } else { ".off" });
                act
            },
        );
    }

    /// Whether there is a room, for a sheet of it.
    pub(super) fn no_room(&self, room: i32) -> Option<&'static str> {
        self.deleted.contains(&room).then_some(NO_ROOM)
    }
}

#[cfg(test)]
mod tests {
    use super::recipient;

    #[test]
    fn what_is_said_is_for_everybody_unless_it_says_for_whom() {
        for (whom, read) in [
            ("", ("hotel", "")),
            (" staff ", ("staff", "")),
            ("user: Ada:B ", ("user", "Ada:B")),
            ("room:7", ("room", "7")),
        ] {
            assert_eq!(recipient(whom), read, "{whom}");
        }
    }
}
