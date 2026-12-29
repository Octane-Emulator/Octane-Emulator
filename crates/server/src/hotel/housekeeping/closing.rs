//! Closing the hotel for maintenance, and opening it again.

use std::time::{Duration, Instant};

use polaris_net::ConnectionId;
use polaris_protocol::{Packet, WriteError};

use super::super::moderation::WATCH;
use super::super::{Hotel, Moment};
use super::{Act, INVALID, NOT_ALLOWED, Operator, TOO_LONG};
use crate::command::{Typed, packet::closing};
use crate::housekeeping::maintenance::{
    LONGEST_MESSAGE, MOST_MINUTES, TICK, is_reminder, minutes_left,
};
use crate::housekeeping::{Target, fits, normal, on_one_line, packet};
use crate::session::packet::{Dismissal, dismissed};

/// Whoever holds this may close the hotel.
const CLOSES: &str = "cmd_maintenance";

/// The time left until the hotel closes.
#[derive(Debug)]
pub(in crate::hotel) struct Countdown {
    /// When it closes, in seconds since 1970.
    pub(super) ends_at: i64,
    /// What is said of it from then on.
    message: Option<String>,
    /// When it is next looked how much longer it is.
    pub(super) next: Instant,
}

impl Hotel {
    /// Somebody wants the hotel closed, not closed or opened again, or only to know how it is.
    pub(super) fn maintain(
        &mut self,
        by: &Operator,
        action: &str,
        message: &str,
        minutes: i32,
        now: Moment,
    ) {
        let action = normal(action);
        if action != "status" {
            let what = format!("hotel.maintenance.{action}");
            let message = normal(message);
            let done = if self.holds(by, CLOSES) {
                self.close_or_open(action, message, minutes, now)
            } else {
                Err(NOT_ALLOWED)
            };
            match done {
                Ok(()) => {
                    let detail = if action == "start" {
                        format!("minutes={minutes} message={}", on_one_line(message))
                    } else {
                        String::new()
                    };
                    self.finish_act(by, &what, &Act::new(Target::Hotel(0), detail), now);
                }
                Err(why) => self.refuse_act(by, &what, why),
            }
        }
        let Some(id) = by.window() else { return };
        let countdown = self.office.countdown.as_ref();
        let closes_at = countdown.map_or(0, |countdown| countdown.ends_at);
        let status = packet::maintenance(&self.office.maintenance, closes_at);
        self.tell(id, status);
    }

    fn close_or_open(
        &mut self,
        action: &str,
        message: &str,
        minutes: i32,
        now: Moment,
    ) -> Result<(), &'static str> {
        match action {
            "start" => {
                if !(0..=MOST_MINUTES).contains(&minutes) {
                    return Err(INVALID);
                }
                if !fits(message, LONGEST_MESSAGE) {
                    return Err(TOO_LONG);
                }
                self.start_countdown(minutes, message, now);
                Ok(())
            }
            "cancel" => match self.office.countdown.take() {
                Some(_) => Ok(()),
                None => Err("housekeeping.error.no_countdown"),
            },
            "disable" => {
                self.office.countdown = None;
                self.switch_maintenance(false, None, now);
                Ok(())
            }
            _ => Err(INVALID),
        }
    }

    fn start_countdown(&mut self, minutes: i32, message: &str, now: Moment) {
        self.office.countdown = None;
        let message = (!message.is_empty()).then(|| message.to_owned());
        if minutes <= 0 {
            return self.send_home(message.as_deref(), now);
        }
        self.office.countdown = Some(Countdown {
            ends_at: now.seconds().saturating_add(i64::from(minutes) * 60),
            message,
            next: now.instant.checked_add(TICK).unwrap_or(now.instant),
        });
        self.announce_minutes(minutes.into());
    }

    fn announce_minutes(&self, minutes: i64) {
        let minutes = u16::try_from(minutes).unwrap_or(u16::MAX);
        self.tell_each(self.everybody(), &closing(minutes));
    }

    /// Looks how much longer it is until the hotel closes, when it is time for that.
    pub(super) fn count_down(&mut self, now: Moment) {
        let Some(countdown) = &mut self.office.countdown else {
            return;
        };
        if now.instant < countdown.next {
            return;
        }
        let left = countdown.ends_at.saturating_sub(now.seconds());
        let minutes = minutes_left(countdown.ends_at, now.seconds());
        if minutes <= 0 {
            let message = countdown.message.take();
            self.office.countdown = None;
            return self.send_home(message.as_deref(), now);
        }
        let wait = Duration::from_secs(u64::try_from(left).unwrap_or(1).max(1)).min(TICK);
        countdown.next = now.instant.checked_add(wait).unwrap_or(now.instant);
        if is_reminder(minutes) {
            self.announce_minutes(minutes);
        }
    }

    fn switch_maintenance(&mut self, is_on: bool, message: Option<&str>, now: Moment) {
        let maintenance = &mut self.office.maintenance;
        let settings = maintenance.switch(is_on, message, now.seconds());
        self.desk
            .note(WATCH, "whether the hotel is closed", move |store| {
                store.keep_settings(&settings)
            });
    }

    /// Closes the hotel. Those who may be in it while it is stay, and everybody else is sent home.
    fn send_home(&mut self, message: Option<&str>, now: Moment) {
        self.switch_maintenance(true, message, now);
        for id in self.everybody() {
            let rank = self.guest(id).map_or(0, |guest| guest.account.rank.id);
            let stays = self.office.maintenance.lets_in(rank);
            self.tell(id, self.closed_notice(!stays, now));
            if stays {
                continue;
            }
            self.check_out(id, now);
            if let Some(session) = self.sessions.get_mut(&id) {
                session.send(dismissed(Dismissal::Maintenance));
                session.dismiss();
            }
        }
    }

    /// That the hotel is closed, and until when.
    pub(in crate::hotel) fn closed_notice(
        &self,
        is_sent_home: bool,
        now: Moment,
    ) -> Result<Packet, WriteError> {
        let maintenance = &self.office.maintenance;
        maintenance.closed(is_sent_home, now.seconds(), &self.house.timezone)
    }

    /// Somebody types whether nobody else is let in. Those who are in stay.
    pub(in crate::hotel) fn type_maintenance(
        &mut self,
        id: ConnectionId,
        typed: &Typed,
        now: Moment,
    ) {
        let rank = |hotel: &Self| hotel.office.maintenance.lowest_rank.to_string();
        let Some(action) = typed.argument(0) else {
            let maintenance = &self.office.maintenance;
            let state = if maintenance.is_on {
                self.texts.say("commands.generic.cmd_maintenance.on", "ON")
            } else {
                self.texts
                    .say("commands.generic.cmd_maintenance.off", "OFF")
            };
            let text = self.texts.say(
                "commands.generic.cmd_maintenance.status",
                "Maintenance mode is %state% (min rank %rank%): %message%",
            );
            let text = text
                .replace("%state%", &state)
                .replace("%rank%", &rank(self))
                .replace("%message%", &maintenance.message);
            return self.notify(id, text);
        };
        let is_on = match action.to_lowercase().as_str() {
            "on" | "enable" | "1" => true,
            "off" | "disable" | "0" => false,
            _ => {
                let usage = self.texts.say(
                    "commands.error.cmd_maintenance",
                    "Usage: :maintenance <on|off> [message]",
                );
                return self.notify(id, usage);
            }
        };
        let message = typed.text(1);
        self.switch_maintenance(is_on, is_on.then_some(&*message), now);
        let text = if is_on {
            self.texts.say(
                "commands.succes.cmd_maintenance.on",
                "Maintenance mode enabled. Only rank %rank%+ can log in now.",
            )
        } else {
            self.texts.say(
                "commands.succes.cmd_maintenance.off",
                "Maintenance mode disabled. Everyone can log in again.",
            )
        };
        self.notify(id, text.replace("%rank%", &rank(self)));
    }
}
