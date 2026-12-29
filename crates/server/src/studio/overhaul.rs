//! The shop on paper, and changes of all of it at once: a document is tried and carried out, and what was done
//! is taken back.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Number, Value};
use sha2::{Digest as _, Sha256};

use super::books::Books;
use super::work::{
    Answer, Document, Done, Outcome, group_of, hex, restock, stock, told, write_down,
};
use super::{
    Actor, Change, Deed, Group, Job, LONGEST_OPERATION, Overhaul, Problem, Query, Side, Sort,
    Source, Stock, json, sql, wire,
};
use crate::soundboard::folder::is_blank;
use crate::soundboard::trim;

/// Only one way to write a document is known.
fn is_known(format: &str) -> Result<(), Problem> {
    let is_known = trim(format).to_uppercase() == "SQL";
    let why = || format!("Unsupported Catalog Studio document format: {format}");
    is_known
        .then_some(())
        .ok_or_else(|| Problem::refused(why()))
}

fn pack(document: &str) -> Result<Vec<String>, Problem> {
    let why = "Catalog Studio SQL document is too large to transfer safely";
    wire::packed_document(document).ok_or_else(|| Problem::refused(why))
}

/// Writes the shop down, or what it would be after a document.
pub(super) fn on_paper(books: &mut dyn Books, query: &Query) -> Result<Answer, Problem> {
    match query {
        Query::Export {
            operation,
            revision,
            format,
        } => {
            let stock = stock(books, None, false)?;
            if stock.revision != i64::from(*revision) {
                return Err(Problem::refused("Catalog export revision is stale"));
            }
            is_known(format)?;
            Ok(Answer::Document(Box::new(Document {
                operation: operation.clone(),
                code: "EXPORTED",
                message: "Live catalog exported",
                revision: stock.revision,
                format: format.clone(),
                pieces: pack(&sql::export(&stock))?,
                fingerprint: String::new(),
                count: 0,
                changes: Vec::new(),
            })))
        }
        Query::Try {
            operation,
            format,
            document,
        } => {
            let stock = stock(books, None, true)?;
            is_known(format)?;
            let target = sql::applied(&stock, document)?;
            let changes = differences(&stock, &target);
            let fingerprint = fingerprint(stock.revision, &changes);
            let changes = changes.into_iter().map(|change| {
                let (before, after) = (change.before_json.as_deref(), change.after_json.as_deref());
                let fields = sql::differing(before, after);
                (change, fields)
            });
            let changes: Vec<_> = changes.collect();
            Ok(Answer::Document(Box::new(Document {
                operation: operation.clone(),
                code: "DRY_RUN_READY",
                message: "Dry-run ready",
                revision: stock.revision,
                format: format.clone(),
                pieces: pack(&sql::export(&target))?,
                fingerprint,
                count: changes.len(),
                changes,
            })))
        }
        _ => Ok(Answer::Nothing),
    }
}

/// What is different between two shops: that of everybody first, and pages before offers.
fn differences(before: &Stock, after: &Stock) -> Vec<Change> {
    fn of<T: PartialEq + serde::Serialize>(
        sort: Sort,
        side: Side,
        before: &BTreeMap<(Side, i32), T>,
        after: &BTreeMap<(Side, i32), T>,
        changes: &mut Vec<Change>,
    ) {
        let all: BTreeSet<&(Side, i32)> = before.keys().chain(after.keys()).collect();
        for key in all.into_iter().filter(|key| key.0 == side) {
            let (was, is) = (before.get(key), after.get(key));
            let deed = match (was, is) {
                _ if was == is => continue,
                (None, _) => Deed::Create,
                (_, None) => Deed::Delete,
                _ => Deed::Update,
            };
            changes.push(Change {
                id: 0,
                sort,
                side,
                number: key.1,
                deed,
                before_json: was.map(|was| json::written(was)),
                after_json: is.map(|is| json::written(is)),
            });
        }
    }
    let mut changes = Vec::new();
    for side in Side::BOTH {
        of(Sort::Page, side, &before.pages, &after.pages, &mut changes);
        of(
            Sort::Offer,
            side,
            &before.offers,
            &after.offers,
            &mut changes,
        );
    }
    changes
}

fn fingerprint(revision: i64, changes: &[Change]) -> String {
    let what = format!("1:{revision}:{}", json::written(changes));
    hex(&Sha256::digest(what))
}

/// Whether something can be called this.
fn is_a_name(operation: &str) -> Result<(), Problem> {
    let is_one = !is_blank(operation) && operation.encode_utf16().count() <= LONGEST_OPERATION;
    let why = "Operation ID must be nonblank and at most 96 characters";
    is_one.then_some(()).ok_or_else(|| Problem::refused(why))
}

/// Does what a document says.
pub(super) fn apply(books: &mut dyn Books, actor: &Actor, job: &Job) -> Result<Done, Problem> {
    let Job::Overhaul(Overhaul::Apply {
        operation,
        format,
        document,
        fingerprint: mark,
        summary,
    }) = job
    else {
        return Ok(told(Answer::Nothing));
    };
    is_a_name(operation)?;
    let answer = |code, message, revision, count| {
        Answer::Document(Box::new(Document {
            operation: operation.clone(),
            code,
            message,
            revision,
            format: format.clone(),
            pieces: Vec::new(),
            fingerprint: mark.clone(),
            count,
            changes: Vec::new(),
        }))
    };
    if let Some(past) = books.past(operation, actor.id)? {
        let message = "Operation was already applied";
        return Ok(told(answer("ALREADY_APPLIED", message, past.revision, 0)));
    }
    let before = stock(books, None, true)?;
    is_known(format)?;
    let target = sql::applied(&before, document)?;
    let changes = differences(&before, &target);
    if fingerprint(before.revision, &changes) != *mark {
        return Err(Problem::outdated(before.revision));
    }
    write_down(books, &before, &changes, true)?;
    let revision = before.revision.saturating_add(1);
    let group = Group::new(revision, actor.id, summary.clone(), Source::Sql, changes);
    let group = books.append(group)?;
    books.name_group(&group, operation, mark)?;
    let count = group.changes.len();
    let outcome = Outcome {
        group,
        revision,
        is_old: false,
    };
    Ok(Done {
        restock: restock(books, &outcome)?,
        answer: answer("APPLIED", "Live catalog updated", revision, count),
    })
}

/// Takes changes back.
pub(super) fn undo(
    books: &mut dyn Books,
    actor: &Actor,
    operation: &str,
    revision: i32,
    group: i32,
) -> Result<Done, Problem> {
    let past = group_of(books, group.into())?;
    let mut entities = Vec::new();
    for change in &past.changes {
        if !entities.contains(&(change.sort, change.number)) {
            entities.push((change.sort, change.number));
        }
    }
    let answer = |revision| Answer::Undone {
        operation: operation.to_owned(),
        revision,
        entities,
    };
    if !operation.is_empty() {
        is_a_name(operation)?;
        books.state(true)?;
        if let Some(past) = books.past(operation, actor.id)? {
            return Ok(told(answer(past.revision)));
        }
    }
    let live = stock(books, None, true)?;
    if live.revision != i64::from(revision) {
        return Err(Problem::outdated(revision.into()));
    }
    let key = |change: &Change| (change.side, change.sort, change.number);
    let touched: BTreeSet<_> = past.changes.iter().map(key).collect();
    let later = books.changed_since(past.revision)?;
    if later.iter().any(|change| touched.contains(&key(change))) {
        let why = "One or more entities were edited after this operation".to_owned();
        return Err(Problem::Conflict(why));
    }
    let last: BTreeMap<_, &Change> = past
        .changes
        .iter()
        .map(|change| (key(change), change))
        .collect();
    if let Some(change) = last.values().find(|change| !is_as_left(&live, change)) {
        let why = format!(
            "{} #{} was edited after this operation outside Catalog Studio; undo it by hand",
            change.sort.name(),
            change.number
        );
        return Err(Problem::Conflict(why));
    }
    let back = past.changes.into_iter().rev().map(|change| Change {
        id: 0,
        deed: match change.deed {
            Deed::Create => Deed::Delete,
            Deed::Delete => Deed::Create,
            deed => deed,
        },
        before_json: change.after_json,
        after_json: change.before_json,
        ..change
    });
    let back: Vec<Change> = back.collect();
    write_down(books, &live, &back, false)?;
    let summary = format!("Undo operation #{group}");
    let revision = live.revision.saturating_add(1);
    let undone = Group::new(revision, actor.id, summary, Source::Undo, back);
    let undone = books.append(undone)?;
    if !operation.is_empty() {
        books.name_group(&undone, operation, &format!("undo:{group}"))?;
    }
    let outcome = Outcome {
        group: undone,
        revision,
        is_old: false,
    };
    Ok(Done {
        restock: restock(books, &outcome)?,
        answer: answer(revision),
    })
}

/// Whether something still is what a change made of it.
fn is_as_left(live: &Stock, change: &Change) -> bool {
    let key = (change.side, change.number);
    let now = match change.sort {
        Sort::Page => live.pages.get(&key).map(serde_json::to_value),
        Sort::Offer => live.offers.get(&key).map(serde_json::to_value),
    };
    let after = change.after_json.as_deref();
    let Some(after) = after.filter(|after| !is_blank(after)) else {
        return now.is_none();
    };
    let Some(Ok(Value::Object(now))) = now else {
        return false;
    };
    let after: Map<String, Value> = json::read(after).unwrap_or_default();
    after.iter().all(|(name, was)| is_same(was, now.get(name)))
}

/// Whether two values are the same, where nothing is as much as an empty text.
fn is_same(one: &Value, other: Option<&Value>) -> bool {
    let filled = |value: Option<&Value>| match value {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) if text.is_empty() => None,
        value => value.cloned(),
    };
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        value => value.to_string(),
    };
    match (filled(Some(one)), filled(other)) {
        (None, None) => true,
        (Some(Value::Number(one)), Some(Value::Number(other))) => {
            Number::as_f64(&one) == Number::as_f64(&other)
        }
        (Some(one), Some(other)) => text(&one) == text(&other),
        _ => false,
    }
}
