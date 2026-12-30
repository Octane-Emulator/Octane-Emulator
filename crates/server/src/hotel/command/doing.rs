//! What people in a room are made to do, by themselves or by others.

use octane_game::room::profile::Gender;
use octane_game::{Away, Command, Force, Order, Pace, Shove, Voice};
use octane_net::ConnectionId;

use super::{Hotel, Moment, Outcome, Typist, number};
use crate::chat::Entry;
use crate::command::Typed;

/// The effect of walking backwards.
const MOONWALK: i32 = 136;
/// What is not a dance and goes by the same command: a gesture with both hands.
const SIX_SEVEN: i32 = 67;
/// The dances there are. The first is none.
const DANCES: std::ops::RangeInclusive<i32> = 0..=4;

/// Whoever holds this may put an effect on others.
const DRESSES_OTHERS: &str = "acc_enable_others";

/// One of the two ways to make somebody say something, with what is told of it.
pub(super) struct Saying {
    voice: Voice,
    /// What the log of the room has it by.
    logged_as: &'static str,
    /// Where its texts are, between `commands.error.` or `commands.succes.` and what they are for.
    name: &'static str,
    answer: &'static str,
}

pub(super) const SAY: Saying = Saying {
    voice: Voice::Talk,
    logged_as: "say",
    name: "cmd_say",
    answer: "%user% said %message%",
};

pub(super) const SHOUT: Saying = Saying {
    voice: Voice::Shout,
    logged_as: "shout",
    name: "cmd_shout",
    answer: "%user% shouted %message%",
};

impl Hotel {
    /// Has somebody fall asleep. What they type wakes them first, but a box may have somebody do this who is asleep, and
    /// then it wakes them.
    pub(super) fn go_away(&self, by: &Typist) {
        let gone = self.texts.say(
            "commands.generic.cmd_afk.away",
            "You are now away. When you send a message you will automaticly will be back.",
        );
        let back = self
            .texts
            .say("commands.generic.cmd_afk.back", "Welcome back!");
        self.order(by, Order::GoAway(Box::new(Away { gone, back })));
    }

    pub(super) fn dance(&self, by: &Typist, typed: &Typed) {
        let Some(dance) = typed.only_argument() else {
            self.answer(
                by,
                "commands.error.cmd_dance.usage",
                "Please specify a dance from 0 to 4!",
            );
            return;
        };
        match number(Some(dance)) {
            None => self.answer(
                by,
                "commands.error.cmd_dance.invalid_dance",
                "Please use a valid number!",
            ),
            Some(SIX_SEVEN) => self.order(by, Order::Act(SIX_SEVEN)),
            Some(dance) if DANCES.contains(&dance) => {
                self.order(by, Order::Dance(dance));
                let what = match dance {
                    0 => "stop".to_owned(),
                    dance => format!("dance {dance}"),
                };
                self.notify(by.id, format!("You are now doing {what}!"));
            }
            Some(_) => self.answer(
                by,
                "commands.error.cmd_dance.outside_bounds",
                "Please use a number between 0 and 4",
            ),
        }
    }

    /// Puts an effect on somebody, which they keep from room to room.
    pub(super) fn put_on(&mut self, by: &Typist, typed: &Typed) {
        let Some(effect) = number(typed.argument(0)) else {
            self.answer(by, "commands.description.cmd_enable", ":enable <effect id>");
            return;
        };
        let whom = match typed.argument(1).filter(|_| typed.arguments() == 2) {
            None => by.id,
            Some(name) => {
                let Some(whom) = self.person_in(by.room, name) else {
                    self.not_here(by, name);
                    return;
                };
                let dresses_others = self
                    .guest(by.id)
                    .is_some_and(|guest| guest.account.rank.holds(DRESSES_OTHERS));
                if whom != by.id && !dresses_others {
                    self.refuse_here(by);
                    return;
                }
                whom
            }
        };
        if self.rides(whom) {
            return;
        }
        let may_wear = self
            .guest(whom)
            .is_some_and(|guest| self.ranks.may_wear(effect, guest.account.rank.id));
        if !may_wear {
            self.answer(
                by,
                "commands.error.cmd_enable.not_allowed",
                "You do not have permission to set this effect!",
            );
            return;
        }
        if let Some(guest) = self.guest_mut(whom) {
            guest.effect = effect.max(0);
        }
        self.have(whom, Order::Wear(effect.max(0)));
    }

    /// Tells them that nobody of a name is in the room.
    fn not_here(&self, by: &Typist, name: &str) {
        self.answer_about(
            by,
            "generic.user.not_found",
            "%user% not found.",
            ("%user%", name),
        );
    }

    pub(super) fn take_in_hand(&self, by: &Typist, typed: &Typed) {
        if let Some(item) = number(typed.only_argument()) {
            self.order(by, Order::Hold(item.max(0)));
        }
    }

    /// Has them walk backwards, or forwards again. It is for the club.
    pub(super) fn moonwalk(&self, by: &Typist, now: Moment) -> Outcome {
        let is_in_club = self
            .guest(by.id)
            .is_some_and(|guest| guest.account.is_in_club(now.seconds()));
        if !is_in_club {
            return Outcome::Said;
        }
        self.order(by, Order::PutOnOrOff(MOONWALK));
        Outcome::Done
    }

    /// Whether somebody is on a horse.
    fn rides(&self, id: ConnectionId) -> bool {
        let stay = self.guest(id).and_then(|guest| guest.stay());
        stay.is_some_and(|stay| stay.rides)
    }

    /// Has somebody walk fast, or as they do, as long as they are in the room.
    pub(super) fn hurry(&mut self, by: &Typist, typed: &Typed) {
        if self.rides(by.id) {
            return;
        }
        let whom = match typed.argument(0) {
            None => by.id,
            Some(name) => match self.person_in(by.room, name) {
                Some(whom) => whom,
                None => return self.not_here(by, name),
            },
        };
        let Some(stay) = self.guest_mut(whom).and_then(|guest| guest.stay_mut()) else {
            return;
        };
        stay.walks_fast = !stay.walks_fast;
        let pace = if stay.walks_fast {
            Pace::Fast
        } else {
            Pace::Walk
        };
        self.have(whom, Order::Go(pace));
    }

    /// Has them leap to where they click, or walk there.
    pub(super) fn leap(&mut self, by: &Typist) {
        if self.rides(by.id) {
            return;
        }
        let Some(stay) = self.guest_mut(by.id).and_then(|guest| guest.stay_mut()) else {
            return;
        };
        stay.spell.leaps = !stay.spell.leaps;
        let leaps = stay.spell.leaps;
        self.order(by, Order::Leap(leaps));
        if leaps {
            self.answer(
                by,
                "commands.succes.cmd_teleport.enabled",
                "Teleporting enabled!",
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_teleport.disabled",
                "Teleporting disabled!",
            );
        }
    }

    /// Has somebody stay where they are, or lets them go.
    pub(super) fn freeze(&mut self, by: &Typist, typed: &Typed) {
        let name = typed.only_argument().unwrap_or_default();
        let Some(whom) = self.person_in(by.room, name) else {
            self.answer_about(
                by,
                "commands.error.cmd_freeze.not_found",
                "User %user% could not be found.",
                ("%user%", name),
            );
            return;
        };
        if whom != by.id && !self.may_act_on(by, whom) {
            self.refuse(by);
            return;
        }
        let Some(stay) = self.guest_mut(whom).and_then(|guest| guest.stay_mut()) else {
            return;
        };
        stay.spell.is_frozen = !stay.spell.is_frozen;
        let is_frozen = stay.spell.is_frozen;
        self.have(whom, Order::StayPut(is_frozen));
        let (told, otherwise, answer, otherwise_answer) = if is_frozen {
            (
                "commands.succes.cmd_freeze.frozen",
                "You've been frozen!",
                "commands.succes.cmd_freeze.user_frozen",
                "User %user% frozen!",
            )
        } else {
            (
                "commands.succes.cmd_freeze.unfrozen",
                "You've been unfrozen!",
                "commands.succes.cmd_freeze.user_unfrozen",
                "User %user% unfrozen!",
            )
        };
        self.notify(whom, self.texts.say(told, otherwise));
        self.answer_about(by, answer, otherwise_answer, ("%user%", name));
    }

    pub(super) fn push(&self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.only_argument() else {
            return;
        };
        let Some(whom) = self.person_in(by.room, name) else {
            self.answer_about(
                by,
                "commands.error.cmd_push.not_found",
                "User %user% could not be found!",
                ("%user%", name),
            );
            return;
        };
        if whom == by.id {
            self.answer(
                by,
                "commands.error.cmd_push.push_self",
                "You cannot push yourself!",
            );
            return;
        }
        let shove = Shove {
            force: Force::Push,
            line: self.line_of(
                by.id,
                Voice::Talk,
                self.heard(
                    by,
                    name,
                    "commands.succes.cmd_push.push",
                    "* Pushes %user% away from %gender_name% *",
                ),
                now,
            ),
            out_of_reach: self.say_about(
                "commands.error.cmd_push.cant_reach",
                "User %user% is too far away!",
                ("%user%", name),
            ),
            at_the_door: self.say_about(
                "commands.error.cmd_push.invalid",
                "You cannot push %username% to there.",
                ("%username%", name),
            ),
        };
        self.shove(by, whom, shove);
    }

    /// Pulls somebody, from close by or `from_afar`.
    pub(super) fn pull(&self, by: &Typist, typed: &Typed, from_afar: bool, now: Moment) {
        let Some(name) = typed.only_argument() else {
            return;
        };
        let Some(whom) = self.person_in(by.room, name) else {
            self.answer_about(
                by,
                "commands.error.cmd_pull.not_found",
                "User %user% could not be found!",
                ("%user%", name),
            );
            return;
        };
        if whom == by.id {
            self.answer(
                by,
                "commands.error.cmd_pull.pull_self",
                "You cannot pull yourself!",
            );
            return;
        }
        let shove = Shove {
            force: if from_afar {
                Force::PullFromAfar
            } else {
                Force::Pull
            },
            line: self.line_of(
                by.id,
                Voice::Talk,
                self.heard(
                    by,
                    name,
                    "commands.succes.cmd_pull.pull",
                    "* Pulls %user% towards %gender_name% *",
                ),
                now,
            ),
            out_of_reach: self.say_about(
                "commands.error.cmd_pull.cant_reach",
                "User %user% is too far away!",
                ("%user%", name),
            ),
            at_the_door: self.say_about(
                "commands.error.cmd_pull.invalid",
                "You cannot pull %username% to there.",
                ("%username%", name),
            ),
        };
        self.shove(by, whom, shove);
    }

    /// What is heard when somebody pushes or pulls somebody of this name.
    fn heard(&self, by: &Typist, name: &str, text: &str, otherwise: &str) -> String {
        let is_female = self
            .guest(by.id)
            .is_some_and(|guest| guest.account.gender == Gender::Female);
        let them = if is_female {
            self.texts.say("gender.her", "her")
        } else {
            self.texts.say("gender.him", "him")
        };
        self.say_about(text, otherwise, ("%user%", name))
            .replace("%gender_name%", &them)
    }

    fn shove(&self, by: &Typist, whom: ConnectionId, shove: Shove) {
        if let Some((_, whom)) = self.whereabouts(whom) {
            self.tell_room(by.room, Command::Shove(by.visit, whom, Box::new(shove)));
        }
    }

    /// Has somebody say something, wherever they are. The words are judged as those of whoever has
    /// typed them, and written down with their name.
    pub(super) fn put_words_in(&self, by: &Typist, typed: &Typed, saying: &Saying, now: Moment) {
        let error = |what: &str| format!("commands.error.{}.{what}", saying.name);
        let Some(name) = typed.argument(0) else {
            self.answer(by, &error("forgot_username"), "Please provide a username!");
            return;
        };
        let Some(guest) = self.person(name).and_then(|whom| self.guest(whom)) else {
            self.answer(by, &error("user_not_found"), "User not found.");
            return;
        };
        let (user, stay) = (guest.account.id, guest.stay().copied());
        let (Some(whom), Some(stay)) = (self.person(name), stay) else {
            self.answer_about(
                by,
                &error("hotel_view"),
                "%user% is not in a room!",
                ("%user%", name),
            );
            return;
        };
        if whom != by.id && !self.may_act_on(by, whom) {
            self.refuse(by);
            return;
        }

        let text = typed.text(1);
        let quoted = self
            .guest(by.id)
            .and_then(|author| self.editor.quote(&text, &author.account));
        if let Some(quoted) = quoted {
            let line = self.line_of(whom, saying.voice, quoted, now);
            self.have(whom, Order::Recite(Box::new(line)));
        }
        self.write_down_said(Entry {
            room: stay.room,
            from: user,
            to: None,
            text: format!("{text} [:{} {}]", saying.logged_as, by.name),
            at: now.seconds(),
        });
        let answer = self
            .say_about(
                &format!("commands.succes.{}", saying.name),
                saying.answer,
                ("%user%", name),
            )
            .replace("%message%", &text);
        self.notify(by.id, answer);
    }

    /// Has everybody in the room say something.
    pub(super) fn have_all_say(&self, by: &Typist, typed: &Typed, saying: &Saying, now: Moment) {
        if typed.arguments() == 0 {
            self.answer(
                by,
                &format!("commands.error.{}_all.forgot_message", saying.name),
                "Specify a message!",
            );
            return;
        }
        for id in self.people_in(by.room) {
            // Nobody's face or name shows that they say it.
            let mut line = self.line_of(id, saying.voice, typed.text(0), now);
            line.emotion = octane_game::Emotion::None;
            self.have(id, Order::Dub(Box::new(line)));
        }
    }

    pub(super) fn have_all_dance(&self, by: &Typist, typed: &Typed) {
        let Some(dance) = typed.only_argument() else {
            self.answer(
                by,
                "commands.error.cmd_danceall.no_dance",
                "Please specify a dance from 0 to 4!",
            );
            return;
        };
        match number(Some(dance)) {
            None => self.answer(
                by,
                "commands.error.cmd_danceall.invalid_dance",
                "Please use a valid number!",
            ),
            Some(dance) if DANCES.contains(&dance) => self.order_all(by, &Order::Dance(dance)),
            Some(_) => self.answer(
                by,
                "commands.error.cmd_danceall.outside_bounds",
                "Please use a number between 0 and 4",
            ),
        }
    }

    pub(super) fn have_all_wear(&self, by: &Typist, typed: &Typed) {
        let Some(effect) = typed.argument(0) else {
            self.answer(
                by,
                "commands.error.cmd_roomeffect.no_effect",
                "No effect specified!",
            );
            return;
        };
        match number(Some(effect)) {
            None => self.answer(
                by,
                "commands.error.cmd_roomeffect.numbers_only",
                "Use numbers only!",
            ),
            Some(effect) if effect >= 0 => self.order_all(by, &Order::Wear(effect)),
            Some(_) => self.answer(
                by,
                "commands.error.cmd_roomeffect.positive",
                "Positive numbers only!",
            ),
        }
    }

    pub(super) fn have_all_hold(&self, by: &Typist, typed: &Typed) {
        let item = match typed.argument(0) {
            None => 0,
            typed => match number(typed) {
                None => {
                    return self.answer(
                        by,
                        "commands.error.cmd_roomitem.no_item",
                        "No item id specified!",
                    );
                }
                Some(item) if item < 0 => {
                    return self.answer(
                        by,
                        "commands.error.cmd_roomitem.positive",
                        "Positive numbers only!",
                    );
                }
                Some(item) => item,
            },
        };
        self.order_all(by, &Order::Hold(item));
        if item > 0 {
            self.answer_about(
                by,
                "commands.succes.cmd_roomitem.given",
                "Handitem %item% given!",
                ("%item%", &item.to_string()),
            );
        } else {
            self.answer(
                by,
                "commands.succes.cmd_roomitem.removed",
                "Handitems removed!",
            );
        }
    }
}
