//! Ordinary web requests, on the port the game is on.
//!
//! The page a client is on asks a few things before anybody is in the hotel: whether it is open, and for
//! a ticket in exchange for a name and a password. Those requests come in where the game does, and a
//! connection may carry several before it turns into a game connection, or closes.
//!
//! What is answered is for whoever runs the hotel to say, through [`Answers`]. What is here is how a
//! request is read, how many are answered at a time, and which pages may read an answer.

use crate::wire::Wire;
use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};

use crate::origin::Origins;

/// The most a request may be before its body begins.
const MAX_HEAD: usize = 16 * 1024;
/// The most headers it may have.
const MAX_HEADERS: usize = 100;
/// The most that may follow, from the reference implementation's `HttpObjectAggregator`.
const MAX_BODY: usize = 500_000;

/// What a web page asks.
#[derive(Debug, Clone)]
pub struct WebRequest {
    /// `GET`, `POST` or another.
    pub method: String,
    /// What it asks for, without what follows a `?`.
    pub path: String,
    /// All it asks for, as it was sent.
    pub target: String,
    /// What follows a `?`, or nothing.
    pub query: String,
    /// Whoever asks, as far as a proxy can be believed.
    pub address: IpAddr,
    /// Whoever is at the other end of the connection, which may be a proxy.
    pub peer: IpAddr,
    /// Whether the connection has TLS.
    pub has_tls: bool,
    /// What was sent along.
    pub body: Vec<u8>,
    headers: HeaderMap,
}

impl WebRequest {
    /// Whether there is such a header, whatever it says.
    #[must_use]
    pub fn has_header(&self, name: &str) -> bool {
        self.headers.contains_key(name)
    }

    /// A request without headers.
    #[must_use]
    pub fn new(method: &str, target: &str, address: IpAddr, body: Vec<u8>) -> Self {
        let asked = target.split('#').next().unwrap_or_default();
        let (path, query) = asked.split_once('?').unwrap_or((asked, ""));
        Self {
            method: method.to_owned(),
            path: path.to_owned(),
            query: query.to_owned(),
            target: target.to_owned(),
            address,
            peer: address,
            has_tls: false,
            body,
            headers: HeaderMap::new(),
        }
    }

    /// The same with another header, if this can be one.
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        let name = HeaderName::from_bytes(name.as_bytes());
        if let (Ok(name), Ok(value)) = (name, HeaderValue::from_str(value)) {
            self.headers.insert(name, value);
        }
        self
    }

    /// The same with something else sent along.
    #[must_use]
    pub fn with_body(&self, body: Vec<u8>) -> Self {
        Self {
            method: self.method.clone(),
            path: self.path.clone(),
            query: self.query.clone(),
            target: self.target.clone(),
            address: self.address,
            peer: self.peer,
            has_tls: self.has_tls,
            body,
            headers: self.headers.clone(),
        }
    }

    /// What a header says, or nothing when it is not there or is no text.
    #[must_use]
    pub fn header(&self, name: &str) -> &str {
        text(&self.headers, name).unwrap_or_default()
    }
}

/// What a web page is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebReply {
    /// How it went, such as 200.
    pub status: u16,
    /// Headers besides the usual ones.
    pub headers: Vec<(&'static str, String)>,
    /// What there is to say.
    pub body: Vec<u8>,
}

/// Whoever knows what to say to a web page.
pub trait Answers: fmt::Debug + Send + Sync + 'static {
    /// Answers a request. This is on a thread that may wait.
    fn answer(&self, request: &WebRequest) -> WebReply;

    /// What is said when there are too many requests to answer this one.
    fn busy(&self) -> WebReply;

    /// Whether the answers for a path say by themselves which pages may read them. What a browser asks before it asks for
    /// something there is answered as well then.
    fn speaks_for_itself(&self, _path: &str) -> bool {
        false
    }
}

/// The web side of a server.
#[derive(Debug, Clone)]
pub struct Web {
    answers: Arc<dyn Answers>,
    seats: Arc<Semaphore>,
}

impl Web {
    /// Has web requests answered, this many at a time.
    #[must_use]
    pub fn new(answers: Arc<dyn Answers>, at_a_time: usize) -> Self {
        Self {
            answers,
            seats: Arc::new(Semaphore::new(at_a_time.max(1))),
        }
    }

    /// See [`Answers::speaks_for_itself`].
    pub(crate) fn speaks_for_itself(&self, head: &Head) -> bool {
        let path = head.target.split(['?', '#']).next().unwrap_or_default();
        self.answers.speaks_for_itself(path)
    }

    /// Answers a request, unless there is no getting to it in time.
    pub(crate) async fn answer(&self, request: WebRequest, patience: Duration) -> WebReply {
        let seat = timeout(patience, Arc::clone(&self.seats).acquire_owned());
        let Ok(Ok(seat)) = seat.await else {
            return self.answers.busy();
        };
        let answers = Arc::clone(&self.answers);
        let answered = tokio::task::spawn_blocking(move || {
            let reply = answers.answer(&request);
            // Given up only now: whoever asked may be gone already.
            drop(seat);
            reply
        });
        answered.await.unwrap_or_else(|_| WebReply {
            status: 500,
            headers: Vec::new(),
            body: Vec::new(),
        })
    }
}

/// Everything of a request that comes before its body.
#[derive(Debug)]
pub(crate) struct Head {
    pub(crate) method: String,
    /// All that is asked for, with what follows a `?`.
    pub(crate) target: String,
    pub(crate) headers: HeaderMap,
    is_current: bool,
}

impl Head {
    /// Whether the connection is to become a game connection.
    pub(crate) fn asks_for_the_game(&self) -> bool {
        let is_socket = |upgrade: &str| upgrade.eq_ignore_ascii_case("websocket");
        text(&self.headers, "upgrade").is_some_and(is_socket)
            && text(&self.headers, "connection").is_some_and(|connection| {
                connection
                    .split(',')
                    .any(|part| part.trim().eq_ignore_ascii_case("upgrade"))
            })
    }

    /// Whether another request may follow on the same connection.
    pub(crate) fn may_go_on(&self) -> bool {
        self.is_current
            && !text(&self.headers, "connection")
                .is_some_and(|connection| connection.eq_ignore_ascii_case("close"))
    }

    /// How much follows, or what is wrong with it.
    fn length(&self) -> Result<usize, StatusCode> {
        if self.headers.contains_key("transfer-encoding") {
            return Err(StatusCode::LENGTH_REQUIRED);
        }
        let mut lengths = self.headers.get_all("content-length").iter();
        let Some(length) = lengths.next() else {
            return Ok(0);
        };
        let length = length.to_str().ok().filter(|text| {
            // A sign is no part of a length, and two lengths are none.
            lengths.next().is_none() && text.bytes().all(|byte| byte.is_ascii_digit())
        });
        let length = length.and_then(|text| text.parse().ok());
        match length {
            Some(length) if length <= MAX_BODY => Ok(length),
            Some(_) => Err(StatusCode::PAYLOAD_TOO_LARGE),
            None => Err(StatusCode::BAD_REQUEST),
        }
    }

    pub(crate) fn into_request(self, address: IpAddr, body: Vec<u8>) -> WebRequest {
        WebRequest {
            headers: self.headers,
            ..WebRequest::new(&self.method, &self.target, address, body)
        }
    }
}

/// A connection that is still asking, with what has come in and is not used.
#[derive(Debug)]
pub(crate) struct Line {
    pub(crate) stream: Wire,
    pub(crate) unused: Vec<u8>,
}

impl Line {
    pub(crate) const fn new(stream: Wire) -> Self {
        Self {
            stream,
            unused: Vec::new(),
        }
    }

    /// Reads up to the body of the next request. `None` when there is none, or it makes no sense.
    pub(crate) async fn head(&mut self) -> Option<Head> {
        loop {
            match parse(&self.unused)? {
                Some((length, head)) => {
                    self.unused.drain(..length);
                    return Some(head);
                }
                None if self.unused.len() > MAX_HEAD => return None,
                None => self.read().await?,
            }
        }
    }

    /// Reads what belongs to a request. When that is refused, nothing else can be read after it.
    pub(crate) async fn body(&mut self, head: &Head) -> Option<Result<Vec<u8>, StatusCode>> {
        let length = match head.length() {
            Ok(length) => length,
            Err(status) => return Some(Err(status)),
        };
        if text(&head.headers, "expect")
            .is_some_and(|what| what.eq_ignore_ascii_case("100-continue"))
        {
            let go_on = b"HTTP/1.1 100 Continue\r\n\r\n";
            self.stream.write_all(go_on).await.ok()?;
            self.stream.flush().await.ok()?;
        }
        while self.unused.len() < length {
            self.read().await?;
        }
        let rest = self.unused.split_off(length);
        Some(Ok(std::mem::replace(&mut self.unused, rest)))
    }

    async fn read(&mut self) -> Option<()> {
        let read = self.stream.read_buf(&mut self.unused).await.ok()?;
        (read > 0).then_some(())
    }

    /// Writes an answer, for the pages that may read it.
    pub(crate) async fn reply(&mut self, reply: &WebReply, manner: &Manner) -> Option<()> {
        self.stream.write_all(&manner.write(reply)).await.ok()?;
        self.stream.flush().await.ok()
    }
}

/// What an answer looks like, which is a matter of how it was asked for.
#[derive(Debug)]
pub(crate) struct Manner {
    /// Whether the length is told and nothing else.
    is_brief: bool,
    pub(crate) goes_on: bool,
    /// Whether the answer says by itself which pages may read it.
    pub(crate) is_plain: bool,
    /// The page, if it may read the answer.
    page: Option<HeaderValue>,
    /// The headers it says it is going to send.
    asked: Option<HeaderValue>,
}

impl Manner {
    pub(crate) fn of(head: &Head, origins: &Origins) -> Self {
        let page = head.headers.get("origin");
        let may_read = |page: &&HeaderValue| page.to_str().is_ok_and(|page| origins.may_read(page));
        let asked = head.headers.get("access-control-request-headers");
        Self {
            is_brief: head.method == "HEAD",
            goes_on: head.may_go_on(),
            is_plain: false,
            page: page.filter(may_read).cloned(),
            asked: asked.filter(|asked| !asked.is_empty()).cloned(),
        }
    }

    fn write(&self, reply: &WebReply) -> Vec<u8> {
        const USUAL: &[u8] =
            b"Authorization, Content-Type, X-Requested-With, X-Nitro-Key, X-Nitro-Api";
        let reason = StatusCode::from_u16(reply.status)
            .ok()
            .and_then(|status| status.canonical_reason())
            .unwrap_or_default();
        let mut out = format!("HTTP/1.1 {} {reason}\r\n", reply.status).into_bytes();
        let mut header = |name: &str, value: &[u8]| {
            // A line of its own would be another header, whatever put it there.
            if !value.iter().any(|byte| matches!(byte, b'\r' | b'\n' | 0)) {
                out.extend_from_slice(name.as_bytes());
                out.extend_from_slice(b": ");
                out.extend_from_slice(value);
                out.extend_from_slice(b"\r\n");
            }
        };
        for (name, value) in &reply.headers {
            header(name, value.as_bytes());
        }
        if reply.status != 204 {
            header("Content-Length", reply.body.len().to_string().as_bytes());
        }
        let connection: &[u8] = if self.goes_on {
            b"keep-alive"
        } else {
            b"close"
        };
        header("Connection", connection);
        if self.is_plain {
            out.extend_from_slice(b"\r\n");
            out.extend_from_slice(self.shown(reply));
            return out;
        }
        // What anybody may read says so itself.
        let is_open = |(name, _): &(&str, String)| *name == "Access-Control-Allow-Origin";
        let page = self.page.as_ref();
        if let Some(page) = page.filter(|_| !reply.headers.iter().any(is_open)) {
            header("Access-Control-Allow-Origin", page.as_bytes());
            header("Access-Control-Allow-Credentials", b"true");
        }
        header(
            "Access-Control-Allow-Methods",
            b"GET, HEAD, POST, PUT, DELETE, OPTIONS",
        );
        let asked = self.asked.as_ref().map_or(USUAL, HeaderValue::as_bytes);
        header("Access-Control-Allow-Headers", asked);
        header(
            "Vary",
            b"Origin, Access-Control-Request-Headers, Access-Control-Request-Method",
        );
        header("Access-Control-Max-Age", b"600");
        header(
            "Access-Control-Expose-Headers",
            b"X-Nitro-Sec, X-Nitro-Key-Fp, X-Nitro-Derive-Fp",
        );
        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(self.shown(reply));
        out
    }

    /// What is sent of the body.
    fn shown<'a>(&self, reply: &'a WebReply) -> &'a [u8] {
        if self.is_brief { &[] } else { &reply.body }
    }
}

/// Reads all of a request but its body, and says how long that is. `None` within when there is more to
/// come, and `None` when nothing can come of it.
#[expect(
    clippy::option_option,
    reason = "there is none yet, or there never will be"
)]
fn parse(bytes: &[u8]) -> Option<Option<(usize, Head)>> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut request = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(length) = request.parse(bytes).ok()? else {
        return Some(None);
    };
    let mut map = HeaderMap::with_capacity(request.headers.len());
    for header in request.headers.iter() {
        map.append(
            HeaderName::from_bytes(header.name.as_bytes()).ok()?,
            HeaderValue::from_bytes(header.value).ok()?,
        );
    }
    let head = Head {
        method: request.method?.to_owned(),
        target: request.path?.to_owned(),
        headers: map,
        is_current: request.version? == 1,
    };
    Some(Some((length, head)))
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}
