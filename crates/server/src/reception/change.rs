//! What somebody changes about their account: their password, their address for mail and their name.

use octane_net::WebReply;
use serde::Serialize;

use super::form::{is_mail, is_name, length};
use super::joining::{LONGEST_MAIL, NO_MAIL, hash};
use super::login::is_password;
use super::records::{Holder, NewPassword, Renaming, Trait};
use super::reset::{LONGEST_CHOICE, NOT_FILLED_IN, is_wrong};
use super::{Answered, Enquiry, Page, Reception, Trouble, reply, wrong};

const LONGEST_NAME: usize = 25;
const DAY: i64 = 86400;
const HOUR: i64 = 3600;
const TOO_LONG: &str = "Field too long.";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    message: &'static str,
    access_token: String,
    access_token_expires_at: i64,
}

#[derive(Serialize)]
struct Moved<'a> {
    message: &'static str,
    email: &'a str,
}

#[derive(Serialize)]
struct Renamed<'a> {
    message: &'static str,
    username: &'a str,
    relogin: bool,
}

/// How long somebody still has to wait.
fn wait(seconds: i64) -> String {
    let whole = |unit| seconds.checked_div(unit).unwrap_or(0);
    let several = |count: i64, unit| {
        let more = if count == 1 { "" } else { "s" };
        format!("{count} {unit}{more}")
    };
    match (whole(DAY), whole(HOUR)) {
        (days, _) if days > 0 => several(days, "day"),
        (_, hours) if hours > 0 => several(hours, "hour"),
        _ => "less than an hour".to_owned(),
    }
}

impl Reception {
    /// Whoever's page this is, or what it is told when it shows nothing good.
    fn asker(&self, page: &Page<'_>) -> Result<Result<Holder, WebReply>, Trouble> {
        Ok(self.shows_pass(page)?.ok_or_else(|| {
            self.limiter.failed(&page.address, self.now());
            wrong(401, "Not authenticated.")
        }))
    }

    /// What somebody is told who does not know the password that goes with their account. Guesses at it
    /// are counted wherever they come from: a token may have been stolen.
    fn doubt(&self, page: &Page<'_>, holder: &Holder, password: &str) -> Option<WebReply> {
        let Holder { name, .. } = holder;
        if holder.password.0.is_empty() {
            self.limiter.failed(&page.address, self.now());
            return Some(wrong(401, "Account not found."));
        }
        if self.limiter.account_locked(name, "", self.now()).is_some() {
            return Some(wrong(429, "Too many attempts. Try again later."));
        }
        if is_password(password, &holder.password) {
            return None;
        }
        self.limiter.failed(&page.address, self.now());
        self.limiter.account_failed(name, "", self.now());
        Some(wrong(401, "Current password is incorrect."))
    }

    pub(super) fn change_password(&self, page: &Page<'_>) -> Answered {
        let holder = match self.asker(page)? {
            Ok(holder) => holder,
            Err(refused) => return Ok(refused),
        };
        let current = page.form.text("currentPassword");
        let password = page.form.text("newPassword");
        let again = page.form.text("confirmPassword");
        if current.is_empty() || password.is_empty() || again.is_empty() {
            return Ok(wrong(400, NOT_FILLED_IN));
        }
        if length(&current) > LONGEST_CHOICE {
            return Ok(wrong(400, "Password too long."));
        }
        if let Some(error) = is_wrong(&password, &again) {
            return Ok(wrong(400, error));
        }
        if password == current {
            let error = "New password must be different from the current password.";
            return Ok(wrong(400, error));
        }
        if let Some(refused) = self.doubt(page, &holder, &current) {
            return Ok(refused);
        }

        let user = holder.user;
        self.store.renew_password(&NewPassword {
            user,
            password: hash(&password)?,
            reset: None,
        })?;
        self.limiter.succeeded(&page.address, None);
        tracing::info!(user, "somebody has changed their password");
        // Everything they were let in with has just been called in, and this page stays.
        let holder = self.store.holder(user)?.unwrap_or(holder);
        let (access_token, access_token_expires_at) = self.let_ask(page, &holder)?;
        let changed = Changed {
            message: "Password updated successfully.",
            access_token,
            access_token_expires_at,
        };
        Ok(reply(200, &changed))
    }

    pub(super) fn change_mail(&self, page: &Page<'_>) -> Answered {
        let holder = match self.asker(page)? {
            Ok(holder) => holder,
            Err(refused) => return Ok(refused),
        };
        let current = page.form.text("currentPassword");
        let mail = page.form.trimmed("newEmail");
        if current.is_empty() || mail.is_empty() {
            return Ok(wrong(400, NOT_FILLED_IN));
        }
        if length(&current) > LONGEST_CHOICE || length(&mail) > LONGEST_MAIL {
            return Ok(wrong(400, TOO_LONG));
        }
        if !is_mail(&mail) {
            return Ok(wrong(400, NO_MAIL));
        }
        if let Some(refused) = self.doubt(page, &holder, &current) {
            return Ok(refused);
        }
        if holder.mail.to_lowercase() == mail.to_lowercase() {
            let error = "New email must be different from the current email.";
            return Ok(wrong(400, error));
        }
        // Somebody who makes an account with it waits in the same line.
        let line = self.queues.with_mail(&mail);
        if self.store.is_of_another(Trait::Mail, &mail, holder.user)? {
            return Ok(wrong(409, "That email address is already in use."));
        }
        self.store.set_mail(holder.user, &mail)?;
        drop(line);
        self.known.forget(Trait::Mail, &holder.mail);
        self.known.forget(Trait::Mail, &mail);
        self.limiter.succeeded(&page.address, None);
        tracing::info!(user = holder.user, "somebody has changed their mail");
        let moved = Moved {
            message: "Email updated successfully.",
            email: &mail,
        };
        Ok(reply(200, &moved))
    }

    pub(super) fn change_name(&self, page: &Page<'_>) -> Answered {
        let holder = match self.asker(page)? {
            Ok(holder) => holder,
            Err(refused) => return Ok(refused),
        };
        let current = page.form.text("currentPassword");
        let name = page.form.trimmed("newUsername");
        if current.is_empty() || name.is_empty() {
            return Ok(wrong(400, NOT_FILLED_IN));
        }
        if length(&current) > LONGEST_CHOICE {
            return Ok(wrong(400, TOO_LONG));
        }
        if length(&name) > LONGEST_NAME {
            return Ok(wrong(400, "Username can be at most 25 characters."));
        }
        if !is_name(&name) {
            let error = "Username must be 3-25 characters (letters, numbers, . _ -).";
            return Ok(wrong(400, error));
        }
        if let Some(refused) = self.doubt(page, &holder, &current) {
            return Ok(refused);
        }
        if let Some(refused) = self.against_name(page, &holder, &name)? {
            return Ok(refused);
        }

        let user = holder.user;
        match self.store.rename(
            user,
            &name,
            page.at,
            self.care.between_names,
            self.care.kept_names,
        )? {
            Renaming::Done => {}
            Renaming::Taken => return Ok(wrong(409, "That username is already taken.")),
            Renaming::Full => {
                let error = "Release one of your reserved names in the hotel first.";
                return Ok(wrong(409, error));
            }
            Renaming::TooSoon => {
                let error = "Rename already in progress \u{2014} please wait.";
                return Ok(wrong(429, error));
            }
        }
        self.known.forget(Trait::Name, &holder.name);
        self.known.forget(Trait::Name, &name);
        self.tell(Enquiry::Renamed(user, name.clone()))?;
        self.limiter.succeeded(&page.address, None);
        tracing::info!(
            user,
            from = holder.name,
            to = name,
            "somebody has another name"
        );
        let renamed = Renamed {
            message: "Username updated. Please log in again with your new name.",
            username: &name,
            relogin: true,
        };
        Ok(reply(200, &renamed))
    }

    /// Why somebody cannot be called this, if they cannot.
    fn against_name(
        &self,
        page: &Page<'_>,
        holder: &Holder,
        name: &str,
    ) -> Result<Option<WebReply>, Trouble> {
        if holder.name == name {
            let error = "New username must be different from the current username.";
            return Ok(Some(wrong(400, error)));
        }
        let from = holder.renamed_at.saturating_add(self.care.between_names);
        if holder.renamed_at > 0 && page.at < from {
            let wait = wait(from.saturating_sub(page.at));
            let error = format!("You can rename again in {wait}.");
            return Ok(Some(wrong(429, &error)));
        }
        if self.store.is_forbidden(name)? {
            return Ok(Some(wrong(409, "That username is not allowed.")));
        }
        let is_taken = self.store.is_of_another(Trait::Name, name, holder.user)?;
        Ok(is_taken.then(|| wrong(409, "That username is already taken.")))
    }
}

#[cfg(test)]
mod tests {
    use super::wait;

    #[test]
    fn a_wait_is_told_in_whole_days_or_hours() {
        for (seconds, is) in [
            (3 * 86400 + 5, "3 days"),
            (86400, "1 day"),
            (86399, "23 hours"),
            (3600, "1 hour"),
            (3599, "less than an hour"),
        ] {
            assert_eq!(wait(seconds), is);
        }
    }
}
