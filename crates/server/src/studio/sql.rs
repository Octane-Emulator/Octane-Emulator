//! The shop as SQL, and what somebody would have changed by it.
//!
//! It is not SQL that a database runs, but a few sorts of statement about the pages and offers of both
//! shops, that are read here and make changes like any other.

use serde_json::{Map, Value};

use super::{OfferRecord, PageRecord, Problem, Side, Sort, Stock, json};
use crate::soundboard::trim;

/// What can be said of a page: the column, what it is in a record, and what it holds.
const OF_PAGES: [(&str, &str, Holds); 24] = [
    ("id", "pageId", Holds::Number),
    ("catalog_type", "catalogType", Holds::Text),
    ("parent_id", "parentId", Holds::Number),
    ("caption_save", "captionSave", Holds::Text),
    ("caption", "caption", Holds::Text),
    ("page_layout", "pageLayout", Holds::Text),
    ("icon_color", "iconColor", Holds::Number),
    ("icon_image", "iconImage", Holds::Number),
    ("min_rank", "minRank", Holds::Number),
    ("order_num", "orderNum", Holds::Number),
    ("visible", "visible", Holds::Switch),
    ("enabled", "enabled", Holds::Switch),
    ("club_only", "clubOnly", Holds::Switch),
    ("catalog_mode", "catalogMode", Holds::Text),
    ("vip_only", "vipOnly", Holds::Switch),
    ("page_headline", "pageHeadline", Holds::Text),
    ("page_teaser", "pageTeaser", Holds::Text),
    ("page_special", "pageSpecial", Holds::Text),
    ("page_text1", "pageText1", Holds::Text),
    ("page_text2", "pageText2", Holds::Text),
    ("page_text_details", "pageTextDetails", Holds::Text),
    ("page_text_teaser", "pageTextTeaser", Holds::Text),
    ("room_id", "roomId", Holds::Number),
    ("includes", "includes", Holds::Text),
];

/// The same for an offer.
const OF_OFFERS: [(&str, &str, Holds); 16] = [
    ("id", "offerId", Holds::Number),
    ("catalog_type", "catalogType", Holds::Text),
    ("item_ids", "itemIds", Holds::Text),
    ("page_id", "pageId", Holds::Number),
    ("catalog_name", "catalogName", Holds::Text),
    ("cost_credits", "costCredits", Holds::Number),
    ("cost_points", "costPoints", Holds::Number),
    ("points_type", "pointsType", Holds::Number),
    ("amount", "amount", Holds::Number),
    ("limited_stack", "limitedStack", Holds::Number),
    ("order_number", "orderNumber", Holds::Number),
    ("offer_id", "offerIdClient", Holds::Number),
    ("song_id", "songId", Holds::Number),
    ("extradata", "extradata", Holds::Text),
    ("have_offer", "haveOffer", Holds::Switch),
    ("club_only", "clubOnly", Holds::Switch),
];

/// What may not stand outside of a text.
const FORBIDDEN: [&str; 16] = [
    "SELECT",
    " JOIN ",
    "CALL ",
    "PROCEDURE",
    "FUNCTION",
    "INTO OUTFILE",
    "LOAD_FILE",
    "BEGIN",
    "COMMIT",
    "ROLLBACK",
    "SAVEPOINT",
    "SET @",
    "@@",
    "--",
    "/*",
    "*/",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    Number,
    Switch,
    Text,
}

/// What a statement says of the columns, in its own order. `None` is nothing at all.
type Values = Vec<(String, Option<String>)>;

/// One statement.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Statement {
    Insert(Sort, i32, Values),
    Update(Sort, i32, Values),
    Delete(Sort, i32, Values),
    Clear(Sort),
}

/// All of the shop, written down.
pub(super) fn export(stock: &Stock) -> String {
    let mut text = "-- Catalog Studio restricted SQL export.\n\
        DELETE FROM catalog_items;\n\
        DELETE FROM catalog_pages;\n"
        .to_owned();
    for page in stock.pages.values() {
        write_insert(&mut text, "catalog_pages", &OF_PAGES, page);
    }
    for offer in stock.offers.values() {
        write_insert(&mut text, "catalog_items", &OF_OFFERS, offer);
    }
    text
}

fn write_insert<T: serde::Serialize>(
    to: &mut String,
    table: &str,
    columns: &[(&str, &str, Holds)],
    what: &T,
) {
    let names: Vec<&str> = columns.iter().map(|&(column, ..)| column).collect();
    let what = serde_json::to_value(what).unwrap_or_default();
    let values = columns.iter().map(|&(_, field, _)| match what.get(field) {
        Some(Value::String(text)) => format!("'{}'", text.replace('\'', "''")),
        Some(Value::Bool(is)) => u8::from(*is).to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => "NULL".to_owned(),
    });
    let values: Vec<String> = values.collect();
    let (names, values) = (names.join(", "), values.join(", "));
    to.extend([
        "INSERT INTO ",
        table,
        " (",
        &names,
        ") VALUES (",
        &values,
        ");\n",
    ]);
}

/// What the shop would be after a document.
pub(super) fn applied(stock: &Stock, document: &str) -> Result<Stock, Problem> {
    let statements = statements(document)?;
    if statements.is_empty() {
        return Err(Problem::refused("SQL import contains no statements"));
    }
    let statements: Vec<Statement> = statements
        .iter()
        .map(|statement| parse(statement))
        .collect::<Result<_, _>>()?;
    let mut target = stock.clone();
    for statement in statements {
        run(&mut target, statement)?;
    }
    for offer in target.offers.values() {
        if !target.pages.contains_key(&(offer.side, offer.draft.page)) {
            let message = format!("Offer references a missing page: {}", offer.draft.page);
            return Err(Problem::refused(message));
        }
    }
    Ok(target)
}

fn run(target: &mut Stock, statement: Statement) -> Result<(), Problem> {
    let (sort, id, values, is_new, is_gone) = match statement {
        Statement::Clear(Sort::Page) => {
            target.pages.clear();
            return Ok(());
        }
        Statement::Clear(Sort::Offer) => {
            target.offers.clear();
            return Ok(());
        }
        Statement::Insert(sort, id, values) => (sort, id, values, true, false),
        Statement::Update(sort, id, values) => (sort, id, values, false, false),
        Statement::Delete(sort, id, values) => (sort, id, values, false, true),
    };
    let side = values.iter().find(|(column, _)| column == "catalog_type");
    let side = side
        .and_then(|(_, side)| side.as_deref())
        .unwrap_or("NORMAL");
    let side = crate::shop::Mode::of(side);
    let side = match side {
        crate::shop::Mode::Normal => Some(Side::Normal),
        crate::shop::Mode::Builders => Some(Side::Builders),
        crate::shop::Mode::Both => None,
    };
    let key = side.map(|side| (side, id));
    let now = key.and_then(|key| match sort {
        Sort::Page => target.pages.get(&key).map(serde_json::to_value),
        Sort::Offer => target.offers.get(&key).map(serde_json::to_value),
    });
    let what = match sort {
        Sort::Page => "page",
        Sort::Offer => "offer",
    };
    if is_new && now.is_some() {
        return Err(Problem::refused(format!(
            "Catalog {what} already exists: {id}"
        )));
    }
    if !is_new && now.is_none() {
        return Err(Problem::refused(format!("Catalog {what} not found: {id}")));
    }
    let Some(key) = key else {
        return Err(Problem::refused("A catalog row is in one of the catalogs"));
    };
    if is_gone {
        match sort {
            Sort::Page => drop(target.pages.remove(&key)),
            Sort::Offer => drop(target.offers.remove(&key)),
        }
        return Ok(());
    }
    let mut fields = match now {
        Some(Ok(Value::Object(fields))) => fields,
        _ => Map::new(),
    };
    fill(&mut fields, sort, values)?;
    let record = Value::Object(fields);
    let unreadable = |error: serde_json::Error| Problem::refused(error.to_string());
    match sort {
        Sort::Page => {
            let page: PageRecord = serde_json::from_value(record).map_err(unreadable)?;
            if page.draft.min_rank < 0 {
                return Err(Problem::refused("Minimum rank cannot be negative"));
            }
            target.pages.insert(key, page);
        }
        Sort::Offer => {
            let offer: OfferRecord = serde_json::from_value(record).map_err(unreadable)?;
            target.offers.insert(key, offer);
        }
    }
    Ok(())
}

const fn columns(sort: Sort) -> &'static [(&'static str, &'static str, Holds)] {
    match sort {
        Sort::Page => &OF_PAGES,
        Sort::Offer => &OF_OFFERS,
    }
}

fn fill(fields: &mut Map<String, Value>, sort: Sort, values: Values) -> Result<(), Problem> {
    for (column, value) in values {
        let known = columns(sort).iter().find(|(name, ..)| *name == column);
        let Some(&(_, field, holds)) = known else {
            continue;
        };
        let value = match (value, holds) {
            (Some(value), Holds::Number) => {
                let number: i32 = value
                    .parse()
                    .map_err(|_| Problem::refused(format!("For input string: \"{value}\"")))?;
                number.into()
            }
            (Some(value), Holds::Switch) => (value != "0").into(),
            (Some(value), Holds::Text) => value.into(),
            (None, _) => Value::Null,
        };
        fields.insert(field.to_owned(), value);
    }
    Ok(())
}

/// Cuts a document into its statements, without what is only for people.
fn statements(document: &str) -> Result<Vec<String>, Problem> {
    let mut all = Vec::new();
    let mut now = String::new();
    let mut signs = document.chars().peekable();
    let unended = || Problem::refused("Unterminated SQL string or comment");
    let mut end = |now: &mut String| {
        let statement = trim(now).to_owned();
        now.clear();
        if !statement.is_empty() {
            all.push(statement);
        }
    };
    while let Some(sign) = signs.next() {
        match (sign, signs.peek()) {
            ('\'', _) => {
                now.push(sign);
                loop {
                    let sign = signs.next().ok_or_else(unended)?;
                    now.push(sign);
                    match (sign, signs.peek()) {
                        ('\\', Some(_)) | ('\'', Some('\'')) => now.extend(signs.next()),
                        ('\'', _) => break,
                        _ => {}
                    }
                }
            }
            ('-', Some('-')) => {
                if signs.any(|sign| matches!(sign, '\n' | '\r')) {
                    now.push(' ');
                }
            }
            ('/', Some('*')) => {
                signs.next();
                if signs.peek() == Some(&'!') {
                    return Err(Problem::refused("Executable SQL comments are forbidden"));
                }
                loop {
                    let sign = signs.next().ok_or_else(unended)?;
                    if sign == '*' && signs.next_if_eq(&'/').is_some() {
                        break;
                    }
                }
                now.push(' ');
            }
            (';', _) => end(&mut now),
            _ => now.push(sign),
        }
    }
    end(&mut now);
    Ok(all)
}

/// Reads on in a statement.
struct Words<'a>(&'a str);

const fn is_space(sign: char) -> bool {
    matches!(sign, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

impl<'a> Words<'a> {
    /// Goes past blanks, and says whether there were any.
    fn space(&mut self) -> bool {
        let rest = self.0.trim_start_matches(is_space);
        let was = rest.len() < self.0.len();
        self.0 = rest;
        was
    }

    /// Goes past a word, whatever its case.
    fn word(&mut self, word: &str) -> Option<()> {
        let front = self.0.get(..word.len())?;
        if !front.eq_ignore_ascii_case(word) {
            return None;
        }
        self.0 = self.0.get(word.len()..)?;
        Some(())
    }

    /// The same for a word with blanks before it.
    fn spaced(&mut self, word: &str) -> Option<()> {
        self.space().then_some(())?;
        self.word(word)
    }

    fn table(&mut self) -> Option<Sort> {
        self.space().then_some(())?;
        if self.word("catalog_pages").is_some() {
            return Some(Sort::Page);
        }
        self.word("catalog_items").map(|()| Sort::Offer)
    }

    /// Goes past as long as signs are of a sort, of which there has to be one.
    fn while_is(&mut self, is: impl Fn(char) -> bool) -> Option<&'a str> {
        let end = self.0.find(|sign| !is(sign)).unwrap_or(self.0.len());
        let (front, rest) = self.0.split_at_checked(end)?;
        self.0 = rest;
        (!front.is_empty()).then_some(front)
    }

    /// Reads which one it is about, up to the end.
    fn target(mut self) -> Option<(&'a str, Option<&'a str>)> {
        self.word("WHERE")?;
        self.spaced("id")?;
        self.space();
        self.word("=")?;
        self.space();
        let id = self.while_is(|sign| sign.is_ascii_digit())?;
        let is_apart = self.space();
        if self.0.is_empty() {
            return Some((id, None));
        }
        is_apart.then_some(())?;
        self.word("AND")?;
        self.spaced("catalog_type")?;
        self.space();
        self.word("=")?;
        self.space();
        let side = if let Some(quoted) = self.0.strip_prefix('\'') {
            let end = quoted.find('\'')?.saturating_add(2);
            let (side, rest) = self.0.split_at_checked(end)?;
            self.0 = rest;
            side
        } else {
            self.while_is(|sign| sign.is_ascii_alphabetic() || sign == '_')?
        };
        self.space();
        self.0.is_empty().then_some((id, Some(side)))
    }
}

fn parse(statement: &str) -> Result<Statement, Problem> {
    let outside = outside_texts(statement).to_uppercase();
    if let Some(word) = FORBIDDEN.iter().find(|word| outside.contains(**word)) {
        let message = format!("Forbidden SQL construct: {}", trim(word));
        return Err(Problem::refused(message));
    }
    if let Some((sort, names, values)) = as_insert(statement) {
        return insert(sort, names, values);
    }
    if let Some((sort, said, target)) = as_update(statement) {
        return update(sort, said, target);
    }
    if let Some((sort, target)) = as_delete(statement) {
        let Some((id, side)) = target else {
            return Ok(Statement::Clear(sort));
        };
        let mut values = Vec::new();
        if let Some(side) = side {
            let side = literal(side)?;
            if side.is_none() {
                return Err(Problem::refused("A row is not in no catalog"));
            }
            values.push(("catalog_type".to_owned(), side));
        }
        return Ok(Statement::Delete(sort, whole(id)?, values));
    }
    Err(Problem::refused(
        "Only restricted INSERT, UPDATE and DELETE are supported",
    ))
}

fn as_insert(statement: &str) -> Option<(Sort, &str, &str)> {
    let mut words = Words(statement);
    words.word("INSERT")?;
    words.spaced("INTO")?;
    let sort = words.table()?;
    words.space();
    words.word("(")?;
    let (names, rest) = words.0.split_once(')')?;
    words.0 = rest;
    words.space();
    words.word("VALUES")?;
    words.space();
    words.word("(")?;
    Some((sort, names, words.0.strip_suffix(')')?))
}

type Target<'a> = (&'a str, Option<&'a str>);

fn as_update(statement: &str) -> Option<(Sort, &str, Target<'_>)> {
    let mut words = Words(statement);
    words.word("UPDATE")?;
    let sort = words.table()?;
    words.spaced("SET")?;
    words.space().then_some(())?;
    let said = words.0;
    // The last one that has nothing but a number after it is meant.
    let upper = said.to_ascii_uppercase();
    let mut wheres = upper.rmatch_indices("WHERE");
    wheres.find_map(|(at, _)| {
        let (front, back) = said.split_at_checked(at)?;
        let is_apart = front.ends_with(is_space) && !front.trim_matches(is_space).is_empty();
        let target = is_apart.then(|| Words(back).target())??;
        Some((sort, front, target))
    })
}

fn as_delete(statement: &str) -> Option<(Sort, Option<Target<'_>>)> {
    let mut words = Words(statement);
    words.word("DELETE")?;
    words.spaced("FROM")?;
    let sort = words.table()?;
    let is_apart = words.space();
    if words.0.is_empty() {
        return Some((sort, None));
    }
    Some((sort, Some(is_apart.then(|| words.target())??)))
}

fn insert(sort: Sort, names: &str, values: &str) -> Result<Statement, Problem> {
    let (names, literals) = (parts(names)?, parts(values)?);
    if names.len() != literals.len() {
        return Err(Problem::refused("INSERT column/value count differs"));
    }
    let mut values = Vec::new();
    for (name, value) in names.iter().zip(&literals) {
        add(&mut values, column(sort, name)?, literal(value)?)?;
    }
    let id = values.iter().find(|(column, _)| column == "id");
    let id = id.and_then(|(_, id)| id.as_deref());
    let id = id.filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()));
    let id = id.and_then(|id| id.parse().ok()).filter(|&id: &i32| id > 0);
    let id = id.ok_or_else(|| Problem::refused("INSERT requires one positive stable ID"))?;
    Ok(Statement::Insert(sort, id, values))
}

fn update(sort: Sort, said: &str, (id, side): Target<'_>) -> Result<Statement, Problem> {
    let mut values = Vec::new();
    for part in parts(said)? {
        let mut is_quoted = false;
        let equals = part.char_indices().find(|&(_, sign)| {
            is_quoted ^= sign == '\'';
            sign == '=' && !is_quoted
        });
        let equals = equals.map(|(at, _)| at).filter(|&at| at > 0);
        let halves = equals.and_then(|at| part.split_at_checked(at));
        let (name, value) = halves.ok_or_else(|| Problem::refused("Invalid SQL assignment"))?;
        let name = column(sort, name)?;
        if name == "id" {
            return Err(Problem::refused("Stable IDs cannot be updated"));
        }
        add(
            &mut values,
            name,
            literal(value.get(1..).unwrap_or_default())?,
        )?;
    }
    if let Some(side) = side {
        values.retain(|(column, _)| column != "catalog_type");
        values.push(("catalog_type".to_owned(), literal(side)?));
    }
    Ok(Statement::Update(sort, whole(id)?, values))
}

/// A number after what a statement is about.
fn whole(id: &str) -> Result<i32, Problem> {
    let id = id.parse().ok().filter(|&id: &i32| id > 0);
    id.ok_or_else(|| Problem::refused("UPDATE and DELETE require one positive ID"))
}

fn add(values: &mut Values, column: String, value: Option<String>) -> Result<(), Problem> {
    let was = values.iter_mut().find(|(name, _)| *name == column);
    match was {
        // That there was nothing before is not noticed.
        Some((_, was @ None)) => *was = value,
        Some(_) => return Err(Problem::refused(format!("Duplicate SQL column: {column}"))),
        None => values.push((column, value)),
    }
    Ok(())
}

fn column(sort: Sort, name: &str) -> Result<String, Problem> {
    let name = trim(name).replace('`', "").to_lowercase();
    let is_good = name.starts_with(|sign: char| sign.is_ascii_lowercase() || sign == '_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !is_good {
        return Err(Problem::refused("Invalid SQL identifier"));
    }
    if columns(sort).iter().all(|(column, ..)| *column != name) {
        return Err(Problem::refused(format!("Column is not allowed: {name}")));
    }
    Ok(name)
}

fn literal(text: &str) -> Result<Option<String>, Problem> {
    let text = trim(text);
    if text.eq_ignore_ascii_case("NULL") {
        return Ok(None);
    }
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(Some(text.to_owned()));
    }
    let inner = text
        .strip_prefix('\'')
        .and_then(|text| text.strip_suffix('\''));
    inner.map_or_else(
        || {
            Err(Problem::refused(
                "Only integer, string and NULL SQL literals are supported",
            ))
        },
        |inner| Ok(Some(inner.replace("''", "'"))),
    )
}

/// Cuts at every comma outside of a text.
fn parts(text: &str) -> Result<Vec<String>, Problem> {
    let mut parts = Vec::new();
    let mut now = String::new();
    let mut is_quoted = false;
    let mut signs = text.chars().peekable();
    while let Some(sign) = signs.next() {
        if sign == ',' && !is_quoted {
            parts.push(trim(&now).to_owned());
            now.clear();
            continue;
        }
        now.push(sign);
        if sign == '\'' {
            if is_quoted && signs.peek() == Some(&'\'') {
                now.extend(signs.next());
            } else {
                is_quoted = !is_quoted;
            }
        }
    }
    if is_quoted {
        return Err(Problem::refused("Unterminated SQL literal"));
    }
    parts.push(trim(&now).to_owned());
    Ok(parts)
}

/// A statement with blanks for every sign of a text in it.
fn outside_texts(statement: &str) -> String {
    let mut outside = String::with_capacity(statement.len());
    let mut is_quoted = false;
    let mut signs = statement.chars().peekable();
    while let Some(sign) = signs.next() {
        if !is_quoted {
            is_quoted = sign == '\'';
            outside.push(if is_quoted { ' ' } else { sign });
            continue;
        }
        outside.push(' ');
        match (sign, signs.peek()) {
            ('\\', Some(_)) | ('\'', Some('\'')) => {
                signs.next();
                outside.push(' ');
            }
            ('\'', _) => is_quoted = false,
            _ => {}
        }
    }
    outside
}

/// The names of what differs between two records, in the order of the alphabet.
pub(super) fn differing(before: Option<&str>, after: Option<&str>) -> Vec<String> {
    let fields = |text: Option<&str>| -> Map<String, Value> {
        text.and_then(|text| json::read(text).ok())
            .unwrap_or_default()
    };
    let (before, after) = (fields(before), fields(after));
    let mut names: Vec<String> = before.keys().chain(after.keys()).cloned().collect();
    names.sort();
    names.dedup();
    names.retain(|name| before.get(name) != after.get(name));
    names
}
