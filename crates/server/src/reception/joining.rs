//! Making a new account.

use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;

use super::care::Secret;
use super::form::{is_look, is_mail, is_name, length};
use super::login::LONGEST_PASSWORD;
use super::records::{Newcomer, Objection, Trait};
use super::reset::{TOO_LONG, TOO_SHORT};
use super::{Answered, Enquiry, Page, Reception, Trouble, reply, wrong, wrong_for};

/// How much work it is to find out whether a password is the right one.
const COST: u32 = 12;
/// The shortest a password may be.
pub(super) const SHORTEST_PASSWORD: usize = 8;
/// The longest an address for mail may be.
pub(super) const LONGEST_MAIL: usize = 254;
/// How many new accounts can be made at once, as far as they have nothing to do with each other.
const QUEUES: usize = 64;

const NO_NAME: &str = "Username must be 3-32 chars (letters, numbers, . _ -).";
pub(super) const NO_MAIL: &str = "Invalid email address.";

/// How long it is remembered what is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownCare {
    /// Whether it is.
    pub is_on: bool,
    /// For how many seconds.
    pub seconds: u32,
    /// How many of them.
    pub most: usize,
}

type Names = HashMap<(Trait, String), (bool, Duration)>;

/// Which names are taken, as far as anybody has asked just now.
#[derive(Debug)]
pub(super) struct Known {
    care: KnownCare,
    names: Mutex<Names>,
}

impl Known {
    pub(super) fn new(care: KnownCare) -> Self {
        Self {
            care,
            names: Mutex::default(),
        }
    }

    fn names(&self) -> MutexGuard<'_, Names> {
        self.names.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_taken(&self, what: Trait, value: &str, now: Duration) -> Option<bool> {
        let names = self.names();
        let (is_taken, until) = names.get(&(what, value.to_lowercase()))?;
        (*until >= now).then_some(*is_taken)
    }

    fn keep(&self, what: Trait, value: &str, is_taken: bool, now: Duration) {
        if !self.care.is_on || self.care.most == 0 {
            return;
        }
        let mut names = self.names();
        if names.len() >= self.care.most {
            names.retain(|_, (_, until)| *until >= now);
            while names.len() >= self.care.most
                && let Some(one) = names.keys().next().cloned()
            {
                names.remove(&one);
            }
        }
        let until = now.saturating_add(Duration::from_secs(self.care.seconds.into()));
        names.insert((what, value.to_lowercase()), (is_taken, until));
    }

    pub(super) fn forget(&self, what: Trait, value: &str) {
        self.names().remove(&(what, value.to_lowercase()));
    }
}

/// Has those wait for each other who could both be the last from an address, or the first with a mail.
#[derive(Debug)]
pub(super) struct Queues {
    addresses: Vec<Mutex<()>>,
    mails: Vec<Mutex<()>>,
}

impl Default for Queues {
    fn default() -> Self {
        let queues = || {
            std::iter::repeat_with(Mutex::default)
                .take(QUEUES)
                .collect()
        };
        Self {
            addresses: queues(),
            mails: queues(),
        }
    }
}

impl Queues {
    pub(super) fn with_mail(&self, mail: &str) -> Option<MutexGuard<'_, ()>> {
        wait_in(&self.mails, &mail.to_lowercase())
    }
}

fn wait_in<'a>(queues: &'a [Mutex<()>], value: &str) -> Option<MutexGuard<'a, ()>> {
    let number = BuildHasherDefault::<DefaultHasher>::default().hash_one(value);
    let number = number.checked_rem(u64::try_from(queues.len()).ok()?)?;
    let queue = queues.get(usize::try_from(number).ok()?)?;
    Some(queue.lock().unwrap_or_else(PoisonError::into_inner))
}

#[derive(Serialize)]
struct Available<'a> {
    available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a str>,
}

#[derive(Serialize)]
struct Said {
    message: String,
}

impl Reception {
    pub(super) fn check_mail(&self, page: &Page<'_>) -> Answered {
        let mail = page.form.trimmed("email");
        self.check(page, Trait::Mail, &mail)
    }

    pub(super) fn check_name(&self, page: &Page<'_>) -> Answered {
        let name = page.form.trimmed("username");
        self.check(page, Trait::Name, &name)
    }

    fn check(&self, page: &Page<'_>, what: Trait, value: &str) -> Answered {
        let now = self.now();
        if let Err(seconds) = self.limiter.probe(&page.address, now) {
            return Ok(wrong_for(seconds, "requests"));
        }
        let (is_right, not_right, taken) = match what {
            Trait::Name => (is_name(value), NO_NAME, "This Habbo name is already taken."),
            Trait::Mail => (
                is_mail(value) && length(value) <= LONGEST_MAIL,
                NO_MAIL,
                "This email is already in use.",
            ),
        };
        if !is_right {
            return Ok(wrong(400, not_right));
        }
        let known = self.known.is_taken(what, value, now);
        let is_taken = if let Some(is_taken) = known {
            is_taken
        } else {
            let is_taken = self.store.is_taken(what, value)?;
            self.known.keep(what, value, is_taken, now);
            is_taken
        };
        let available = Available {
            available: !is_taken,
            error: is_taken.then_some(taken),
        };
        Ok(reply(200, &available))
    }

    pub(super) fn register(&self, page: &Page<'_>) -> Answered {
        let welcome = &self.care.welcome;
        if !welcome.is_open {
            return Ok(wrong(403, "Registration is closed."));
        }
        let form = &page.form;
        let password = form.text("password");
        let look = form.trimmed("figure");
        let gender = form.trimmed("gender").to_uppercase();
        let mut newcomer = Newcomer {
            name: form.trimmed("username"),
            mail: form.trimmed("email"),
            password: Secret::default(),
            look: if is_look(&look) {
                look
            } else {
                welcome.look.clone()
            },
            gender: if gender == "F" { "F" } else { "M" }.to_owned(),
            address: page.address.clone(),
            template: form.number("templateId"),
            at: page.at,
        };
        if !is_name(&newcomer.name) {
            return Ok(wrong(400, NO_NAME));
        }
        if !is_mail(&newcomer.mail) || length(&newcomer.mail) > LONGEST_MAIL {
            return Ok(wrong(400, NO_MAIL));
        }
        if length(&password) < SHORTEST_PASSWORD {
            return Ok(wrong(400, TOO_SHORT));
        }
        if password.len() > LONGEST_PASSWORD {
            return Ok(wrong(400, TOO_LONG));
        }

        // Always in this order, so that no two wait for each other.
        let from_here = wait_in(&self.queues.addresses, &page.address);
        let with_this = self.queues.with_mail(&newcomer.mail);
        let most = welcome.per_address;
        let joined = i64::from(self.limiter.joined_from(&page.address, self.now()));
        let is_full = most > 0 && joined >= most;
        if let Some(objection) = self.store.objection(&newcomer, most, is_full)? {
            return Ok(match objection {
                Objection::Forbidden => wrong(409, "That username is not allowed."),
                Objection::TooMany => {
                    let error =
                        format!("This IP has reached the maximum of {most} registered accounts.");
                    wrong(429, &error)
                }
                Objection::Taken { name, mail } => wrong(
                    409,
                    match (name, mail) {
                        (true, true) => "That Habbo name and email are already in use.",
                        (true, false) => "That Habbo name is already in use.",
                        _ => "That email address is already in use.",
                    },
                ),
            });
        }
        if newcomer.look != welcome.look {
            // What is sold or for the club nobody has from the start.
            let look = newcomer.look.clone();
            let fancy = self.ask(|answer| Enquiry::Fancies(look, answer))?;
            if !fancy.is_granted() {
                newcomer.look.clone_from(&welcome.look);
            }
        }
        newcomer.password = hash(&password)?;
        let user = self.store.join(&newcomer, welcome)?;
        self.limiter.joined(&page.address, self.now());
        drop((from_here, with_this));

        tracing::info!(user, "somebody has made an account");
        self.known.forget(Trait::Mail, &newcomer.mail);
        self.known.forget(Trait::Name, &newcomer.name);
        let message = format!(
            "Welcome aboard, {}! Your account is ready \u{2014} log in below with the password you just \
             chose.",
            newcomer.name
        );
        Ok(reply(200, &Said { message }))
    }
}

pub(super) fn hash(password: &str) -> Result<Secret, Trouble> {
    if password.len() > LONGEST_PASSWORD {
        return Err(Trouble::Password);
    }
    let hash = bcrypt::hash_with_result(password, COST).map_err(|_| Trouble::Password)?;
    Ok(Secret(hash.format_for_version(bcrypt::Version::TwoA)))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Known, KnownCare};
    use crate::reception::records::Trait;

    #[test]
    fn what_is_taken_is_known_for_a_while() {
        let known = Known::new(KnownCare {
            is_on: true,
            seconds: 60,
            most: 2,
        });
        let at = Duration::from_secs;
        known.keep(Trait::Name, "Ada", true, at(0));
        assert_eq!(known.is_taken(Trait::Name, "ADA", at(60)), Some(true));
        assert_eq!(known.is_taken(Trait::Mail, "ada", at(60)), None);
        assert_eq!(known.is_taken(Trait::Name, "ada", at(61)), None);
        known.keep(Trait::Name, "Bo", false, at(1));
        known.keep(Trait::Name, "Cy", false, at(1));
        assert_eq!(known.names().len(), 2, "there is room for no more");
        known.forget(Trait::Name, "cy");
        assert_eq!(known.is_taken(Trait::Name, "Cy", at(1)), None);
    }
}
