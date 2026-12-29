//! What somebody is told of a blueprint they have built, or would like to: every box on it and what becomes of that, as JSON.

use polaris_game::furniture::wired::DrawnBox;
use polaris_game::{Appraisal, Construction, Fate, Finding, ItemId};
use serde::Serialize;

use super::Status;

/// How long it can be: it is one text in a packet.
const LONGEST: usize = 60_000;

/// All of it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    confirmed: bool,
    status: i32,
    anchor_x: i32,
    anchor_y: i32,
    total: usize,
    configured: usize,
    placed: usize,
    missing: usize,
    refused: usize,
    entries: Vec<Entry<'a>>,
}

/// One box.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry<'a> {
    index: usize,
    r#type: &'a str,
    holder: &'a str,
    x: i32,
    y: i32,
    status: i32,
    item_id: i32,
    reason: &'a str,
}

/// The client's number for what becomes of a box.
const fn number(fate: Fate) -> i32 {
    match fate {
        Fate::Set => 1,
        Fate::Put => 2,
        Fate::Missing => 3,
        Fate::Refused => 4,
        Fate::Blocked => 5,
        Fate::NotCopied => 6,
        Fate::LeftAlone => 7,
    }
}

impl<'a> Entry<'a> {
    fn of(index: usize, drawn: &'a DrawnBox, finding: &'a Finding) -> Self {
        Self {
            index,
            r#type: &drawn.name,
            holder: &drawn.family,
            x: finding.at.0,
            y: finding.at.1,
            status: number(finding.fate),
            item_id: finding.item.map_or(0, ItemId::get),
            reason: &finding.why,
        }
    }
}

/// What has become of a blueprint, or would.
#[must_use]
pub fn report(construction: &Construction, appraisal: &Appraisal) -> String {
    let findings = &appraisal.findings;
    let count = |fates: &[Fate]| {
        let findings = findings.iter();
        findings.filter(|found| fates.contains(&found.fate)).count()
    };
    let boxes = construction.blueprint.boxes.iter().zip(findings);
    let entries = (0..).zip(boxes);
    let mut report = Report {
        confirmed: construction.is_meant,
        status: Status::Done.number(),
        anchor_x: appraisal.corner.0,
        anchor_y: appraisal.corner.1,
        total: findings.len(),
        configured: count(&[Fate::Set, Fate::LeftAlone]),
        placed: count(&[Fate::Put]),
        missing: count(&[Fate::Missing]),
        refused: count(&[Fate::Refused, Fate::Blocked, Fate::NotCopied]),
        entries: entries
            .map(|(index, (drawn, finding))| Entry::of(index, drawn, finding))
            .collect(),
    };
    let mut text = written(&report);
    if text.len() > LONGEST {
        // First it is not said why any more, and then only of the first boxes what becomes of them.
        for entry in &mut report.entries {
            entry.reason = "";
        }
        text = written(&report);
    }
    while text.len() > LONGEST && !report.entries.is_empty() {
        report.entries.truncate(report.entries.len() >> 1);
        text = written(&report);
    }
    text
}

/// The same for a code of which nothing has come at all.
#[must_use]
pub fn refusal(why: Status, is_meant: bool) -> String {
    written(&Report {
        confirmed: is_meant,
        status: why.number(),
        ..Report::default()
    })
}

/// Something as JSON the way the emulator writes it, which does not trust two signs that end a line for some.
pub(super) fn written(what: &impl Serialize) -> String {
    let text = serde_json::to_string(what).unwrap_or_default();
    text.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
