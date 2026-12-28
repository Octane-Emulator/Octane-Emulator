//! What is done with people because a website asks for it.

use polaris_game::Command;
use polaris_game::room::profile::Introduction;

use super::super::entrance::key;
use super::super::friends::FRIENDSHIPS;
use super::super::sanctions::Verdict;
use super::super::{Hotel, Moment, chat};
use super::{ORIGIN, is_somebody};
use crate::account::packet as account;
use crate::chat::Ignored;
use crate::chat::packet::silenced;
use crate::command::packet::alert;
use crate::friend::packet::asks;
use crate::housekeeping::records::RankChange;
use crate::housekeeping::{Target, deed, on_one_line};
use crate::moderation::records::Reach;
use crate::rcon::order::{Respects, Update};
use crate::rcon::{Outcome, Reply, Waiting};

/// What a ban is about that a website asks for: nothing in particular.
const NO_TOPIC: i32 = 0;
/// For how many seconds the client of somebody who is not muted any more counts down.
const LAST_SECONDS: i32 = 3;

impl Hotel {
    pub(super) fn set_motto_of(&mut self, by: Waiting, user: i32, motto: String) {
        if let Some(guest) = self.guest_called(user) {
            guest.account.motto.clone_from(&motto);
        }
        if let Some(id) = self.here(user) {
            let news = Introduction {
                motto: Some(motto.clone()),
                ..Introduction::default()
            };
            self.act(id, |visit| Command::Introduce(visit, news));
        }
        self.ask_for_site(
            by,
            (key(user), Reply::done()),
            move |store| store.set_motto(user, &motto).map(Ok),
            |_, (), _| Reply::done(),
        );
    }

    /// Mutes somebody who is in the hotel, or no longer. Those who are never muted are not, and nobody hears of it.
    pub(super) fn silence_guest(&mut self, user: i32, seconds: i32, now: Moment) -> Option<Reply> {
        let id = self.here(user)?;
        let session = self.sessions.get_mut(&id)?;
        if seconds > 0 {
            chat::mute(session, &self.desk, seconds, now);
            return Some(Reply::done());
        }
        session.guest()?.account.chat.muted_until = 0;
        session.send(silenced(LAST_SECONDS));
        self.desk
            .note(key(user), "a mute", move |store| store.mute(user, 0));
        Some(Reply::done())
    }

    pub(super) fn silence_absent(&self, by: Waiting, user: i32, seconds: i32, now: Moment) {
        let until = if seconds == 0 {
            0
        } else {
            now.seconds().saturating_add(seconds.into())
        };
        self.ask_for_site(
            by,
            (key(user), Reply::done()),
            move |store| {
                let is_known = store.mute_until(user, until)?;
                Ok(if is_known {
                    Ok(())
                } else {
                    Err(Reply::new(Outcome::NoUser, ""))
                })
            },
            |_, (), _| Reply::done(),
        );
    }

    pub(super) fn allow_naming(&mut self, by: Waiting, user: i32, is_allowed: bool) {
        let is_here = self.here(user).is_some();
        if let Some(guest) = self.guest_called(user) {
            guest.account.may_change_name = is_allowed;
        }
        if let Some(id) = self.here(user) {
            if is_allowed {
                let text = self.texts.say("rcon.alert.user.change_username", "");
                self.tell(id, alert(&text));
            }
            self.show_themselves(user);
        }
        let sent = || Reply::new(Outcome::Done, "Sent successfully.");
        let failed = || Reply::refused("There was an error updating this user.");
        let failure = if is_here { sent() } else { failed() };
        self.ask_for_site(
            by,
            (key(user), failure),
            move |store| {
                let is_known = store.allow_naming(user, is_allowed)?;
                Ok(if is_known || is_here {
                    Ok(())
                } else {
                    Err(failed())
                })
            },
            move |_, (), _| sent(),
        );
    }

    /// Tells somebody's client who its user is, of which something has changed.
    fn show_themselves(&self, user: i32) {
        if let Some(id) = self.here(user)
            && let Some(guest) = self.guest(id)
        {
            self.tell(id, account::user_data(&guest.account, &self.house));
        }
    }

    pub(super) fn befriend_for(&self, by: Waiting, user: i32, other: i32) {
        let is_here = self.here(other).is_some();
        self.ask_for_site(
            by,
            (FRIENDSHIPS, Reply::done_to(is_here)),
            move |store| {
                if !is_somebody(store, user) || !is_somebody(store, other) {
                    return Ok(Err(Reply::nobody()));
                }
                store.ask_to_befriend(user, other).map(Ok)
            },
            move |hotel, asker, _| {
                if let Some(id) = hotel.here(other)
                    && let Some(asker) = asker
                {
                    let there = hotel.here(user).and_then(|id| hotel.guest(id));
                    let packet = there.map_or_else(
                        || asks(user, &asker.name, &asker.figure),
                        |guest| asks(user, &guest.account.name, &guest.account.figure),
                    );
                    hotel.tell(id, packet);
                }
                Reply::done_to(is_here)
            },
        );
    }

    pub(super) fn ignore_for(&self, by: Waiting, user: i32, other: i32) {
        let is_here = self.here(user).is_some();
        self.ask_for_site(
            by,
            (key(user), Reply::failed()),
            move |store| {
                let are_there = is_somebody(store, user) && is_somebody(store, other);
                Ok(if are_there {
                    Ok(())
                } else {
                    Err(Reply::nobody())
                })
            },
            move |hotel, (), _| {
                if !hotel.may_be_ignored(other) {
                    return Reply::refused("user cannot be ignored");
                }
                let no_longer = match hotel.guest_called(user) {
                    Some(guest) => match guest.account.chat.ignore(other) {
                        Ignored::Already => return Reply::done_to(is_here),
                        Ignored::Newly => None,
                        Ignored::InPlaceOf(first) => Some(first),
                    },
                    None => None,
                };
                if let Some(id) = hotel.here(user) {
                    hotel.prick_ears(id);
                }
                hotel
                    .desk
                    .note(key(user), "whom they ignore", move |store| {
                        store.ignore(user, other, no_longer)
                    });
                Reply::done_to(is_here)
            },
        );
    }

    pub(super) fn ban_for_site(
        &self,
        by: Waiting,
        user: i32,
        (seconds, reason, reach): (i32, String, Reach),
    ) {
        self.ask_for_site(
            by,
            (key(user), Reply::nobody()),
            move |store| Ok(store.subject(user)?.ok_or_else(Reply::nobody)),
            move |hotel, whom, now| {
                let verdict = Verdict {
                    reason,
                    seconds,
                    reach,
                    topic: NO_TOPIC,
                };
                // Whoever has no rank need not stay below anybody's.
                let (count, reach) = hotel.ban((super::OPERATOR.0, i32::MAX), whom, &verdict, now);
                let detail = format!(
                    "seconds={seconds} type={} accounts={count} reason={}",
                    reach.name(),
                    on_one_line(&verdict.reason)
                );
                hotel.note_deed("user.ban", user, &detail, now);
                Reply::done()
            },
        );
    }

    pub(super) fn pardon_for(&self, by: Waiting, user: i32, now: Moment) {
        let remark = self.texts.say("unbanned", "");
        let at = now.seconds();
        self.ask_for_site(
            by,
            (key(user), Reply::refused("no active ban")),
            move |store| {
                let Some(whom) = store.subject(user)? else {
                    return Ok(Err(Reply::nobody()));
                };
                let is_lifted = store.lift_bans(&whom.name, (0, i32::MAX), &remark, at)?;
                Ok(if is_lifted {
                    Ok(whom.name)
                } else {
                    Err(Reply::refused("no active ban"))
                })
            },
            move |hotel, name, now| {
                hotel.note_deed("user.unban", user, &format!("username={name}"), now);
                Reply::done()
            },
        );
    }

    pub(super) fn set_rank_for(&self, by: Waiting, user: i32, rank: i32, now: Moment) {
        let Some(new) = self.ranks.find(rank) else {
            return by.tell(Reply::refused("invalid rank"));
        };
        let here = self.here(user).and_then(|id| self.guest(id));
        let old = here.map(|guest| &guest.account.rank);
        let is_here = old.is_some();
        let before = old.map_or_else(|| "?".to_owned(), |old| old.id.to_string());
        let change = RankChange {
            user,
            rank,
            by: (0, ORIGIN.to_owned()),
            via: ORIGIN.to_owned(),
            term: None,
            badges: old.map(|old| (old.badge.clone(), new.badge.clone())),
            at: now.seconds(),
        };
        self.ask_for_site(
            by,
            (key(user), Reply::new(Outcome::Failed, "invalid rank")),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                store.set_rank(&change).map(Ok)
            },
            move |hotel, badge, now| {
                hotel.give_rank(user, rank, badge.as_ref(), now);
                let detail = format!("fromRankId={before} rankId={rank} via={ORIGIN}");
                let what = ("user.set_rank", Target::User(user), "");
                // This one is written down with another name, and without where it comes from.
                let deed = deed((0, ORIGIN.to_owned()), "", what, &detail, now.seconds());
                hotel
                    .desk
                    .note(key(user), "what the website has done", move |store| {
                        store.enter(&deed)
                    });
                let whom = if is_here { "online" } else { "offline" };
                Reply::new(Outcome::Done, format!("updated {whom} user"))
            },
        );
    }

    pub(super) fn respect_for(&mut self, by: Waiting, user: i32, more: Respects) {
        let is_here = self.here(user).is_some();
        if let Some(guest) = self.guest_called(user) {
            let respect = &mut guest.account.respect;
            respect.received = respect.received.saturating_add(more.received);
            respect.for_people = respect.for_people.saturating_add(more.left);
            self.show_themselves(user);
        }
        let failure = if is_here {
            Reply::done()
        } else {
            Reply::new(Outcome::Failed, "failed to give respect")
        };
        self.ask_for_site(
            by,
            (key(user), failure),
            move |store| {
                if !is_here && !is_somebody(store, user) {
                    return Ok(Err(Reply::nobody()));
                }
                let is_known = store.add_respects(user, more)?;
                Ok(if is_known || is_here {
                    Ok(())
                } else {
                    Err(Reply::nobody())
                })
            },
            move |_, (), _| Reply::done_to(is_here),
        );
    }

    pub(super) fn update_for(&mut self, by: Waiting, user: i32, to: Update) {
        let is_here = self.here(user).is_some();
        if is_here {
            self.update_guest(user, &to);
        }
        let failure = if is_here {
            Reply::done()
        } else {
            Reply::new(Outcome::Failed, "failed to update user")
        };
        self.ask_for_site(
            by,
            (key(user), failure),
            move |store| {
                let is_known = store.update_user(user, &to)?;
                Ok(if is_known || is_here {
                    Ok(())
                } else {
                    Err(Reply::nobody())
                })
            },
            |_, (), _| Reply::done(),
        );
    }

    fn update_guest(&mut self, user: i32, to: &Update) {
        let Some(guest) = self.guest_called(user) else {
            return;
        };
        let known = &mut guest.account;
        known.achievement_score = known.achievement_score.saturating_add(to.score);
        let (likes, privacy) = (&mut known.preferences, &to);
        for (switch, to) in [
            (
                &mut likes.privacy.blocks_following,
                privacy.blocks_following,
            ),
            (
                &mut likes.privacy.blocks_friend_requests,
                privacy.blocks_requests,
            ),
            (
                &mut likes.privacy.blocks_room_invites,
                privacy.blocks_invites,
            ),
            (&mut likes.old_chat, privacy.old_chat),
            (&mut likes.still_camera, privacy.still_camera),
        ] {
            *switch = to.unwrap_or(*switch);
        }
        if let Some(figure) = &to.figure {
            known.figure.clone_from(figure);
            // Whatever they are to have back after a game, it is this now.
            guest.own_figure = None;
        }
        let Some(id) = self.here(user) else { return };
        let Some(guest) = self.guest(id) else { return };
        if let Some(figure) = &to.figure {
            self.tell(id, account::looks_like(figure, guest.account.gender));
        }
        let news = Introduction {
            figure: to.figure.clone(),
            achievement_score: Some(guest.account.achievement_score),
            ..Introduction::default()
        };
        self.act(id, |visit| Command::Introduce(visit, news));
        self.tell(id, account::preferences(&guest.account));
    }
}
