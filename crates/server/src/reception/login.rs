//! Logging in and out, and coming back without a password.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use polaris_net::WebReply;
use polaris_session::ticket;
use serde::Serialize;

use super::care::Secret;
use super::records::{Admission, Bar, Barred, Holder};
use super::token::{Pass, Return};
use super::{Answered, Enquiry, Page, Reception, Trouble, random, reply, wrong, wrong_for};
use crate::navigator::trim;
use crate::store::StoreError;

/// A ban that lasts longer than this is for good.
const FOR_GOOD: i64 = 30 * 365 * 86400;
/// The most a password can be. Of a longer one bcrypt would only look at the beginning.
pub(super) const LONGEST_PASSWORD: usize = 72;
const WRONG_LOGIN: &str = "Invalid Habbo name or password.";

/// What somebody gets who is let in.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Welcomed {
    #[serde(skip_serializing_if = "Option::is_none")]
    sso_ticket: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sso_ticket_expires_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remember_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remember_expires_at: Option<i64>,
    access_token: String,
    access_token_expires_at: i64,
}

#[derive(Serialize)]
struct Banned<'a> {
    error: &'a str,
    ban: Ban<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ban<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    reason: &'a str,
    permanent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<i64>,
}

#[derive(Serialize)]
struct Closed<'a> {
    error: &'a str,
    maintenance: bool,
    code: &'a str,
}

#[derive(Serialize)]
struct Said<'a> {
    message: &'a str,
}

/// A page that is remembered, and with what.
struct Remembered {
    token: String,
    holder: Holder,
    family: String,
    until: i64,
}

/// Whether this is the password that comes to that.
pub(super) fn is_password(password: &str, hash: &Secret) -> bool {
    password.len() <= LONGEST_PASSWORD
        && !hash.0.is_empty()
        && bcrypt::verify(password, &hash.0).unwrap_or(false)
}

fn banned(bar: &Bar, now: i64) -> WebReply {
    let permanent = bar.until.saturating_sub(now) > FOR_GOOD;
    let error = if permanent {
        "Your account has been permanently banned."
    } else {
        "Your account is temporarily banned."
    };
    let ban = Ban {
        kind: &bar.kind,
        reason: &bar.reason,
        permanent,
        expires_at: (!permanent).then_some(bar.until),
    };
    reply(403, &Banned { error, ban })
}

/// A number nobody else has.
fn new_family() -> Result<String, Trouble> {
    let number = u128::from_be_bytes(random()?);
    // The fourth kind of such a number, which is a random one, and says so.
    let number = number & !(0xf000_u128 << 64) | (0x4000_u128 << 64);
    let number = number & !(0xc000_u128 << 48) | (0x8000_u128 << 48);
    let hex = format!("{number:032x}");
    let mut family = String::with_capacity(36);
    for (at, digit) in hex.chars().enumerate() {
        if matches!(at, 8 | 12 | 16 | 20) {
            family.push('-');
        }
        family.push(digit);
    }
    Ok(family)
}

impl Page<'_> {
    /// What it was let in with.
    fn pass(&self) -> &str {
        let shown = self.request.header("authorization");
        match shown.split_at_checked(7) {
            Some((kind, pass)) if kind.eq_ignore_ascii_case("bearer ") => trim(pass),
            _ => "",
        }
    }
}

impl Reception {
    pub(super) fn log_in(&self, page: &Page<'_>) -> Answered {
        let name = page.form.trimmed("username");
        let password = page.form.text("password");
        let is_remembered = page.form.flag("remember") || page.form.flag("rememberMe");
        if name.is_empty() || password.is_empty() {
            return Ok(wrong(400, "Missing credentials."));
        }
        let address = &page.address;
        if let Some(seconds) = self.limiter.account_locked(&name, address, self.now()) {
            return Ok(wrong_for(seconds, "attempts"));
        }
        if let Some(bar) = self.store.bar(Barred::Address(address), page.at)? {
            return Ok(banned(&bar, page.at));
        }

        let holder = self.store.holder_named(&name)?;
        let holder = holder.filter(|holder| is_password(&password, &holder.password));
        let Some(holder) = holder else {
            tracing::info!(address, "a name and a password do not go together");
            self.limiter.failed(address, self.now());
            self.limiter.account_failed(&name, address, self.now());
            return Ok(wrong(401, WRONG_LOGIN));
        };
        // They are who they say, whatever else is said to them.
        self.limiter.succeeded(address, Some(&name));
        if let Some(bar) = self.store.bar(Barred::User(holder.user), page.at)? {
            return Ok(banned(&bar, page.at));
        }
        if let Some(closed) = self.closed_to(holder.rank)? {
            return Ok(closed);
        }

        let mut welcomed = self.admit(page, &holder)?;
        let mut cookie = None;
        if is_remembered {
            match self.begin_family(page, &holder) {
                Ok(remembered) => {
                    let by_cookie = page.form.flag("rememberCookie");
                    cookie = self.hand_over(page, &remembered, by_cookie, &mut welcomed);
                }
                // They can come in all the same.
                Err(trouble) => {
                    tracing::error!(user = holder.user, %trouble, "somebody is not remembered");
                }
            }
        }
        self.welcome(page, &holder, welcomed, cookie)
    }

    /// A page comes back without a password. With `is_let_in` it gets a ticket.
    pub(super) fn remember(&self, page: &Page<'_>, is_let_in: bool) -> Answered {
        let sent = page.form.trimmed("rememberToken");
        let by_cookie = page.form.flag("rememberCookie") || sent.is_empty();
        let token = if sent.is_empty() {
            self.cookie(page)
        } else {
            sent
        };
        if token.is_empty() {
            return Ok(wrong(400, "Missing rememberToken."));
        }
        let key = self.remembers.key(&*self.store)?;
        if let Some(word) = key.read::<Return>(&token, page.at)
            && word.user > 0
        {
            let rank = self.store.holder(word.user)?;
            let rank = rank.map_or(i32::MIN, |holder| holder.rank);
            if let Some(closed) = self.closed_to(rank)? {
                return Ok(closed);
            }
        }

        let Some(remembered) = self.go_on(page, &token)? else {
            let mut refused = wrong(401, "Remember token invalid or expired.");
            if by_cookie {
                self.forget(page, &mut refused);
            }
            return Ok(refused);
        };
        let holder = &remembered.holder;
        if let Some(refused) = self.refuse_banned(page, holder.user, Some(&remembered.family))? {
            return Ok(refused);
        }
        let mut welcomed = if is_let_in {
            self.admit(page, holder)?
        } else {
            Welcomed::default()
        };
        let cookie = self.hand_over(page, &remembered, by_cookie, &mut welcomed);
        welcomed.expires_at = Some(remembered.until);
        welcomed.remember_expires_at = Some(remembered.until);
        self.welcome(page, holder, welcomed, cookie)
    }

    /// Somebody who came in some other way wants to ask for things too.
    pub(super) fn take_ticket(&self, page: &Page<'_>) -> Answered {
        let offered = page.form.trimmed("ssoTicket");
        let ticket = ticket::validate(&offered).ok();
        let Some(ticket) = ticket.filter(|ticket| ticket.as_str() == offered) else {
            self.limiter.failed(&page.address, self.now());
            return Ok(wrong(400, "Missing or invalid ssoTicket."));
        };
        let user = match self.store.ticket_holder(ticket.as_str())? {
            Some(user) => Some(user),
            None => self.ask(|answer| Enquiry::CameWith(ticket, answer))?,
        };
        let holder = match user {
            Some(user) => self.store.holder(user)?,
            None => None,
        };
        let Some(holder) = holder else {
            self.limiter.failed(&page.address, self.now());
            return Ok(wrong(401, "SSO ticket not recognised."));
        };
        if let Some(refused) = self.refuse_banned(page, holder.user, None)? {
            return Ok(refused);
        }
        if let Some(closed) = self.closed_to(holder.rank)? {
            return Ok(closed);
        }
        self.limiter.succeeded(&page.address, None);
        let welcomed = Welcomed {
            username: Some(holder.name.clone()),
            ..Welcomed::default()
        };
        self.welcome(page, &holder, welcomed, None)
    }

    /// Somebody who is in goes on asking for things.
    pub(super) fn renew(&self, page: &Page<'_>) -> Answered {
        let holder = match self.shows_pass(page)? {
            Some(holder) if self.ask(|answer| Enquiry::IsIn(holder.user, answer))? => holder,
            _ => {
                self.limiter.failed(&page.address, self.now());
                return Ok(wrong(401, "Access token cannot be renewed."));
            }
        };
        if let Some(refused) = self.refuse_banned(page, holder.user, None)? {
            return Ok(refused);
        }
        self.welcome(page, &holder, Welcomed::default(), None)
    }

    pub(super) fn log_out(&self, page: &Page<'_>) -> WebReply {
        let kept = self.cookie(page);
        if let Err(trouble) = self.see_out(page, &kept) {
            // As far as the page goes they are out, and there is nothing it could do about it.
            tracing::error!(%trouble, "somebody could not be logged out");
        }
        let said = Said {
            message: "Logged out.",
        };
        let mut done = reply(200, &said);
        if !kept.is_empty() {
            self.forget(page, &mut done);
        }
        done
    }

    fn see_out(&self, page: &Page<'_>, kept: &str) -> Result<(), Trouble> {
        let sent = page.form.trimmed("rememberToken");
        let token = if sent.is_empty() { kept } else { &sent };
        let remembered = self.end_token(page, token)?;
        if kept != token {
            // One of another login on the same browser.
            self.end_token(page, kept)?;
        }
        let ticket = page.form.text("ssoTicket");
        let by_ticket = if ticket.is_empty() {
            None
        } else {
            self.store.ticket_holder(&ticket)?
        };
        let user = match by_ticket {
            Some(user) => Some(user),
            None => self
                .shows_pass(page)?
                .map(|holder| holder.user)
                .or(remembered),
        };
        if let Some(user) = user {
            self.store.leave(user)?;
            self.store.call_in(user)?;
            self.tell(Enquiry::LoggedOut(user))?;
        }
        Ok(())
    }

    /// Whoever's pass a page shows, if it is good.
    pub(super) fn shows_pass(&self, page: &Page<'_>) -> Result<Option<Holder>, Trouble> {
        let key = self.admits.key(&*self.store)?;
        let Some(pass) = key.read::<Pass>(page.pass(), page.at) else {
            return Ok(None);
        };
        let holder = self.store.holder(pass.user)?;
        Ok(holder.filter(|holder| {
            holder.version == pass.version
                && key.credential(holder.user, &holder.password.0) == pass.credential
        }))
    }

    /// Lets somebody have a ticket.
    fn admit(&self, page: &Page<'_>, holder: &Holder) -> Result<Welcomed, Trouble> {
        let ticket = format!("nitro-{}", URL_SAFE_NO_PAD.encode(random::<32>()?));
        let until = page.at.saturating_add(self.care.ticket_lasts);
        self.store.admit(&Admission {
            user: holder.user,
            ticket: Secret(ticket.clone()),
            until,
            address: page.address.clone(),
        })?;
        Ok(Welcomed {
            sso_ticket: Some(ticket),
            sso_ticket_expires_at: Some(until),
            username: Some(holder.name.clone()),
            ..Welcomed::default()
        })
    }

    /// Something for somebody to ask for things with, and until when it is good.
    pub(super) fn let_ask(
        &self,
        page: &Page<'_>,
        holder: &Holder,
    ) -> Result<(String, i64), StoreError> {
        let key = self.admits.key(&*self.store)?;
        let until = page.at.saturating_add(self.care.admits_for);
        let who = (holder.user, key.credential(holder.user, &holder.password.0));
        let pass = Pass::new(who, holder.version, (page.at, until));
        Ok((key.write(&pass), until))
    }

    /// Gives somebody all they are to have.
    fn welcome(
        &self,
        page: &Page<'_>,
        holder: &Holder,
        mut welcomed: Welcomed,
        cookie: Option<String>,
    ) -> Answered {
        (welcomed.access_token, welcomed.access_token_expires_at) = self.let_ask(page, holder)?;
        let mut done = reply(200, &welcomed);
        done.headers
            .extend(cookie.map(|cookie| ("Set-Cookie", cookie)));
        Ok(done)
    }

    /// What a page is told while the hotel is closed to somebody of this rank.
    fn closed_to(&self, rank: i32) -> Result<Option<WebReply>, Trouble> {
        let maintenance = self.ask(Enquiry::Maintenance)?;
        Ok((!maintenance.lets_in(rank)).then(|| {
            let closed = Closed {
                error: &maintenance.message,
                maintenance: true,
                code: "maintenance",
            };
            reply(503, &closed)
        }))
    }

    /// Turns somebody away who is banned, and takes what they could come back with.
    fn refuse_banned(
        &self,
        page: &Page<'_>,
        user: i32,
        family: Option<&str>,
    ) -> Result<Option<WebReply>, StoreError> {
        let bar = match self.store.bar(Barred::User(user), page.at)? {
            Some(bar) => Some(bar),
            None => self.store.bar(Barred::Address(&page.address), page.at)?,
        };
        let Some(bar) = bar else {
            return Ok(None);
        };
        if let Some(family) = family {
            self.store.end_family(family)?;
        }
        self.store.call_in(user)?;
        Ok(Some(banned(&bar, page.at)))
    }

    fn begin_family(&self, page: &Page<'_>, holder: &Holder) -> Result<Remembered, Trouble> {
        let family = new_family()?;
        let until = page.at.saturating_add(self.care.remembers_for);
        let lasts = (page.at, until);
        self.store
            .begin_family(&family, holder.user, &page.address, lasts)?;
        self.remembered(page, holder.clone(), family, 1, until)
    }

    /// Goes on from one token to the next, if it is the last there was. One from before that has been
    /// used already, so somebody else has had it: then none of them is good any more.
    fn go_on(&self, page: &Page<'_>, token: &str) -> Result<Option<Remembered>, Trouble> {
        let key = self.remembers.key(&*self.store)?;
        let Some(word) = key.read::<Return>(token, page.at) else {
            return Ok(None);
        };
        let holder = self
            .store
            .holder(word.user)?
            .filter(|holder| key.credential(holder.user, &holder.password.0) == word.credential);
        let Some(holder) = holder else {
            self.store.end_family(&word.family)?;
            return Ok(None);
        };
        let family = self.store.family(&word.family, holder.user)?;
        let Some(family) = family.filter(|family| !family.is_over && family.until > page.at) else {
            return Ok(None);
        };
        if word.version != family.version {
            if word.version < family.version {
                tracing::warn!(
                    user = holder.user,
                    "a token to come back with was used twice"
                );
                self.store.end_family(&word.family)?;
            }
            return Ok(None);
        }
        let until = page.at.saturating_add(self.care.remembers_for);
        let is_next =
            self.store
                .extend_family(&word.family, family.version, &page.address, until)?;
        if !is_next {
            return Ok(None);
        }
        let version = family.version.saturating_add(1);
        self.remembered(page, holder, word.family, version, until)
            .map(Some)
    }

    fn remembered(
        &self,
        page: &Page<'_>,
        holder: Holder,
        family: String,
        version: i32,
        until: i64,
    ) -> Result<Remembered, Trouble> {
        let key = self.remembers.key(&*self.store)?;
        let who = (holder.user, key.credential(holder.user, &holder.password.0));
        let word = Return::new(who, (family.clone(), version), (page.at, until));
        Ok(Remembered {
            token: key.write(&word),
            holder,
            family,
            until,
        })
    }

    /// Ends what a token belongs to, if it is the last there was. Says whose it is.
    fn end_token(&self, page: &Page<'_>, token: &str) -> Result<Option<i32>, Trouble> {
        let key = self.remembers.key(&*self.store)?;
        let Some(word) = key.read::<Return>(token, page.at) else {
            return Ok(None);
        };
        let is_theirs = self.store.holder(word.user)?.is_some_and(|holder| {
            key.credential(holder.user, &holder.password.0) == word.credential
        });
        let is_last = is_theirs
            && self
                .store
                .family(&word.family, word.user)?
                .is_some_and(|family| {
                    !family.is_over && family.until > page.at && family.version == word.version
                });
        if is_last {
            self.store.end_family(&word.family)?;
        }
        Ok(is_last.then_some(word.user))
    }

    /// Puts a token where the page wants it: in what it is told, or in a cookie it never sees.
    fn hand_over(
        &self,
        page: &Page<'_>,
        remembered: &Remembered,
        by_cookie: bool,
        welcomed: &mut Welcomed,
    ) -> Option<String> {
        let Remembered { token, until, .. } = remembered;
        if by_cookie {
            welcomed.remember_expires_at = Some(*until);
            return Some(self.care.cookie.keep(token, *until, page.at));
        }
        welcomed.remember_token = Some(token.clone());
        None
    }

    fn cookie(&self, page: &Page<'_>) -> String {
        let sent = page.request.header("cookie");
        self.care.cookie.find(sent).to_owned()
    }

    /// Has a page forget who it was.
    fn forget(&self, page: &Page<'_>, reply: &mut WebReply) {
        let forgotten = self.care.cookie.keep("", page.at, page.at);
        reply.headers.push(("Set-Cookie", forgotten));
    }
}

#[cfg(test)]
mod tests {
    use super::super::care::Secret;
    use super::{is_password, new_family};

    #[test]
    fn a_password_is_only_the_whole_password() {
        // Made by the emulator's own `PasswordHasher`, of 72 letters.
        let hash = "$2a$04$1240GsyUTPSqWB.Q/EROserzrJUn3DkLGYrJB6xhycK/x5tzmmUoS";
        let letters = "a".repeat(80);
        let is = |length, hash: &str| {
            let password = letters.get(..length).unwrap_or_default();
            is_password(password, &Secret(hash.to_owned()))
        };
        assert!(is(72, hash));
        assert!(is(72, &hash.replace("$2a$", "$2y$")));
        assert!(!is(71, hash) && !is(80, hash));
        assert!(!is(1, "a") && !is(0, ""));
    }

    #[test]
    fn every_family_has_a_number_of_its_own() {
        let [one, other] = [new_family(), new_family()].map(Result::unwrap_or_default);
        assert_ne!(one, other);
        let parts: Vec<usize> = one.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12]);
        assert_eq!(one.as_bytes().get(14), Some(&b'4'), "{one}");
        assert!(matches!(
            one.as_bytes().get(19),
            Some(b'8' | b'9' | b'a' | b'b')
        ));
    }
}
