//! Writing to people by mail.
//!
//! A mail server may take its time, and nobody waits for it: letters go to a postman, who has a thread of
//! their own and sends one after another.

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::Builder;
use std::time::Duration;

use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Address, Message, SmtpTransport, Transport};

use super::care::Secret;
use crate::house::Settings;

/// How many letters may wait.
const MOST_WAITING: usize = 512;
/// How long a mail server may take over any one thing.
const PATIENCE: Duration = Duration::from_secs(10);

/// How a mail server is kept from being overheard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privacy {
    /// Not at all.
    None,
    /// From when the server says it can.
    WhenOffered,
    /// From the beginning.
    Always,
}

/// Where letters are brought, and who they are from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailCare {
    /// The mail server.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// Whether anybody can listen in.
    pub privacy: Privacy,
    /// Who the hotel is to it, or nothing when it does not ask.
    pub user: String,
    /// The password that goes with that.
    pub password: Secret,
    /// The address letters are from.
    pub from: String,
    /// The name they are from.
    pub from_name: String,
}

impl MailCare {
    /// Reads it from the settings.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let provider = settings.text("smtp.provider", "own").to_lowercase();
        let (host, port, privacy) = match provider.as_str() {
            "gmail" => ("smtp.gmail.com".to_owned(), 465, Privacy::Always),
            "sendgrid" => ("smtp.sendgrid.net".to_owned(), 587, Privacy::WhenOffered),
            "mailgun" => ("smtp.mailgun.org".to_owned(), 587, Privacy::WhenOffered),
            _ => (
                settings.text("smtp.host", "localhost"),
                settings.number("smtp.port", 587),
                if settings.flag("smtp.use_ssl", false) {
                    Privacy::Always
                } else if settings.flag("smtp.use_tls", true) {
                    Privacy::WhenOffered
                } else {
                    Privacy::None
                },
            ),
        };
        let user = settings.text("smtp.username", "");
        Self {
            host,
            port,
            privacy,
            password: Secret(settings.text("smtp.password", "")),
            from: settings.text("smtp.from_address", &user),
            from_name: settings.text("smtp.from_name", "Polaris Hotel"),
            user,
        }
    }
}

/// A letter to somebody.
#[derive(Debug)]
pub(super) struct Letter {
    pub(super) to: String,
    pub(super) subject: &'static str,
    pub(super) text: String,
}

/// Why a letter does not get anywhere.
#[derive(Debug, thiserror::Error)]
enum Undelivered {
    #[error("smtp.from_address does not say who letters are from")]
    Nobody,
    #[error("an address cannot be written to: {0}")]
    Address(#[from] lettre::address::AddressError),
    #[error("the letter cannot be written: {0}")]
    Letter(#[from] lettre::error::Error),
    #[error("the mail server does not take it: {0}")]
    Server(#[from] lettre::transport::smtp::Error),
    #[error("there is nothing random to be had: {0}")]
    Random(#[from] getrandom::Error),
}

/// Whoever brings letters away.
#[derive(Debug)]
pub(super) struct Postman(Option<SyncSender<Letter>>);

impl Postman {
    /// Takes one on. They leave when nobody can give them letters any more.
    pub(super) fn new(care: MailCare) -> Self {
        let (sender, letters) = sync_channel(MOST_WAITING);
        let postman = Builder::new()
            .name("postman".to_owned())
            .spawn(move || deliver(&letters, &care));
        Self(match postman {
            Ok(_) => Some(sender),
            Err(error) => {
                tracing::error!(%error, "nobody can bring letters away");
                None
            }
        })
    }

    /// Has a letter brought away, unless too many are waiting.
    pub(super) fn send(&self, letter: Letter) {
        let sent = self.0.as_ref().map(|letters| letters.try_send(letter));
        if !matches!(sent, Some(Ok(()))) {
            tracing::warn!("a letter was not sent, for there are too many or nobody takes them");
        }
    }
}

fn deliver(letters: &Receiver<Letter>, care: &MailCare) {
    for letter in letters {
        match bring(&letter, care) {
            Ok(()) => tracing::info!(subject = letter.subject, "a letter was sent"),
            Err(error) => tracing::error!(%error, "a letter was not sent"),
        }
    }
}

fn bring(letter: &Letter, care: &MailCare) -> Result<(), Undelivered> {
    if care.from.is_empty() {
        return Err(Undelivered::Nobody);
    }
    let from: Address = care.from.parse()?;
    let mut number = [0; 16];
    getrandom::fill(&mut number)?;
    let number = u128::from_be_bytes(number);
    let id = format!("<{number:032x}@{}>", from.domain());
    let message = Message::builder()
        .from(Mailbox::new(Some(care.from_name.clone()), from))
        .to(Mailbox::new(None, letter.to.parse()?))
        .subject(letter.subject)
        .message_id(Some(id))
        .header(ContentType::TEXT_PLAIN)
        .body(letter.text.clone())?;

    // Certificates are held against the name of the server, whenever there are any.
    let tls = match care.privacy {
        Privacy::None => Tls::None,
        Privacy::WhenOffered => Tls::Opportunistic(TlsParameters::new(care.host.clone())?),
        Privacy::Always => Tls::Wrapper(TlsParameters::new(care.host.clone())?),
    };
    let mut server = SmtpTransport::builder_dangerous(&care.host)
        .port(care.port)
        .tls(tls)
        .timeout(Some(PATIENCE));
    if !care.user.is_empty() {
        let credentials = Credentials::new(care.user.clone(), care.password.0.clone());
        server = server.credentials(credentials);
    }
    server.build().send(&message)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{MailCare, Privacy};
    use crate::house::Settings;

    fn care(settings: &[(&str, &str)]) -> MailCare {
        let settings = settings
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()));
        MailCare::new(&Settings::new(settings.collect::<HashMap<_, _>>()))
    }

    #[test]
    fn some_mail_servers_are_known_by_name() {
        let host = ("smtp.host", "mine");
        let known = |name| {
            let care = care(&[("smtp.provider", name), host]);
            (care.host, care.port, care.privacy)
        };
        let by_name = |host: &str, port, privacy| (host.to_owned(), port, privacy);
        assert_eq!(
            known("Gmail"),
            by_name("smtp.gmail.com", 465, Privacy::Always)
        );
        let offered = Privacy::WhenOffered;
        assert_eq!(
            known("sendgrid"),
            by_name("smtp.sendgrid.net", 587, offered)
        );
        assert_eq!(known("mailgun"), by_name("smtp.mailgun.org", 587, offered));
        assert_eq!(known("own"), by_name("mine", 587, offered));
    }

    #[test]
    fn letters_are_from_whoever_the_hotel_is_to_the_server() {
        let user = ("smtp.username", "me@hotel.com");
        assert_eq!(care(&[user]).from, "me@hotel.com");
        let from = ("smtp.from_address", "no-reply@hotel.com");
        assert_eq!(care(&[user, from]).from, "no-reply@hotel.com");
    }

    #[test]
    fn a_server_of_ones_own_is_as_private_as_it_is_set() {
        let private = |ssl, tls| care(&[("smtp.use_ssl", ssl), ("smtp.use_tls", tls)]).privacy;
        assert_eq!(private("1", "1"), Privacy::Always);
        assert_eq!(private("0", "1"), Privacy::WhenOffered);
        assert_eq!(private("0", "0"), Privacy::None);
    }
}
