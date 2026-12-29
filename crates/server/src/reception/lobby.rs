//! What anybody may see before they log in.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use polaris_net::{WebReply, WebRequest};
use serde::Serialize;

use super::records::{Story, Template};
use super::{Answered, Enquiry, Reception, reply, wrong, wrong_for};

/// How long the news stays as it is.
const FRESH_FOR: Duration = Duration::from_secs(30);
/// The most a picture with it may be.
const LARGEST_IMAGE: usize = 512 * 1024;

/// The news as it was last read, and when.
pub(super) type Paper = Mutex<Option<(Duration, WebReply)>>;

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

#[derive(Serialize)]
struct Closed {
    enabled: bool,
    message: String,
}

#[derive(Serialize)]
struct Public<'a> {
    turnstile: Turnstile<'a>,
}

#[derive(Serialize)]
struct Turnstile<'a> {
    enabled: bool,
    sitekey: &'a str,
}

#[derive(Serialize)]
struct Templates {
    templates: Vec<Template>,
}

#[derive(Serialize)]
struct News {
    news: Vec<Story>,
}

/// The hotel is there.
pub(super) fn health() -> WebReply {
    reply(200, &Health { status: "ok" })
}

/// What the hotel signs its half of a key with.
#[derive(Serialize)]
struct ServerKey {
    #[serde(rename = "publicKey")]
    public: String,
    algorithm: &'static str,
}

impl Reception {
    /// The key that whoever checks who they are talking to has to know. It is made if there is none, sealed connections
    /// or not.
    pub(super) fn show_key(&self) -> WebReply {
        match self.care.sealing.signet.key(&*self.store) {
            Some((_, public)) => reply(
                200,
                &ServerKey {
                    public,
                    algorithm: "ECDSA-P256-SHA256",
                },
            ),
            None => wrong(500, "Server error."),
        }
    }

    pub(super) fn show_maintenance(&self) -> Answered {
        let maintenance = self.ask(Enquiry::Maintenance)?;
        Ok(reply(
            200,
            &Closed {
                enabled: maintenance.is_on,
                message: maintenance.message,
            },
        ))
    }

    pub(super) fn show_settings(&self) -> WebReply {
        let turnstile = Turnstile {
            enabled: self.care.turnstile.is_on,
            sitekey: &self.care.turnstile.key,
        };
        reply(200, &Public { turnstile })
    }

    pub(super) fn show_templates(&self) -> Answered {
        let templates = self.store.templates()?;
        Ok(reply(200, &Templates { templates }))
    }

    pub(super) fn show_news(&self, request: &WebRequest) -> Answered {
        let now = self.now();
        if let Err(seconds) = self.limiter.probe(&request.address.to_string(), now) {
            return Ok(wrong_for(seconds, "requests"));
        }
        let paper = self.paper.lock().unwrap_or_else(PoisonError::into_inner);
        let last = paper.clone();
        drop(paper);
        if let Some((at, news)) = last
            && now.saturating_sub(at) <= FRESH_FOR
        {
            return Ok(news);
        }

        let mut news = self.store.news(self.care.news)?;
        for story in &mut news {
            let image = story.image.take();
            story.image = image.filter(|image| image.len() <= LARGEST_IMAGE);
        }
        let mut news = reply(200, &News { news });
        news.headers
            .push(("Cache-Control", "public, max-age=30".to_owned()));
        let mut paper = self.paper.lock().unwrap_or_else(PoisonError::into_inner);
        *paper = Some((now, news.clone()));
        Ok(news)
    }
}
