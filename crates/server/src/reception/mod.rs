//! The reception: what a web page asks before anybody is in the hotel.
//!
//! The page a client is on shows a window to log in with. It asks here whether the hotel is open, gives a
//! name and a password, and gets a ticket to come in with. It asks for a new ticket later without them if
//! it was told to remember who it was, and it can make a new account.
//!
//! - `login` has what comes of a login, `joining` of a new account, `reset` of a forgotten password,
//!   `change` of another name or password, and `lobby` what anybody may see.
//! - [`mail`] brings letters away, and [`robot`] asks who is none.
//! - [`token`] signs what a page shows to be believed, and [`cookie`] is where it may keep that.
//! - [`limiter`] counts who guesses.
//! - `programs` is how programs get at the variables of rooms, whom [`wired::api`](crate::wired::api) sees to.
//! - [`records`] is what is asked of the database.
//!
//! Every request has a thread of its own that may wait, for the database or for the hotel. The hotel
//! itself waits for none of them: it is sent an [`Enquiry`] and answers it in its turn.

pub mod care;
mod change;
pub mod cookie;
mod form;
pub mod guard;
mod joining;
pub mod limiter;
mod lobby;
mod login;
pub mod mail;
mod programs;
pub mod records;
mod reset;
pub mod robot;
pub mod signet;
pub(crate) mod table;
pub mod token;

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use octane_game::WebCall;
use octane_net::{Answers, Origins, WebReply, WebRequest};
use octane_session::Ticket;

use crate::command::Statistics;
use crate::gauges::Figures;
use crate::hotel::Message;
use crate::housekeeping::maintenance::Maintenance;
use crate::looks::Fancy;
use crate::pages::{reply, wrong};
use crate::profile::Chooser;
use crate::purse::{Booked, Booking};
use crate::room::RoomRecord;
use crate::store::{Store, StoreError};
use crate::wired::api::{self, Api};

pub use care::ReceptionCare;
use form::Form;
use joining::{Known, Queues};
use limiter::Limiter;
use lobby::Paper;
use mail::Postman;
use programs::Passage;
use token::Seal;

/// The most a page may send.
const LONGEST_FORM: usize = 8 * 1024;
/// How long the hotel may take to answer. It is never this busy.
const PATIENCE: Duration = Duration::from_secs(5);

/// Something the reception has to hear from the hotel.
#[derive(Debug)]
pub enum Enquiry {
    /// Whether it is closed for maintenance, and what goes with that.
    Maintenance(SyncSender<Maintenance>),
    /// How the hotel is doing.
    HowItIs(SyncSender<Statistics>),
    /// Whether somebody is in.
    IsIn(i32, SyncSender<bool>),
    /// Who came in with this ticket and is still in. It is told once.
    CameWith(Ticket, SyncSender<Option<i32>>),
    /// What somebody without an account would like to look like, to find out whether they may.
    Fancies(String, SyncSender<Fancy>),
    /// Somebody has logged out, and is to be shown out if they are in.
    LoggedOut(i32),
    /// Whether somebody is in, and if they are, whether they may spend anything.
    MaySpend(i32, SyncSender<Option<bool>>),
    /// Who somebody is, as far as it matters for what they may pick for their profile, if they are in.
    Chooses(i32, SyncSender<Option<Chooser>>),
    /// Whether somebody may see how the hotel is doing, and if they may, whether they find anybody.
    Watches(i32, SyncSender<Option<bool>>),
    /// How it is doing.
    Figures(SyncSender<Box<Figures>>),
    /// Somebody has other badges, and may have paid for that.
    Decorated(i32, Option<Box<(Booking, Booked)>>),
    /// Somebody has another name, and has to come in again with it.
    Renamed(i32, String),
    /// A program wants something of a room that is open. If it is not, the call is dropped.
    Call(i32, WebCall),
    /// A program wants something of a room that is not open, and is to be.
    OpenFor(Box<RoomRecord>, WebCall),
}

/// Why a request came to nothing.
#[derive(Debug, thiserror::Error)]
enum Trouble {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the hotel did not answer")]
    Hotel,
    #[error("there is nothing random to be had")]
    Random,
    #[error("the password could not be hashed")]
    Password,
}

/// What comes of a request: an answer, or one that something is wrong.
type Answered = Result<WebReply, Trouble>;

/// Answers web pages for a hotel.
pub struct Reception {
    store: Arc<dyn Store>,
    hotel: Sender<Message>,
    care: ReceptionCare,
    /// The pages a link may go to.
    origins: Origins,
    postman: Postman,
    limiter: Arc<Limiter>,
    /// What tokens are signed with that let a page come back.
    remembers: Seal,
    /// What tokens are signed with that let it ask for things.
    admits: Arc<Seal>,
    known: Known,
    queues: Queues,
    paper: Paper,
    since: Instant,
    /// What programs ask for that want the variables of rooms.
    api: Api<Passage>,
}

impl fmt::Debug for Reception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reception")
            .field("care", &self.care)
            .finish_non_exhaustive()
    }
}

impl Reception {
    /// Opens one for the hotel that takes in these messages.
    #[must_use]
    pub fn new(
        store: Arc<dyn Store>,
        hotel: Sender<Message>,
        care: ReceptionCare,
        origins: Origins,
    ) -> Self {
        Self {
            postman: Postman::new(care.mail.clone()),
            origins,
            limiter: Arc::new(Limiter::new(care.limits)),
            remembers: Seal::new("login.remember.jwt.secret", care.remember_secret.clone()),
            admits: Arc::new(Seal::new(
                "login.access.jwt.secret",
                care.access_secret.clone(),
            )),
            known: Known::new(care.known),
            queues: Queues::default(),
            paper: Paper::default(),
            api: Api::new(
                care.programs.clone(),
                Passage {
                    store: Arc::clone(&store),
                    hotel: hotel.clone(),
                },
            ),
            since: Instant::now(),
            store,
            hotel,
            care,
        }
    }

    fn route(&self, request: &WebRequest) -> Answered {
        match request.path.as_str() {
            "/api/health"
            | "/api/maintenance"
            | "/api/public-settings"
            | "/api/auth/room-templates"
            | "/api/auth/server-key"
            | "/api/auth/news" => {
                if matches!(request.method.as_str(), "GET" | "HEAD") {
                    self.show(request)
                } else {
                    Ok(wrong(405, "Use GET."))
                }
            }
            "/api/auth/login"
            | "/api/auth/logout"
            | "/api/auth/remember"
            | "/api/auth/refresh"
            | "/api/auth/sso-token"
            | "/api/auth/token/renew"
            | "/api/auth/register"
            | "/api/auth/check-email"
            | "/api/auth/check-username"
            | "/api/auth/forgot-password"
            | "/api/auth/reset-password"
            | "/api/auth/change-password"
            | "/api/auth/change-email"
            | "/api/auth/change-username" => {
                if request.method == "POST" {
                    self.take(request)
                } else {
                    Ok(wrong(405, "Use POST."))
                }
            }
            _ => Ok(wrong(404, "Not found.")),
        }
    }

    /// What anybody may see.
    fn show(&self, request: &WebRequest) -> Answered {
        match request.path.as_str() {
            "/api/maintenance" => self.show_maintenance(),
            "/api/public-settings" => Ok(self.show_settings()),
            "/api/auth/room-templates" => self.show_templates(),
            "/api/auth/news" => self.show_news(request),
            "/api/auth/server-key" => Ok(self.show_key()),
            _ => Ok(lobby::health()),
        }
    }

    /// What somebody fills in.
    fn take(&self, request: &WebRequest) -> Answered {
        let address = request.address.to_string();
        if let Some(seconds) = self.limiter.locked(&address, self.now()) {
            return Ok(wrong_for(seconds, "attempts"));
        }
        if request.body.len() > LONGEST_FORM {
            return Ok(wrong(413, "Payload too large."));
        }
        let Some(form) = Form::read(&request.body) else {
            return Ok(wrong(400, "Invalid JSON body."));
        };
        let page = Page {
            request,
            form,
            address,
            at: unix_now(),
        };
        match request.path.as_str() {
            "/api/auth/logout" => Ok(self.log_out(&page)),
            "/api/auth/check-email" => self.check_mail(&page),
            "/api/auth/check-username" => self.check_name(&page),
            "/api/auth/remember" => self.remember(&page, true),
            "/api/auth/refresh" => self.remember(&page, false),
            "/api/auth/sso-token" => self.take_ticket(&page),
            "/api/auth/token/renew" => self.renew(&page),
            "/api/auth/change-password" => self.change_password(&page),
            "/api/auth/change-email" => self.change_mail(&page),
            "/api/auth/change-username" => self.change_name(&page),
            path => {
                let token = page.form.text("turnstileToken");
                if !self.care.turnstile.lets_through(&token, &page.address) {
                    self.limiter.failed(&page.address, self.now());
                    return Ok(wrong(403, "Security check failed."));
                }
                match path {
                    "/api/auth/register" => self.register(&page),
                    "/api/auth/forgot-password" => Ok(self.forgot(&page)),
                    "/api/auth/reset-password" => self.reset(&page),
                    _ => self.log_in(&page),
                }
            }
        }
    }

    /// Asks the hotel something.
    fn ask<T>(&self, enquiry: impl FnOnce(SyncSender<T>) -> Enquiry) -> Result<T, Trouble> {
        let (sender, answer) = sync_channel(1);
        self.tell(enquiry(sender))?;
        answer.recv_timeout(PATIENCE).map_err(|_| Trouble::Hotel)
    }

    fn tell(&self, enquiry: Enquiry) -> Result<(), Trouble> {
        let sent = self.hotel.send(Message::Asked(enquiry));
        sent.map_err(|_| Trouble::Hotel)
    }

    /// The time as limits count it.
    fn now(&self) -> Duration {
        self.since.elapsed()
    }
}

impl Answers for Reception {
    fn answer(&self, request: &WebRequest) -> WebReply {
        if api::handles(&request.path) {
            return self.api.answer(request, self.now());
        }
        self.route(request).unwrap_or_else(|trouble| {
            tracing::error!(path = request.path, %trouble, "a page could not be answered");
            wrong(500, "Server error.")
        })
    }

    fn busy(&self) -> WebReply {
        wrong(503, "Server busy, try again shortly.")
    }

    fn speaks_for_itself(&self, path: &str) -> bool {
        api::handles(path)
    }
}

/// A form a page has sent, and what goes with it.
struct Page<'a> {
    request: &'a WebRequest,
    form: Form,
    address: String,
    /// When, in seconds since 1970.
    at: i64,
}

/// A page has to wait.
fn wrong_for(seconds: u64, of_what: &str) -> WebReply {
    let error = format!("Too many {of_what}. Try again in {seconds}s.");
    wrong(429, &error)
}

pub(crate) fn unix_now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

/// So many random bytes.
fn random<const N: usize>() -> Result<[u8; N], Trouble> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Trouble::Random)?;
    Ok(bytes)
}
