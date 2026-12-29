//! Who answers which page.

use std::fmt;
use std::sync::Arc;

use polaris_net::{Answers, WebReply, WebRequest};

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
}
