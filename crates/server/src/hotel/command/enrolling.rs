//! Giving people time in a club, and taking it, by typing it.

use super::Typist;
use crate::club::Club;
use crate::club::payday::seconds_in;
use crate::command::Typed;
use crate::hotel::ledger::MOVABLES;
use crate::hotel::rcon::gifts::join;
use crate::hotel::{Hotel, Moment};
use crate::moderation::Subject;
use crate::store::StoreError;

/// Whose time in which club it is, as it was typed.
struct Case {
    user: i32,
    called: String,
    club: Club,
}

impl Hotel {
    /// Gives somebody time in a club, or takes it from them.
    pub(super) fn change_club_of(&self, by: &Typist, typed: &Typed) {
        let (Some(name), Some(club), Some(action)) =
            (typed.argument(0), typed.argument(1), typed.argument(2))
        else {
            return self.answer(
                by,
                "commands.error.cmd_subscription.invalid_params",
                "Invalid command format",
            );
        };
        let (called, club) = (name.to_owned(), club.to_uppercase());
        let (action, time) = (action.to_lowercase(), typed.text(3));
        self.ask_who(by, name, move |hotel, by, whom, now| {
            let Some(whom) = whom else {
                let nobody = "commands.error.cmd_subscription.user_not_found";
                return hotel.answer_about(by, nobody, "%user% was not found", ("%user%", &called));
            };
            let clubs = [Club::Habbo, Club::Builders];
            let Some(club) = clubs.into_iter().find(|known| known.name() == club) else {
                let unknown = "commands.error.cmd_subscription.type_not_found";
                let otherwise = "%subscription% is not a valid subscription type";
                return hotel.answer_about(by, unknown, otherwise, ("%subscription%", &club));
            };
            let case = Case {
                user: whom.user,
                called,
                club,
            };
            match action.as_str() {
                "add" | "+" | "a" => hotel.add_to_club(by, case, &time, now),
                "remove" | "-" | "r" => hotel.take_from_club(by, &whom, case, &time, now),
                _ => hotel.answer(
                    by,
                    "commands.error.cmd_subscription.invalid_action",
                    "Invalid action specified. Must be add, +, remove or -",
                ),
            }
        });
    }

    fn no_time(&self, by: &Typist) {
        self.answer(
            by,
            "commands.error.cmd_subscription.invalid_params_time",
            "Invalid time span, try: x minutes/days/weeks/months",
        );
    }

    /// Tells them something about a case.
    fn tell_case(&self, by: &Typist, case: &Case, time: i32, (text, otherwise): (&str, &str)) {
        let text = self.texts.say(text, otherwise);
        let text = text
            .replace("%time%", &time.to_string())
            .replace("%user%", &case.called)
            .replace("%subscription%", case.club.name());
        self.notify(by.id, text);
    }

    fn add_to_club(&self, by: &Typist, case: Case, time: &str, now: Moment) {
        let seconds = seconds_in(time);
        if seconds < 1 {
            return self.no_time(by);
        }
        let (joining, counted) = self.joining_for(case.user, (case.club, seconds), now);
        let by = by.clone();
        self.ask_then(
            MOVABLES,
            move |store| Ok((join(store, &joining, counted.as_deref())?, joining)),
            move |hotel, joined, now| {
                let (joined, joining) = match joined {
                    Ok(joined) => joined,
                    Err(error) => {
                        tracing::error!(user = case.user, %error, "somebody gets no time in a club");
                        return;
                    }
                };
                let here = hotel.here(case.user).filter(|_| case.club == Club::Habbo);
                if let Some((id, joined)) = here.zip(joined) {
                    hotel.let_in(id, &joining, joined, now);
                }
                hotel.tell_case(
                    &by,
                    &case,
                    seconds,
                    (
                        "commands.error.cmd_subscription.success_add_time",
                        "Successfully added %time% seconds to %subscription% on %user%",
                    ),
                );
            },
        );
    }

    fn take_from_club(&self, by: &Typist, whom: &Subject, case: Case, time: &str, now: Moment) {
        if whom.user != by.user && !self.ranks.may_act_on(by.rank, whom.rank) {
            return self.refuse(by);
        }
        let seconds = (!time.is_empty()).then(|| seconds_in(time));
        if seconds.is_some_and(|seconds| seconds < 1) {
            return self.no_time(by);
        }
        let (user, club, at) = (case.user, case.club, now.seconds());
        let by = by.clone();
        self.ask_then(
            MOVABLES,
            move |store| {
                store.settle_in(user)?;
                store.shorten_club(user, club, seconds, at)
            },
            move |hotel, left: Result<_, StoreError>, now| {
                let left = match left {
                    Ok(left) => left,
                    Err(error) => {
                        tracing::error!(user, %error, "somebody keeps their time in a club");
                        return;
                    }
                };
                let told = match (&left, seconds) {
                    (None, _) => (
                        "commands.error.cmd_subscription.user_not_have",
                        "%user% does not have the %subscription% subscription",
                    ),
                    (Some(_), Some(_)) => (
                        "commands.error.cmd_subscription.success_remove_time",
                        "Successfully removed %time% seconds from %subscription% on %user%",
                    ),
                    (Some(_), None) => (
                        "commands.error.cmd_subscription.success_remove_sub",
                        "Successfully removed %subscription% sub from %user%",
                    ),
                };
                if let Some(membership) = left {
                    hotel.has_less_of_club(user, club, membership, now);
                }
                hotel.tell_case(&by, &case, seconds.unwrap_or_default(), told);
            },
        );
    }
}
