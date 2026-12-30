//! Who answers which page.

use std::fmt;
use std::sync::Arc;

use octane_net::{Answers, WebReply, WebRequest};
use serde::Serialize;

/// Whoever answers some of what is asked.
pub trait Page: fmt::Debug + Send + Sync + 'static {
    /// Answers a request, if it is one of theirs. This is on a thread that may wait.
    fn answer(&self, request: &WebRequest) -> Option<WebReply>;
}

/// Asks one after another, and then whoever answers the rest.
#[derive(Debug)]
pub struct Pages {
    pages: Vec<Box<dyn Page>>,
    rest: Arc<dyn Answers>,
}

impl Pages {
    /// These, and for what is none of theirs that one.
    #[must_use]
    pub fn new(pages: Vec<Box<dyn Page>>, rest: Arc<dyn Answers>) -> Self {
        Self { pages, rest }
    }
}

impl Answers for Pages {
    fn answer(&self, request: &WebRequest) -> WebReply {
        let answered = self.pages.iter().find_map(|page| page.answer(request));
        answered.unwrap_or_else(|| self.rest.answer(request))
    }

    fn busy(&self) -> WebReply {
        self.rest.busy()
    }

    fn speaks_for_itself(&self, path: &str) -> bool {
        self.rest.speaks_for_itself(path)
    }
}

/// Where the client asks which plugins have something for it.
const PLUGINS: &str = "/api/client-plugins";

/// Says which plugins have a script for the client. There are none, as those of the emulator are written in Java.
#[derive(Debug)]
pub struct Plugins;

impl Page for Plugins {
    fn answer(&self, request: &WebRequest) -> Option<WebReply> {
        let rest = request.path.strip_prefix(PLUGINS)?;
        if !rest.is_empty() && !rest.starts_with('/') {
            return None;
        }
        let mut told = match (request.method.as_str(), rest) {
            ("GET" | "HEAD", "") => reply(200, &serde_json::json!({ "plugins": [] })),
            ("GET" | "HEAD", _) => wrong(404, "Not found."),
            _ => wrong(405, "Use GET."),
        };
        told.headers.extend([
            ("X-Content-Type-Options", "nosniff".to_owned()),
            ("Cache-Control", "no-cache".to_owned()),
        ]);
        Some(told)
    }
}

/// A page is told what is wrong.
#[derive(Serialize)]
struct Wrong<'a> {
    error: &'a str,
}

/// An answer in JSON.
pub(crate) fn reply(status: u16, what: &impl Serialize) -> WebReply {
    WebReply {
        status,
        headers: vec![("Content-Type", "application/json; charset=utf-8".to_owned())],
        body: serde_json::to_vec(what).unwrap_or_default(),
    }
}

/// An answer that something is wrong.
pub(crate) fn wrong(status: u16, error: &str) -> WebReply {
    reply(status, &Wrong { error })
}
