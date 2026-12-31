//! A forgotten password: a link by mail, and a new password for whoever has it.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use octane_net::WebReply;
use serde::Serialize;

use super::form::{is_mail, length};
use super::joining::{NO_MAIL, SHORTEST_PASSWORD, hash};
use super::login::LONGEST_PASSWORD;
use super::mail::Letter;
use super::records::{NewPassword, Reset};
use super::{Answered, Enquiry, Page, Reception, Trouble, random, reply, wrong, wrong_for};
use crate::store::StoreError;

/// How many seconds a link is good.
const LASTS: i64 = 60 * 60;
/// How many seconds it is at least until the next mail to the same account.
const BETWEEN_MAILS: i64 = 120;
/// The longest a password may be that somebody chooses.
pub(super) const LONGEST_CHOICE: usize = 256;
/// Where a link goes when nobody knows where the client is.
const NOWHERE: &str = "http://localhost/";
/// What the setting was before it could be left out.
const OLD_DEFAULT: &str = "http://localhost/reset-password";

pub(super) const TOO_SHORT: &str = "Password must be at least 8 characters.";
pub(super) const TOO_LONG: &str = "Password too long.";
pub(super) const NOT_FILLED_IN: &str = "All fields are required.";

#[derive(Serialize)]
struct BadLink {
    error: &'static str,
    /// Has the page forget the link and ask for another mail.
    code: &'static str,
}

#[derive(Serialize)]
struct Said {
    message: &'static str,
}

fn bad_link() -> WebReply {
    let error = "This reset link is invalid or has expired. Request a new one.";
    let code = "reset_link_invalid";
    reply(400, &BadLink { error, code })
}

/// What is wrong with a password somebody chooses, if anything.
pub(super) fn is_wrong(password: &str, again: &str) -> Option<&'static str> {
    if length(password) > LONGEST_CHOICE || password.len() > LONGEST_PASSWORD {
        Some(TOO_LONG)
    } else if password != again {
        Some("New passwords do not match.")
    } else if length(password) < SHORTEST_PASSWORD {
        Some(TOO_SHORT)
    } else {
        None
    }
}

/// The link that is mailed. Where it goes is what the setting says, or else the page that asked.
fn link(setting: &str, page: Option<&str>, token: &str) -> String {
    let base = match setting.trim() {
        OLD_DEFAULT => "",
        base => base,
    };
    if base.contains("%token%") {
        return base.replace("%token%", token);
    }
    if !base.is_empty() {
        let joint = if base.contains('?') { '&' } else { '?' };
        return format!("{base}{joint}token={token}");
    }
    match page {
        Some(page) => format!("{page}/?reset_token={token}"),
        None => format!("{NOWHERE}?reset_token={token}"),
    }
}

/// Whether this could have been in a link.
fn is_token(token: &str) -> bool {
    (16..=128).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

impl Reception {
    /// Mails somebody a link. Whether there is an account is not said, whatever comes of it.
    pub(super) fn forgot(&self, page: &Page<'_>) -> WebReply {
        if let Err(seconds) = self.limiter.probe(&page.address, self.now()) {
            return wrong_for(seconds, "requests");
        }
        let mail = page.form.trimmed("email");
        if !is_mail(&mail) {
            return wrong(400, NO_MAIL);
        }
        if let Err(trouble) = self.mail_link(page, mail) {
            tracing::error!(%trouble, "a link for a forgotten password was not mailed");
        }
        let said = Said {
            message: "Email sent! If an account matches that address you'll find a reset link in your \
                      inbox shortly (check spam if it doesn't show up within a minute).",
        };
        reply(200, &said)
    }

    fn mail_link(&self, page: &Page<'_>, mail: String) -> Result<(), Trouble> {
        let Some(holder) = self.store.holder_at(&mail)? else {
            return Ok(());
        };
        // It says until when the last link is good, which says when that was mailed.
        let last = self.store.last_reset(holder.user)?;
        let is_recent = |until: i64| {
            let mailed = until.saturating_sub(LASTS);
            page.at.saturating_sub(mailed) < BETWEEN_MAILS
        };
        if last.is_some_and(is_recent) {
            return Ok(());
        }
        let token = URL_SAFE_NO_PAD.encode(random::<32>()?);
        let until = page.at.saturating_add(LASTS);
        self.store
            .keep_reset(holder.user, &token, until, &page.address)?;

        let from = self.origins.may_be_linked(page.request.header("origin"));
        let link = link(&self.care.reset_link, from, &token);
        if link.starts_with(NOWHERE) {
            tracing::warn!(
                "a link for a forgotten password goes to localhost: set password.reset.url, for example \
                 to https://your-hotel/?reset_token=%token%"
            );
        }
        let text = format!(
            "Hi {},\n\n\
             Someone (hopefully you) requested a password reset for your Habbo account.\n\
             Click the link below within the next hour to choose a new password:\n\n\
             {link}\n\n\
             If you didn't request this you can safely ignore this email.",
            holder.name
        );
        self.postman.send(Letter {
            to: mail,
            subject: "Reset your Habbo password",
            text,
        });
        Ok(())
    }

    /// Gives somebody a new password who has a link. It is good once.
    pub(super) fn reset(&self, page: &Page<'_>) -> Answered {
        if let Err(seconds) = self.limiter.probe(&page.address, self.now()) {
            return Ok(wrong_for(seconds, "requests"));
        }
        let token = page.form.trimmed("token");
        let password = page.form.text("newPassword");
        let again = page.form.text("confirmPassword");
        if !is_token(&token) {
            return Ok(bad_link());
        }
        if password.is_empty() || again.is_empty() {
            return Ok(wrong(400, NOT_FILLED_IN));
        }
        if let Some(error) = is_wrong(&password, &again) {
            return Ok(wrong(400, error));
        }
        let Some(user) = self.whose_reset(&token, page.at)? else {
            self.limiter.failed(&page.address, self.now());
            return Ok(bad_link());
        };
        let new = NewPassword {
            user,
            password: hash(&password)?,
            reset: Some(token),
        };
        if !self.store.renew_password(&new)? {
            // Somebody else was sooner with the same link.
            return Ok(bad_link());
        }
        tracing::info!(user, "somebody has a new password for one they forgot");
        // Whoever had the old one may be in.
        self.tell(Enquiry::LoggedOut(user))?;
        let said = Said {
            message: "Your password has been changed. You can now log in with it.",
        };
        Ok(reply(200, &said))
    }

    fn whose_reset(&self, token: &str, now: i64) -> Result<Option<i32>, StoreError> {
        let reset = self.store.reset(token)?;
        Ok(reset
            .filter(|Reset { until, .. }| *until > now)
            .map(|reset| reset.user))
    }
}

#[cfg(test)]
mod tests {
    use super::{is_token, link};

    #[test]
    fn a_link_goes_where_the_client_is() {
        let page = Some("https://hotel.com");
        for (setting, page, is) in [
            (
                "https://h/?reset_token=%token%",
                page,
                "https://h/?reset_token=T",
            ),
            ("https://h/reset", page, "https://h/reset?token=T"),
            (" https://h/?p=reset ", page, "https://h/?p=reset&token=T"),
            ("", page, "https://hotel.com/?reset_token=T"),
            (
                "http://localhost/reset-password",
                page,
                "https://hotel.com/?reset_token=T",
            ),
            ("", None, "http://localhost/?reset_token=T"),
        ] {
            assert_eq!(link(setting, page, "T"), is);
        }
    }

    #[test]
    fn a_token_is_of_a_kind() {
        assert!(is_token("abcDEF012_-abcde"));
        assert!(!is_token("short") && !is_token("abcDEF012_-abcd ") && !is_token(""));
        assert!(!is_token(&"a".repeat(129)));
    }
}
