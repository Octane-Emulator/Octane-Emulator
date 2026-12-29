//! Doing what somebody asks of the shop: what is changed, whether it may be, and how it is written down.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

use super::books::{Books, Reach};
use super::overhaul::{apply, on_paper, undo};
use super::{
    Actor, Change, Deed, Envelope, Fault, Group, Job, OfferDraft, OfferRecord, Overhaul, PageDraft,
    PageRecord, Patch, Problem, Query, Restock, Side, Sort, Source, Stock, Task, json, judge, wire,
};

/// Under which pages without one above them are.
const ROOT: i32 = -1;

/// How many pages are gone past before it counts as a circle.
const LONGEST_WALK: usize = 64;

/// The most bytes in one text of what a client saves by itself.
const LONGEST_ON_THE_LINE: usize = 0xFFFF;

/// What came of a page or an offer that somebody saved, for a client that keeps count itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// What they called it.
    pub operation: String,
    /// What was done.
    pub action: &'static str,
    /// How it went.
    pub code: &'static str,
    /// The number of the shop.
    pub draft: i32,
    /// How many changes there are.
    pub revision: i64,
    /// What was saved.
    pub sort: Sort,
    /// The shop it is in.
    pub side: &'static str,
    /// Its number.
    pub number: i32,
    /// What it is from now on.
    pub entity: String,
    /// What was written down.
    pub history: String,
    /// What is wrong with what they typed.
    pub errors: String,
}

/// The shop on paper, or what became of that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// What they called it.
    pub operation: String,
    /// How it went.
    pub code: &'static str,
    /// The same in words.
    pub message: &'static str,
    /// How many changes there are.
    pub revision: i64,
    /// What the document is written as.
    pub format: String,
    /// The document, packed.
    pub pieces: Vec<String>,
    /// The mark of what it changes.
    pub fingerprint: String,
    /// How much was changed.
    pub count: usize,
    /// What it changes, with the names of what is different of it.
    pub changes: Vec<(Change, Vec<String>)>,
}

/// What somebody hears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// How it went, in words, and for some clients in numbers.
    Told(bool, String, Option<Box<Saved>>),
    /// What a page is.
    Page(Box<PageRecord>),
    /// What an offer is, and how many were sold of it.
    Offer(Box<OfferRecord>, i32),
    /// All there is to begin with.
    Session {
        /// How many changes there were.
        revision: i64,
        /// When the last was.
        at: i64,
        /// How much is wrong.
        faults: usize,
        /// All pages, packed.
        pages: Vec<String>,
    },
    /// What was changed.
    History {
        /// How many changes there were.
        revision: i64,
        /// How many are written down.
        total: i32,
        /// Some of them.
        groups: Vec<Group>,
    },
    /// What is wrong.
    Judged {
        /// What they called the question.
        operation: String,
        /// How many changes there were.
        revision: i64,
        /// All that is wrong.
        faults: Vec<Fault>,
    },
    /// Changes were taken back.
    Undone {
        /// What they called it.
        operation: String,
        /// How many changes there are.
        revision: i64,
        /// What was changed by it.
        entities: Vec<(Sort, i32)>,
    },
    /// Something with a document.
    Document(Box<Document>),
    /// Nothing at all.
    Nothing,
}

impl Answer {
    pub(super) fn refused(why: impl Into<String>) -> Self {
        Self::Told(false, why.into(), None)
    }

    fn done(what: String) -> Self {
        Self::Told(true, what, None)
    }
}

/// What came of something that was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// What they hear.
    pub answer: Answer,
    /// What the shop in the hotel is to know.
    pub restock: Vec<Restock>,
}

/// One change that is still to be made.
struct Order {
    sort: Sort,
    side: Side,
    /// Its number, or 0 when it has none yet.
    number: i32,
    deed: Deed,
    /// What it is to be, as it goes into the mark of what was asked.
    after: Option<After>,
}

enum After {
    NewPage(PageDraft),
    Page(PageRecord),
    NewOffer(OfferDraft),
    Offer(OfferDraft, OfferForm),
}

/// Whether the number of an offer was in what was asked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OfferForm {
    Bare,
    Whole,
}

/// What was made of changes.
pub(super) struct Outcome {
    pub(super) group: Group,
    /// How many times the shop was changed after it.
    pub(super) revision: i64,
    /// Whether it was done before, so that nothing is new.
    pub(super) is_old: bool,
}

/// Does something. `Err` is an answer as well, but nothing of what was done until then counts.
///
/// # Errors
///
/// What somebody hears when nothing came of it.
pub fn carry_out(books: &mut dyn Books, actor: &Actor, job: &Job) -> Result<Done, Answer> {
    let done = match job {
        Job::Task(task, envelope) => attend(books, actor, task, envelope),
        Job::Query(query) => return look_up(books, query).map(told),
        Job::Overhaul(Overhaul::Undo {
            operation,
            revision,
            group,
        }) => undo(books, actor, operation, *revision, *group),
        Job::Overhaul(Overhaul::Apply { .. }) => apply(books, actor, job),
    };
    done.map_err(|problem| match job {
        Job::Task(task, envelope) => failed(task, envelope, &problem),
        _ => unheard(&problem),
    })
}

pub(super) const fn told(answer: Answer) -> Done {
    Done {
        answer,
        restock: Vec::new(),
    }
}

/// Something went wrong that nobody hears of.
fn unheard(problem: &Problem) -> Answer {
    tracing::warn!(%problem, "something was asked of the shop that is not done");
    Answer::Nothing
}

/// What is done, what of, and what shop that is in, if whoever asks it counts for themselves.
fn smart(task: &Task) -> Option<(&'static str, Sort, Option<Side>, i32)> {
    Some(match task {
        Task::CreatePage(side, _) => ("createPage", Sort::Page, *side, 0),
        Task::SavePage(page) => ("savePage", Sort::Page, Some(page.side), page.id),
        Task::CreateOffer(side, _) => ("createOffer", Sort::Offer, *side, 0),
        Task::SaveOffer(side, offer, ..) => ("saveOffer", Sort::Offer, *side, *offer),
        _ => return None,
    })
}

/// What they called it, or something for want of that.
fn name_of(envelope: &Envelope, action: &str) -> String {
    if !envelope.operation.is_empty() {
        return envelope.operation.clone();
    }
    let mut bytes = [0; 16];
    if let Err(error) = getrandom::fill(&mut bytes) {
        tracing::error!(%error, "there is no chance");
    }
    let number = u128::from_be_bytes(bytes);
    let number = number & !(0xf << 76) & !(0x3 << 62) | (0x4 << 76) | (0x2 << 62);
    let text = format!("{number:032x}");
    let part = |from, to| text.get(from..to).unwrap_or_default();
    let (one, two, three) = (part(0, 8), part(8, 12), part(12, 16));
    let (four, five) = (part(16, 20), part(20, 32));
    format!("legacy-{action}-{one}-{two}-{three}-{four}-{five}")
}

fn failed(task: &Task, envelope: &Envelope, problem: &Problem) -> Answer {
    let Some(what) = smart(task) else {
        return unheard(problem);
    };
    let (code, message) = match problem {
        Problem::Conflict(why) => ("CONFLICT", why.clone()),
        Problem::Refused(why) => ("VALIDATION_FAILED", why.clone().into_owned()),
        Problem::Store(error) => {
            tracing::error!(%error, "the shop could not be changed");
            ("INTERNAL_ERROR", "Live catalog mutation failed".to_owned())
        }
    };
    refusal(what, envelope, code, message)
}

fn refusal(
    (action, sort, side, number): (&'static str, Sort, Option<Side>, i32),
    envelope: &Envelope,
    code: &'static str,
    message: String,
) -> Answer {
    let errors = if code == "CONFLICT" {
        "{}".to_owned()
    } else {
        json::written(&BTreeMap::from([("_form", &message)]))
    };
    let saved = Saved {
        operation: name_of(envelope, action),
        action,
        code,
        draft: envelope.draft,
        revision: envelope.revision.into(),
        sort,
        side: side.map_or("BOTH", Side::name),
        number,
        entity: String::new(),
        history: "null".to_owned(),
        errors,
    };
    Answer::Told(false, message, Some(Box::new(saved)))
}

fn attend(
    books: &mut dyn Books,
    actor: &Actor,
    task: &Task,
    envelope: &Envelope,
) -> Result<Done, Problem> {
    if let Task::DeleteOffer(_, offer) = task
        && books.sold(*offer)? > 0
    {
        let why = "Limited offers with completed sales cannot be deleted";
        return Ok(told(Answer::refused(why)));
    }
    let concrete =
        |side: &Option<Side>| side.ok_or_else(|| Problem::refused("Catalog type must be concrete"));
    match task {
        Task::CreatePage(side, page) => {
            let after = After::NewPage(PageDraft::clone(page));
            let order = Order::new(Sort::Page, concrete(side)?, 0, Deed::Create, Some(after));
            save(books, actor, task, envelope, order)
        }
        Task::SavePage(page) => {
            let after = After::Page(PageRecord::clone(page));
            let order = Order::new(Sort::Page, page.side, page.id, Deed::Update, Some(after));
            save(books, actor, task, envelope, order)
        }
        Task::CreateOffer(side, offer) => {
            let after = After::NewOffer(OfferDraft::clone(offer));
            let order = Order::new(Sort::Offer, concrete(side)?, 0, Deed::Create, Some(after));
            save(books, actor, task, envelope, order)
        }
        Task::SaveOffer(side, id, offer, _) => {
            let after = After::Offer(OfferDraft::clone(offer), OfferForm::Bare);
            let order = Order::new(Sort::Offer, concrete(side)?, *id, Deed::Update, Some(after));
            save(books, actor, task, envelope, order)
        }
        Task::DeletePage(side, page) => {
            let order = Order::new(Sort::Page, *side, *page, Deed::Delete, None);
            finish(books, actor, task, envelope, &[order], "Page deleted live")
        }
        Task::DeleteOffer(side, offer) => {
            let order = Order::new(Sort::Offer, concrete(side)?, *offer, Deed::Delete, None);
            finish(books, actor, task, envelope, &[order], "Offer deleted live")
        }
        Task::Patch(side, number, patch) => {
            let order = patched(books, *side, *number, patch)?;
            finish(books, actor, task, envelope, &[order], patch.done())
        }
        Task::MovePage { .. } | Task::Reorder(..) => arrange(books, actor, task, envelope),
    }
}

impl Order {
    const fn new(sort: Sort, side: Side, number: i32, deed: Deed, after: Option<After>) -> Self {
        Self {
            sort,
            side,
            number,
            deed,
            after,
        }
    }
}

impl Patch {
    const fn done(&self) -> &'static str {
        match self {
            Self::Icon(_) => "Page icon saved live",
            Self::Images(..) => "Page images saved live",
            Self::Enabled(_) => "Page enabled state saved live",
            Self::Visible(_) => "Page visibility updated live",
            Self::Position(_) => "Offer reordered live",
        }
    }
}

/// One page or offer as it is, but for one thing.
fn patched(
    books: &mut dyn Books,
    side: Side,
    number: i32,
    patch: &Patch,
) -> Result<Order, Problem> {
    books.state(true)?;
    if let Patch::Position(position) = patch {
        let reach = Reach {
            offers: BTreeMap::from([(side, BTreeSet::from([number]))]),
            ..Reach::default()
        };
        let mut offers = books.offers(Some(&reach), true)?.into_iter();
        let mut offer = offers
            .find(|offer| (offer.side, offer.id) == (side, number))
            .ok_or_else(|| missing(Sort::Offer, number))?;
        offer.draft.position = *position;
        let after = After::Offer(offer.draft, OfferForm::Whole);
        return Ok(Order::new(
            Sort::Offer,
            side,
            number,
            Deed::Move,
            Some(after),
        ));
    }
    let mut pages = books.pages(true)?.into_iter();
    let mut page = pages
        .find(|page| (page.side, page.id) == (side, number))
        .ok_or_else(|| missing(Sort::Page, number))?;
    match patch {
        Patch::Icon(icon) => page.draft.icon = *icon,
        Patch::Images(headline, teaser) => {
            page.draft.headline = Some(headline.clone());
            page.draft.teaser = Some(teaser.clone());
        }
        Patch::Enabled(is) => page.draft.is_enabled = *is,
        Patch::Visible(is) => page.draft.is_visible = *is,
        Patch::Position(_) => {}
    }
    let after = After::Page(page);
    Ok(Order::new(
        Sort::Page,
        side,
        number,
        Deed::Update,
        Some(after),
    ))
}

fn missing(sort: Sort, number: i32) -> Problem {
    let what = match sort {
        Sort::Page => "page",
        Sort::Offer => "offer",
    };
    Problem::refused(format!("Live catalog {what} not found: {number}"))
}

/// Saves a page or an offer for a client that counts for itself.
fn save(
    books: &mut dyn Books,
    actor: &Actor,
    task: &Task,
    envelope: &Envelope,
    order: Order,
) -> Result<Done, Problem> {
    let Some(what) = smart(task) else {
        return Ok(told(Answer::Nothing));
    };
    let outcome = change(
        books,
        actor,
        task,
        envelope,
        &[order],
        envelope.revision.into(),
    )?;
    let restock = restock(books, &outcome)?;
    let revision = outcome.revision;
    let Some(change) = outcome.group.changes.first() else {
        return Err(Problem::refused("Index 0 out of bounds for length 0"));
    };
    let message = match what.0 {
        "createPage" => format!(
            "Page created live: {} at revision {revision}",
            change.number
        ),
        "createOffer" => format!(
            "Offer created live: {} at revision {revision}",
            change.number
        ),
        "savePage" => format!("Page saved live at revision {revision}"),
        _ => format!("Offer saved live at revision {revision}"),
    };
    let saved = Saved {
        operation: name_of(envelope, what.0),
        action: what.0,
        code: "SAVED",
        draft: 1,
        revision,
        sort: change.sort,
        side: change.side.name(),
        number: change.number,
        entity: change.after_json.clone().unwrap_or_default(),
        history: history_of(&outcome.group, &actor.name),
        errors: "{}".to_owned(),
    };
    let is_long = |text: &String| text.len() > LONGEST_ON_THE_LINE;
    let answer = if is_long(&saved.entity) || is_long(&saved.history) {
        // It is saved all the same.
        let why = "Smart Save string exceeds the wire limit".to_owned();
        refusal(what, envelope, "VALIDATION_FAILED", why)
    } else {
        Answer::Told(true, message, Some(Box::new(saved)))
    };
    Ok(Done { answer, restock })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WrittenGroup<'a> {
    id: i64,
    revision: i64,
    actor_id: i32,
    actor_name: &'a str,
    summary: &'a str,
    source: &'static str,
    created_at: String,
    entries: Vec<WrittenEntry>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WrittenEntry {
    entity_type: &'static str,
    catalog_type: &'static str,
    entity_id: i32,
    operation: &'static str,
}

fn history_of(group: &Group, name: &str) -> String {
    let entries = group.changes.iter().map(|change| WrittenEntry {
        entity_type: change.sort.name(),
        catalog_type: change.side.name(),
        entity_id: change.number,
        operation: change.deed.name(),
    });
    json::written(&WrittenGroup {
        id: group.id,
        revision: group.revision,
        actor_id: group.actor,
        actor_name: name,
        summary: &group.summary,
        source: group.source.name(),
        created_at: super::packet::moment(group.at),
        entries: entries.collect(),
    })
}

/// Makes changes, and says in a few words that they were.
fn finish(
    books: &mut dyn Books,
    actor: &Actor,
    task: &Task,
    envelope: &Envelope,
    orders: &[Order],
    done: &str,
) -> Result<Done, Problem> {
    let revision = if matches!(task, Task::MovePage { .. } | Task::Reorder(..)) {
        books.state(true)?.revision
    } else {
        envelope.revision.into()
    };
    let outcome = change(books, actor, task, envelope, orders, revision)?;
    let restock = restock(books, &outcome)?;
    let answer = Answer::done(format!("{done} at revision {}", outcome.revision));
    Ok(Done { answer, restock })
}

/// Gives pages or offers other places.
fn arrange(
    books: &mut dyn Books,
    actor: &Actor,
    task: &Task,
    envelope: &Envelope,
) -> Result<Done, Problem> {
    books.state(true)?;
    if let Task::MovePage {
        side,
        page,
        parent,
        at,
    } = *task
    {
        let pages = books.pages(true)?;
        let pages = pages.into_iter().filter(|page| page.side == side);
        let pages: BTreeMap<i32, PageRecord> = pages.map(|page| (page.id, page)).collect();
        if let Some(why) = why_not_there(&pages, page, parent) {
            return Ok(told(Answer::refused(why)));
        }
        let moved = moved(&pages, page, parent, at);
        if moved.is_empty() {
            let message = "Page is already in the requested position".to_owned();
            return Ok(told(Answer::done(message)));
        }
        let orders = moved.into_iter().map(|after| {
            let deed = if after.id == page {
                Deed::Move
            } else {
                Deed::Update
            };
            Order::new(Sort::Page, side, after.id, deed, Some(After::Page(after)))
        });
        return finish(
            books,
            actor,
            task,
            envelope,
            &orders.collect::<Vec<_>>(),
            "Page moved live",
        );
    }
    let Task::Reorder(side, places) = task else {
        return Ok(told(Answer::Nothing));
    };
    match reordered(books, *side, places)? {
        Ok(orders) => finish(
            books,
            actor,
            task,
            envelope,
            &orders,
            "Offers reordered live",
        ),
        Err(why) => Ok(told(Answer::refused(why))),
    }
}

/// What keeps a page from coming under another.
fn why_not_there(pages: &BTreeMap<i32, PageRecord>, page: i32, parent: i32) -> Option<String> {
    if !pages.contains_key(&page) {
        return Some(format!("Live catalog page not found: {page}"));
    }
    if parent == page {
        return Some("A page cannot be its own parent".to_owned());
    }
    if parent == ROOT {
        return None;
    }
    if !pages.contains_key(&parent) {
        return Some(format!("Parent page not found: {parent}"));
    }
    let above = |page: i32| pages.get(&page).map(|page| page.draft.parent);
    is_circle(page, parent, above).then(|| "Refusing to move: that would create a cycle".to_owned())
}

/// Whether a page is above the one it is to come under.
fn is_circle(page: i32, parent: i32, above: impl Fn(i32) -> Option<i32>) -> bool {
    let mut now = parent;
    for _ in 0..LONGEST_WALK {
        if now == ROOT {
            return false;
        }
        if now == page {
            return true;
        }
        let Some(next) = above(now) else {
            return false;
        };
        now = next;
    }
    true
}

/// The pages that are different once one of them is somewhere else, in the order they are gone past.
fn moved(pages: &BTreeMap<i32, PageRecord>, page: i32, parent: i32, at: i32) -> Vec<PageRecord> {
    let Some(it) = pages.get(&page) else {
        return Vec::new();
    };
    let under = |parent: i32| {
        let mut under: Vec<&PageRecord> = pages
            .values()
            .filter(|other| other.draft.parent == parent && other.id != page)
            .collect();
        under.sort_by_key(|page| (page.draft.position, page.id));
        under
    };
    let mut all: Vec<(i32, Vec<&PageRecord>)> = Vec::new();
    if it.draft.parent != parent {
        all.push((it.draft.parent, under(it.draft.parent)));
    }
    let mut there = under(parent);
    let at = usize::try_from(at).unwrap_or(0).min(there.len());
    there.insert(at, it);
    all.push((parent, there));
    let placed = all.into_iter().flat_map(|(parent, pages)| {
        pages
            .into_iter()
            .zip(0..)
            .filter_map(move |(page, position)| {
                let mut after = page.clone();
                (after.draft.parent, after.draft.position) = (parent, position);
                (after != *page).then_some(after)
            })
    });
    placed.collect()
}

/// Offers of one page with other places, or why not.
fn reordered(
    books: &mut dyn Books,
    side: Option<Side>,
    places: &[(i32, i32)],
) -> Result<Result<Vec<Order>, String>, Problem> {
    let mut offers: HashMap<i32, OfferRecord> = HashMap::new();
    if let Some(side) = side {
        let numbers = places.iter().map(|&(offer, _)| offer).collect();
        let reach = Reach {
            offers: BTreeMap::from([(side, numbers)]),
            ..Reach::default()
        };
        let found = books.offers(Some(&reach), true)?.into_iter();
        offers.extend(
            found
                .filter(|offer| offer.side == side)
                .map(|offer| (offer.id, offer)),
        );
    }
    let mut seen = BTreeSet::new();
    let mut page = None;
    let mut orders = Vec::with_capacity(places.len());
    for &(number, position) in places {
        if number <= 0 || position < 0 || !seen.insert(number) {
            return Ok(Err("Invalid offer reorder entry".to_owned()));
        }
        let side = side.ok_or_else(|| Problem::refused("Catalog type must be concrete"))?;
        let Some(mut offer) = offers.remove(&number) else {
            return Ok(Err(format!("Live catalog offer not found: {number}")));
        };
        if *page.get_or_insert(offer.draft.page) != offer.draft.page {
            let why = "Every reordered offer must belong to the same page";
            return Ok(Err(why.to_owned()));
        }
        offer.draft.position = position;
        let after = After::Offer(offer.draft, OfferForm::Whole);
        orders.push(Order::new(
            Sort::Offer,
            side,
            number,
            Deed::Move,
            Some(after),
        ));
    }
    Ok(Ok(orders))
}

/// The mark of what was asked, by which it is known when it is asked again.
fn mark_of(summary: &str, orders: &[Order]) -> String {
    let mut mark = Sha256::new();
    for order in orders {
        mark.update(summary);
        mark.update(order.sort.name());
        mark.update(order.side.name());
        mark.update(order.number.to_string());
        mark.update(order.deed.name());
        mark.update(match &order.after {
            None => String::new(),
            Some(After::NewPage(page)) => json::written(page),
            Some(After::Page(page)) => json::written(page),
            Some(After::NewOffer(offer) | After::Offer(offer, OfferForm::Bare)) => {
                json::written(offer)
            }
            Some(After::Offer(offer, OfferForm::Whole)) => json::written(&OfferRecord {
                side: order.side,
                id: order.number,
                draft: offer.clone(),
            }),
        });
    }
    hex(&mark.finalize())
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing into a text always works.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The pages, and as many of the offers as changes can have to do with.
pub(super) fn stock(
    books: &mut dyn Books,
    reach: Option<&Reach>,
    holds: bool,
) -> Result<Stock, Problem> {
    let state = books.state(holds)?;
    let pages = books.pages(holds)?.into_iter();
    let offers = books.offers(reach, holds)?.into_iter();
    Ok(Stock {
        revision: state.revision,
        pages: pages.map(|page| ((page.side, page.id), page)).collect(),
        offers: offers
            .map(|offer| ((offer.side, offer.id), offer))
            .collect(),
    })
}

/// Makes changes, all together or not at all.
fn change(
    books: &mut dyn Books,
    actor: &Actor,
    task: &Task,
    envelope: &Envelope,
    orders: &[Order],
    revision: i64,
) -> Result<Outcome, Problem> {
    let mark = mark_of(&envelope.summary, orders);
    let mut reach = Reach::default();
    for order in orders {
        let into = match order.sort {
            Sort::Page => &mut reach.pages,
            Sort::Offer => &mut reach.offers,
        };
        into.entry(order.side).or_default().insert(order.number);
    }
    let before = stock(books, Some(&reach), true)?;
    if !envelope.operation.is_empty()
        && let Some(past) = books.past(&envelope.operation, actor.id)?
    {
        if past.fingerprint != mark {
            let why = "Operation ID was already used for different catalog content";
            return Err(Problem::refused(why));
        }
        return Ok(Outcome {
            group: group_of(books, past.group)?,
            revision: past.revision,
            is_old: true,
        });
    }
    if before.revision != revision {
        return Err(Problem::outdated(revision));
    }
    precondition(task, &before)?;
    let mut changes = Vec::with_capacity(orders.len());
    for order in orders {
        changes.push(made(books, &before, order)?);
    }
    write_down(books, &before, &changes, true)?;
    let mut group = Group::new(
        revision.saturating_add(1),
        actor.id,
        envelope.summary.clone(),
        Source::Hand,
        changes,
    );
    group.name.clone_from(&actor.name);
    let group = books.append(group)?;
    if !envelope.operation.is_empty() {
        books.name_group(&group, &envelope.operation, &mark)?;
    }
    Ok(Outcome {
        revision: group.revision,
        group,
        is_old: false,
    })
}

/// Puts changes in, unless they bring something wrong with them, and counts on.
pub(super) fn write_down(
    books: &mut dyn Books,
    before: &Stock,
    changes: &[Change],
    is_judged: bool,
) -> Result<(), Problem> {
    let mut after = before.clone();
    for change in changes {
        after.apply(change)?;
    }
    if is_judged {
        let references = books.references()?;
        let faults = judge::introduced(before, &after, changes, &references);
        if let Some(first) = faults.first() {
            let count = faults.len();
            let why = format!(
                "Change introduces {count} catalog problem(s): {}",
                first.message
            );
            return Err(Problem::refused(why));
        }
    }
    for change in changes {
        // What there is from now on was made from what is written down, so that is what goes in.
        let mut now = Stock::default();
        now.apply(change)?;
        match (now.pages.pop_first(), now.offers.pop_first()) {
            (Some((_, page)), _) => books.keep_page(&page)?,
            (_, Some((_, offer))) => books.keep_offer(&offer)?,
            _ => books.drop_one(change.sort, change.side, change.number)?,
        }
    }
    books.count_on(before.revision)
}

pub(super) fn group_of(books: &mut dyn Books, group: i64) -> Result<Group, Problem> {
    let found = books.group(group)?;
    found.ok_or_else(|| Problem::refused(format!("Catalog Manager history row not found: {group}")))
}

/// What there is to be said against something, once it is known what the shop is.
fn precondition(task: &Task, stock: &Stock) -> Result<(), Problem> {
    let page_is_there = |side: Side, page: i32| {
        let is_there = stock.pages.contains_key(&(side, page));
        is_there
            .then_some(())
            .ok_or_else(|| missing(Sort::Page, page))
    };
    match task {
        Task::CreatePage(Some(side), page) => related(stock, *side, 0, page),
        Task::SavePage(page) => {
            page_is_there(page.side, page.id)?;
            related(stock, page.side, page.id, &page.draft)
        }
        Task::DeletePage(side, id) => {
            page_is_there(*side, *id)?;
            let mut pages = stock.pages.values();
            if pages.any(|page| page.side == *side && page.draft.parent == *id) {
                return Err(Problem::refused("Move or delete child pages first"));
            }
            let mut offers = stock.offers.values();
            if offers.any(|offer| offer.side == *side && offer.draft.page == *id) {
                return Err(Problem::refused("Move or delete offers on this page first"));
            }
            Ok(())
        }
        Task::CreateOffer(Some(side), offer) => page_is_there(*side, offer.page),
        Task::SaveOffer(Some(side), id, offer, edition) => {
            page_is_there(*side, offer.page)?;
            let was = stock.offers.get(&(*side, *id));
            let was = was.ok_or_else(|| Problem::refused(format!("Offer not found: {id}")))?;
            if *edition < was.draft.edition {
                return Err(Problem::refused("Limited stack cannot be reduced"));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Whether what a page says of others can be.
fn related(stock: &Stock, side: Side, id: i32, page: &PageDraft) -> Result<(), Problem> {
    let parent = page.parent;
    if parent != ROOT {
        if parent == id {
            return Err(Problem::refused("A page cannot be its own parent"));
        }
        let above = |page: i32| stock.pages.get(&(side, page)).map(|page| page.draft.parent);
        if above(parent).is_none() {
            let why = format!("Parent page not found in live catalog: {parent}");
            return Err(Problem::refused(why));
        }
        if id > 0 && is_circle(id, parent, above) {
            let why = "Refusing to re-parent: that would create a cycle";
            return Err(Problem::refused(why));
        }
    }
    let includes = page.includes.as_deref().unwrap_or_default();
    let mut includes = includes
        .split(';')
        .filter_map(|page| page.parse::<i32>().ok());
    if includes.any(|page| page == id || !stock.pages.contains_key(&(side, page))) {
        let why = "Included pages must exist and cannot include the current page";
        return Err(Problem::refused(why));
    }
    Ok(())
}

/// What a change is to be written down as.
fn made(books: &mut dyn Books, before: &Stock, order: &Order) -> Result<Change, Problem> {
    let side = order.side;
    let number = if order.deed == Deed::Create {
        books.next_number(order.sort, side)?
    } else {
        order.number
    };
    let key = (side, number);
    let before_json = match (order.deed, order.sort) {
        (Deed::Create, _) => None,
        (_, Sort::Page) => {
            let page = before.pages.get(&key);
            Some(json::written(
                page.ok_or_else(|| missing(order.sort, number))?,
            ))
        }
        (_, Sort::Offer) => {
            let offer = before.offers.get(&key);
            Some(json::written(
                offer.ok_or_else(|| missing(order.sort, number))?,
            ))
        }
    };
    let after_json = order.after.as_ref().map(|after| match after {
        After::NewPage(draft) | After::Page(PageRecord { draft, .. }) => {
            json::written(&PageRecord {
                side,
                id: number,
                draft: draft.clone(),
            })
        }
        After::NewOffer(draft) | After::Offer(draft, _) => json::written(&OfferRecord {
            side,
            id: number,
            draft: draft.clone(),
        }),
    });
    Ok(Change {
        id: 0,
        sort: order.sort,
        side,
        number,
        deed: order.deed,
        before_json,
        after_json,
    })
}

/// What the shop in the hotel is to know of changes.
pub(super) fn restock(books: &mut dyn Books, outcome: &Outcome) -> Result<Vec<Restock>, Problem> {
    let mut restock = Vec::new();
    if outcome.is_old {
        return Ok(restock);
    }
    for change in &outcome.group.changes {
        let (side, number) = (change.side, change.number);
        match (change.sort, change.after_json.as_deref()) {
            // Of a page that is gone nothing is noticed.
            (Sort::Page, None) => {}
            (Sort::Page, Some(after)) => {
                let page: PageRecord = json::read(after)?;
                restock.push(Restock::Page {
                    side,
                    page: number,
                    is_visible: page.draft.is_visible,
                    is_enabled: page.draft.is_enabled,
                });
            }
            (Sort::Offer, _) => {
                let shelved = books.shelved(side, number)?;
                let (record, edition) = match shelved {
                    Some((record, edition)) => (Some(Box::new(record)), edition),
                    None => (None, super::Edition::default()),
                };
                restock.push(Restock::Offer {
                    side,
                    offer: number,
                    record,
                    edition,
                });
            }
        }
    }
    Ok(restock)
}

fn look_up(books: &mut dyn Books, query: &Query) -> Result<Answer, Answer> {
    let answer = found(books, query);
    if matches!(query, Query::Session) {
        return answer.map_err(|problem| {
            tracing::error!(%problem, "the studio does not open");
            Answer::refused("Catalog Manager session failed to open")
        });
    }
    answer.map_err(|problem| unheard(&problem))
}

fn found(books: &mut dyn Books, query: &Query) -> Result<Answer, Problem> {
    match query {
        Query::Page(side, page) => {
            let mut pages = books.pages(false)?.into_iter();
            let found = pages.find(|found| (found.side, found.id) == (*side, *page));
            let nothing = format!("Live catalog page not found: {page}");
            Ok(found.map_or_else(
                || Answer::refused(nothing),
                |page| Answer::Page(Box::new(page)),
            ))
        }
        Query::Offer(side, offer) => {
            let reach = Reach {
                offers: BTreeMap::from([(*side, BTreeSet::from([*offer]))]),
                ..Reach::default()
            };
            let mut offers = books.offers(Some(&reach), false)?.into_iter();
            let found = offers.find(|found| (found.side, found.id) == (*side, *offer));
            let Some(found) = found else {
                let nothing = format!("Live catalog offer not found: {offer}");
                return Ok(Answer::refused(nothing));
            };
            let sold = match side {
                Side::Normal => books.sold(*offer)?,
                Side::Builders => 0,
            };
            Ok(Answer::Offer(Box::new(found), sold))
        }
        Query::Session => {
            let at = books.state(false)?.at;
            let stock = stock(books, None, false)?;
            let faults = judge::faults(&stock, &books.references()?).len();
            let pages: Vec<&PageRecord> = stock.pages.values().collect();
            let pages = if pages.is_empty() {
                Vec::new()
            } else {
                wire::packed(&json::written(&pages))
            };
            Ok(Answer::Session {
                revision: stock.revision,
                at,
                faults,
                pages,
            })
        }
        Query::History(from, most) => {
            let revision = books.state(false)?.revision;
            let (total, groups) = books.history(*from, *most)?;
            Ok(Answer::History {
                revision,
                total,
                groups,
            })
        }
        Query::Judge { operation } => {
            let stock = stock(books, None, false)?;
            Ok(Answer::Judged {
                operation: operation.clone(),
                revision: stock.revision,
                faults: judge::faults(&stock, &books.references()?),
            })
        }
        Query::Export { .. } | Query::Try { .. } => on_paper(books, query),
    }
}
