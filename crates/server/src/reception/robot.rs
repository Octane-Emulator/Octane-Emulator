//! Whether somebody is a robot, which is for Cloudflare's Turnstile to say.

use std::time::Duration;

use serde::Deserialize;

use super::care::Secret;

const ADDRESS: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
const PATIENCE: Duration = Duration::from_secs(8);
const PATIENCE_TO_CONNECT: Duration = Duration::from_secs(5);

/// What there is to know of Turnstile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turnstile {
    /// Whether it is asked at all.
    pub is_on: bool,
    /// What the page needs to ask it.
    pub key: String,
    /// What the hotel needs to ask it.
    pub secret: Secret,
    /// Where it is asked. No setting changes it.
    pub address: String,
}

impl Turnstile {
    /// This one, where it always is.
    #[must_use]
    pub fn new(is_on: bool, key: String, secret: Secret) -> Self {
        Self {
            is_on,
            key,
            secret,
            address: ADDRESS.to_owned(),
        }
    }

    /// Whether somebody at this address is let through with what Turnstile has given their page. When it
    /// cannot be asked, nobody is.
    #[must_use]
    pub fn lets_through(&self, token: &str, address: &str) -> bool {
        if !self.is_on {
            return true;
        }
        if token.is_empty() {
            return false;
        }
        if self.secret.0.is_empty() {
            tracing::warn!(
                "login.turnstile.enabled is on without a login.turnstile.secretkey, which lets nobody in"
            );
            return false;
        }
        match self.ask(token, address) {
            Ok(is_let_through) => is_let_through,
            Err(error) => {
                tracing::error!(%error, "Turnstile could not be asked who is a robot");
                false
            }
        }
    }

    fn ask(&self, token: &str, address: &str) -> Result<bool, ureq::Error> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_connect(Some(PATIENCE_TO_CONNECT))
            .timeout_global(Some(PATIENCE))
            .build()
            .into();
        let form = [
            ("secret", self.secret.0.as_str()),
            ("response", token),
            ("remoteip", address),
        ];
        let mut said = agent.post(&self.address).send_form(form)?;
        Ok(is_success(&said.body_mut().read_to_string()?))
    }
}

#[derive(Deserialize)]
struct Verdict {
    #[serde(default)]
    success: bool,
}

fn is_success(said: &str) -> bool {
    serde_json::from_str::<Verdict>(said).is_ok_and(|verdict| verdict.success)
}

#[cfg(test)]
mod tests {
    use super::is_success;

    #[test]
    fn only_a_plain_yes_is_one() {
        assert!(is_success(r#"{"success":true,"hostname":"x"}"#));
        for said in [r#"{"success":false,"error-codes":["x"]}"#, "{}", "", "[]"] {
            assert!(!is_success(said), "{said}");
        }
    }
}
