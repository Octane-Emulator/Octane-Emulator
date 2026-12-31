//! How order is kept: who may speak, who has to go, and who has to come.

use octane_game::{Order, Rights};
use octane_net::ConnectionId;

use super::{Hotel, Moment, Typist, key, number};
use crate::chat::packet::silenced;
use crate::command::{Typed, mute_seconds, packet};
use crate::session::packet::{Dismissal, dismissed};

/// Whoever holds one of these is not shown out of a room.
const NOT_SHOWN_OUT: [&str; 2] = ["acc_unkickable", "acc_supporttool"];

/// How long the clients of those who may speak again still wait, in seconds.
const WAIT_AFTER_MUTE: i32 = 3;

impl Hotel {
    pub(super) fn mute_for(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_mute.not_specified",
                "Please specify an user to mute.",
            );
            return;
        };
        let Some(whom) = self.person(name) else {
            self.answer_about(
                by,
                "commands.error.cmd_mute.not_found",
                "Use %user% could not be found.",
                ("%user%", name),
            );
            return;
        };
        if whom == by.id {
            self.answer(
                by,
                "commands.error.cmd_mute.self",
                "You cannot mute yourself. ",
            );
            return;
        }
        if !self.may_act_on(by, whom) {
            self.refuse(by);
            return;
        }
        let Some(seconds) = mute_seconds(typed.argument(1)) else {
            self.answer(
                by,
                "commands.error.cmd_mute.time",
                "Mute time must be atleast 1 second.",
            );
            return;
        };
        self.keep_quiet(whom, seconds, now);
        self.answer_about(
            by,
            "commands.succes.cmd_mute.muted",
            "User %user% is now muted.",
            ("%user%", name),
        );
    }

    pub(super) fn unmute(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_unmute.not_specified",
                "No user specified to unmute!",
            );
            return;
        };
        let Some(whom) = self.person(name) else {
            self.answer_about(
                by,
                "commands.error.cmd_unmute.not_found",
                "%user% is not online!",
                ("%user%", name),
            );
            return;
        };
        if !self.may_act_on(by, whom) {
            self.refuse(by);
            return;
        }
        let Some(guest) = self.guest(whom) else {
            return;
        };
        let user = guest.account.id;
        let was_muted = guest.account.chat.mute_left(now.seconds()) > 0;
        self.let_talk(whom);
        let was_muted_here = self.unmute_in_room(whom, now);
        if !was_muted && !was_muted_here {
            self.answer_about(
                by,
                "commands.error.cmd_unmute.not_muted",
                "%user% is not muted.",
                ("%user%", name),
            );
            return;
        }
        if was_muted {
            self.desk
                .note(key(user), "the end of a mute", move |store| {
                    store.mute(user, 0)
                });
            self.tell_each([whom], &silenced(WAIT_AFTER_MUTE));
        }
        self.answer_about(
            by,
            "commands.succes.cmd_unmute",
            "%user% has been unmuted!",
            ("%user%", name),
        );
    }

    /// Has nobody but those with rights speak in the room, or everybody again.
    pub(super) fn mute_room(&mut self, by: &Typist) {
        if by.rights != Rights::Owner {
            self.refuse_here(by);
            return;
        }
        let Some(is_muted) = self.open.get(&by.room).map(|open| !open.is_muted) else {
            return;
        };
        self.quieten(by.room, is_muted);
        self.office.mutes.remove(&by.room);
        if is_muted {
            self.answer(
                by,
                "commands.succes.cmd_roommute.muted",
                "The room has been muted!",
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_roommute.unmuted",
                "The room has been unmuted!",
            );
        }
    }

    pub(super) fn disconnect(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_disconnect.forgot_username",
                "Please provide a username!",
            );
            return;
        };
        let Some(whom) = self.person(name) else {
            self.answer(
                by,
                "commands.error.cmd_disconnect.user_offline",
                "User not found.",
            );
            return;
        };
        if whom == by.id {
            self.answer(
                by,
                "commands.error.cmd_disconnect.disconnect_self",
                "You cannot disconnect yourself!",
            );
            return;
        }
        if !self.may_act_on(by, whom) {
            self.answer(
                by,
                "commands.error.cmd_disconnect.higher_rank",
                "The Habbo you wanted to disconnect is more important than you are.",
            );
            return;
        }
        self.check_out(whom, now);
        if let Some(session) = self.sessions.get_mut(&whom) {
            session.send(dismissed(Dismissal::LoggedOut));
            session.dismiss();
        }
        self.answer_about(
            by,
            "commands.succes.cmd_disconnect.disconnected",
            "%user% disconnected!",
            ("%user%", name),
        );
    }

    /// Whether somebody can be shown out of the room they are in.
    fn can_be_shown_out(&self, id: ConnectionId) -> bool {
        self.guest(id).is_some_and(|guest| {
            let rank = &guest.account.rank;
            guest
                .stay()
                .is_some_and(|stay| stay.rights != Rights::Owner)
                && !NOT_SHOWN_OUT
                    .iter()
                    .any(|permission| rank.holds(permission))
        })
    }

    /// Shows everybody out of the room.
    pub(super) fn empty_room(&self, by: &Typist, typed: &Typed) {
        if typed.arguments() > 0 {
            let text = format!("{}\r\n-{}", typed.text(0), by.name);
            self.tell_each(self.people_in(by.room), &packet::alert(&text));
        }
        self.show_all_out(by.room);
    }

    /// Shows everybody out of a room, but for its owner and those who can never be.
    pub(in crate::hotel) fn show_all_out(&self, room: i32) {
        for id in self.people_in(room) {
            if self.can_be_shown_out(id) {
                self.tell_each([id], &packet::kicked());
                self.have(id, Order::GetOut);
            }
        }
    }

    /// Shows somebody out of the room, without a word.
    pub(super) fn show_out(&self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.only_argument() else {
            return;
        };
        let Some(whom) = self.person_in(by.room, name) else {
            self.answer_about(
                by,
                "commands.error.cmd_softkick_not_found",
                "%user% not found",
                ("%user%", name),
            );
            return;
        };
        if whom == by.id {
            self.answer(
                by,
                "commands.error.cmd_softkick_error_self",
                "You can not softkick yourself!",
            );
            return;
        }
        if self.can_be_shown_out(whom) {
            self.have(whom, Order::GetOut);
        }
    }

    /// Has their client go where somebody is. The door there is as shut to them as to others.
    pub(super) fn follow(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_stalk.forgot_username",
                "Specify the username of the Habbo you want to follow!",
            );
            return;
        };
        let about = ("%user%", name);
        let Some(whom) = self.person(name) else {
            self.answer_about(
                by,
                "commands.error.cmd_stalk.not_found",
                "%user% seems to be offline.",
                about,
            );
            return;
        };
        let Some((room, _)) = self.whereabouts(whom) else {
            self.answer_about(
                by,
                "commands.error.cmd_stalk.not_room",
                "%user% seems to be outside of an room.",
                about,
            );
            return;
        };
        if whom == by.id {
            self.answer_about(
                by,
                "commands.generic.cmd_stalk.self",
                "I tried something silly",
                about,
            );
        } else if room == by.room {
            self.answer_about(
                by,
                "commands.generic.cmd_stalk.same_room",
                "%user% seems to be in this room already!",
                about,
            );
        } else {
            self.describe_room(by.id, room, false, now);
        }
    }

    /// Has somebody come to the room, from wherever they are.
    pub(super) fn summon(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_summon.forgot_username",
                "Specify the username of the Habbo you want to summon!",
            );
            return;
        };
        let about = ("%user%", name);
        let Some(whom) = self.person(name) else {
            self.answer_about(
                by,
                "commands.error.cmd_summon.not_found",
                "%% is not online!",
                about,
            );
            return;
        };
        if whom == by.id {
            self.answer_about(
                by,
                "commands.generic.cmd_summon.self",
                "I tried something silly.",
                about,
            );
            return;
        }
        if !self.may_act_on(by, whom) {
            self.refuse(by);
            return;
        }
        if self
            .whereabouts(whom)
            .is_some_and(|(room, _)| room == by.room)
        {
            self.answer_about(
                by,
                "commands.generic.cmd_summon.same_room",
                "%user% is in this room already!",
                about,
            );
            return;
        }
        self.send_to(whom, by.room, now);
        self.answer_about(
            by,
            "commands.succes.cmd_summon.summoned",
            "%user% summoned!",
            about,
        );
        let told = self.say_about(
            "commands.generic.cmd_summon.been_summoned",
            "You've been summoned by %user%!",
            ("%user%", &by.name),
        );
        self.put_before(whom, &told);
    }

    /// Has everybody of a rank and above come, but for those they may not order about and those who are
    /// trading, and no more of them than there is room for.
    pub(super) fn summon_rank(&mut self, by: &Typist, typed: &Typed, now: Moment) {
        if typed.arguments() == 0 {
            return;
        }
        let Some(lowest) = number(typed.argument(0)) else {
            self.answer(by, "commands.generic.cmd_summonrank.error", "Potatohead!");
            return;
        };
        let places = self.open.get(&by.room).map_or(0, |open| {
            let left = open.record.max_users.saturating_sub(self.crowd(by.room));
            usize::try_from(left).unwrap_or(0)
        });
        let summoned: Vec<ConnectionId> = self
            .everybody()
            .into_iter()
            .filter(|&id| {
                self.may_act_on(by, id)
                    && self.whereabouts(id).is_none_or(|(room, _)| room != by.room)
                    && self.guest(id).is_some_and(|guest| {
                        let rank = &guest.account.rank;
                        rank.id >= lowest
                            && !rank.holds("acc_unkickable")
                            && !self.is_trading(guest.account.id)
                    })
            })
            .take(places)
            .collect();
        for id in summoned {
            self.send_to(id, by.room, now);
        }
    }
}
