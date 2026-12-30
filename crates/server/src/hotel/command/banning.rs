//! Keeping people out of the hotel, and letting them in again.

use super::{Hotel, Moment, Typist, key};
use crate::command::Typed;
use crate::hotel::Message;
use crate::hotel::moderation::News;
use crate::hotel::sanctions::Verdict;
use crate::moderation::Subject;
use crate::moderation::records::Reach;
use crate::store::StoreError;

/// The shortest ban there is, in seconds.
const SHORTEST: i32 = 600;
/// What is as good as for ever, in seconds.
const TEN_YEARS: i32 = 315_569_260;

/// How a ban is spoken of that reaches others as well.
#[derive(Debug)]
pub(super) struct Far {
    reach: Reach,
    /// Whether whoever types it is told to name somebody.
    asks_for_name: bool,
    not_oneself: (&'static str, &'static str),
    done: (&'static str, &'static str),
}

/// Everybody at an address.
pub(super) static ADDRESS: Far = Far {
    reach: Reach::Address,
    asks_for_name: false,
    not_oneself: (
        "commands.error.cmd_ip_ban.ban_self",
        "You cannot IP Ban yourself!",
    ),
    done: (
        "commands.succes.cmd_ip_ban",
        "%count% accounts have been IP banned!",
    ),
};

/// Everybody on a machine.
pub(super) static MACHINE: Far = Far {
    reach: Reach::Machine,
    asks_for_name: true,
    not_oneself: (
        "commands.error.cmd_machine_ban.ban_self",
        "You cannot issue yourself a MAC Ban!",
    ),
    done: (
        "commands.succes.cmd_machine_ban",
        "%count% accounts have been MAC banned!",
    ),
};

/// Both.
pub(super) static EVERYWHERE: Far = Far {
    reach: Reach::Everything,
    asks_for_name: true,
    not_oneself: (
        "commands.error.cmd_super_ban.ban_self",
        "You cannot superban yourself!",
    ),
    done: (
        "commands.succes.cmd_super_ban",
        "%count% accounts have been Super banned!",
    ),
};

/// A ban somebody has typed, and whom it is for.
#[derive(Debug)]
pub struct Sentence {
    by: Typist,
    verdict: Verdict,
    /// How it is spoken of, unless it is for one account only.
    far: Option<&'static Far>,
    whom: Result<Option<Subject>, StoreError>,
}

impl Hotel {
    pub(super) fn ban_for(&self, by: &Typist, typed: &Typed) {
        let Some(name) = typed.argument(0) else {
            return self.answer(
                by,
                "commands.error.cmd_ban.forgot_user",
                "Please provide a username!",
            );
        };
        let Some(seconds) = typed.argument(1) else {
            return self.answer(
                by,
                "commands.error.cmd_ban.forgot_time",
                "Please provide a time in seconds!",
            );
        };
        let Ok(seconds) = seconds.parse::<i32>() else {
            return self.answer(
                by,
                "commands.error.cmd_ban.invalid_time",
                "Please use a valid number.",
            );
        };
        if seconds < SHORTEST {
            return self.answer(
                by,
                "commands.error.cmd_ban.time_to_short",
                "Ban time must be more than 600 seconds (Which equals 10 minutes.)",
            );
        }
        if name.to_lowercase() == by.name.to_lowercase() {
            return self.answer(
                by,
                "commands.error.cmd_ban.ban_self",
                "You cannot ban yourself.",
            );
        }
        let verdict = Verdict {
            reason: typed.text(2),
            seconds,
            reach: Reach::Account,
            topic: -1,
        };
        self.look_for(by, name, verdict, None);
    }

    /// Bans somebody and whoever is where they are, for as good as ever.
    pub(super) fn ban_for_good(&self, by: &Typist, typed: &Typed, far: &'static Far) {
        let Some(name) = typed.argument(0) else {
            if far.asks_for_name {
                self.nobody_to_ban(by);
            }
            return;
        };
        let verdict = Verdict {
            reason: typed.text(1),
            seconds: TEN_YEARS,
            reach: far.reach,
            topic: -1,
        };
        self.look_for(by, name, verdict, Some(far));
    }

    fn look_for(&self, by: &Typist, name: &str, verdict: Verdict, far: Option<&'static Far>) {
        let (by, name) = (by.clone(), name.to_owned());
        self.desk.ask(
            key(by.user),
            move |store| store.subject_called(&name),
            move |whom| {
                let id = by.id;
                let sentence = Sentence {
                    by,
                    verdict,
                    far,
                    whom,
                };
                Message::Moderation(id, Box::new(News::Condemned(Box::new(sentence))))
            },
        );
    }

    fn nobody_to_ban(&self, by: &Typist) {
        self.answer(
            by,
            "commands.error.cmd_ban.user_offline",
            "Target could not be found.",
        );
    }

    /// Whoever is to be banned is known.
    pub(in crate::hotel) fn condemn(&mut self, sentence: Sentence, now: Moment) {
        let Sentence {
            by,
            verdict,
            far,
            whom,
        } = sentence;
        let whom = whom.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody can say who is to be banned");
            None
        });
        let Some(whom) = whom else {
            return self.nobody_to_ban(&by);
        };
        if let Some(far) = far.filter(|_| whom.user == by.user) {
            let (text, otherwise) = far.not_oneself;
            return self.answer(&by, text, otherwise);
        }
        if whom.user == by.user || !self.ranks.may_act_on(by.rank, whom.rank) {
            return self.refuse(&by);
        }
        let name = whom.name.clone();
        let (count, _) = self.ban((by.user, by.rank), whom, &verdict, now);
        if let Some(far) = far {
            let (text, otherwise) = far.done;
            return self.answer_about(&by, text, otherwise, ("%count%", &count.to_string()));
        }
        // A ban ends with the last second that the database can write down.
        let left = i64::from(i32::MAX).saturating_sub(now.seconds());
        let lasts = i64::from(verdict.seconds).min(left);
        let text = self
            .texts
            .say(
                "commands.succes.cmd_ban.ban_issued",
                "%user% banned for %time% seconds with reason %reason%",
            )
            .replace("%user%", &name)
            .replace("%time%", &lasts.to_string())
            .replace("%reason%", &verdict.reason);
        self.notify(by.id, text);
    }

    pub(super) fn lift_ban(&self, by: &Typist, typed: &Typed, now: Moment) {
        let Some(name) = typed.argument(0) else {
            return self.answer(
                by,
                "commands.error.cmd_unban.not_specified",
                "No username specified!",
            );
        };
        // Those of the highest rank may lift each other's.
        let is_highest = self.ranks.may_act_on(by.rank, by.rank);
        let rank = by.rank.saturating_sub(i32::from(!is_highest));
        let remark = self.texts.say("unbanned", "unbanned");
        let (by, name, now) = (by.clone(), name.to_owned(), now.seconds());
        let (user, wanted) = (by.user, name.clone());
        self.desk.ask(
            key(user),
            move |store| store.lift_bans(&wanted, (user, rank), &remark, now),
            move |lifted| Message::Moderation(by.id, Box::new(News::Lifted(by, name, lifted))),
        );
    }

    /// The bans of somebody have been lifted, if there were any.
    pub(in crate::hotel) fn bans_lifted(
        &self,
        by: &Typist,
        name: &str,
        lifted: Result<bool, StoreError>,
    ) {
        let were_any = lifted.unwrap_or_else(|error| {
            tracing::error!(%error, "a ban could not be lifted");
            false
        });
        let (text, otherwise) = if were_any {
            (
                "commands.error.cmd_unban.success",
                "%user% has been unbanned.",
            )
        } else {
            (
                "commands.error.cmd_unban.not_found",
                "No bans found for %user%.",
            )
        };
        self.answer_about(by, text, otherwise, ("%user%", name));
    }
}
