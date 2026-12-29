//! What comes of a request in the room it is about.
//!
//! All of this is done by the room in one go, so that nobody comes in or goes halfway through. The room does not know what
//! people are called who are not there: an answer says whose names are missing, and they are put in once that has been looked
//! up.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use jiff::Timestamp;
use polaris_game::furniture::wired::Holder;
use polaris_game::{Held, WebRoom, WebSort, WebVariable};
use serde::Serialize;

use super::Request;
use super::json::{Fields, Object, Value};
use super::refusal::Refusal;
use super::route::{Endpoint, id, is_name, sort};

/// How many there are on a page unless somebody says so, and how many pages they can ask for.
const USUAL_PAGE: usize = 50;
const MOST_PAGES: usize = 1_000_000;

/// How long the name of one of several things can be that are wanted at once, and that of somebody who is looked for.
const LONGEST_NAME: usize = 64;

/// What a program is told of a variable something has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Stored {
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    creation_time: String,
    update_time: String,
}

/// A moment the way programs write it.
fn moment(seconds: i32) -> String {
    let at = Timestamp::from_second(seconds.max(0).into()).unwrap_or(Timestamp::UNIX_EPOCH);
    at.to_string()
}

impl From<Held> for Stored {
    fn from(held: Held) -> Self {
        Self {
            value: held.number.map(|number| number.to_string()),
            creation_time: moment(held.since),
            update_time: moment(held.changed),
        }
    }
}

/// Something that has variables, as an answer names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Named {
    id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unique_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Item {
    #[serde(flatten)]
    who: Named,
    #[serde(flatten)]
    stored: Stored,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Definition {
    name: String,
    scope: &'static str,
    has_value: bool,
    text_connected: bool,
}

/// What came of one of several things.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Outcome {
    op_id: Option<String>,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<Stored>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Wrong>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Wrong {
    code: &'static str,
    message: &'static str,
}

/// What a program is told that has asked for something it may.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(super) enum Answer {
    Names {
        users: Vec<String>,
        furni: Vec<String>,
        global: Vec<String>,
    },
    Definitions {
        variables: Vec<Definition>,
    },
    One(Stored),
    /// There is nothing to say but that it is done.
    Done,
    Holders {
        items: Vec<Item>,
        page: usize,
        size: usize,
    },
    Count {
        count: usize,
    },
    Cleared {
        deleted: Fields<usize>,
    },
    Batch {
        results: Vec<Outcome>,
    },
    /// All that something has, which comes first and goes by what it is.
    Profile(Box<Profile>),
    /// The same of the room.
    Globals {
        variables: Fields<Stored>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Profile {
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<Named>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pet: Option<Named>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bot: Option<Named>,
    #[serde(skip_serializing_if = "Option::is_none")]
    furni: Option<Named>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wall_item: Option<Named>,
    variables: Fields<Stored>,
}

impl Answer {
    /// Everybody in it, of whom some may have no name yet.
    fn people(&mut self) -> Vec<&mut Named> {
        let mut people = match self {
            Self::Holders { items, .. } => items.iter_mut().map(|item| &mut item.who).collect(),
            Self::Profile(profile) => profile.user.iter_mut().collect(),
            _ => Vec::new(),
        };
        people.retain(|named| named.unique_id.is_some() && named.name.is_none());
        people
    }

    /// The people in it whose names the room does not know.
    pub(super) fn strangers(&mut self) -> Vec<i32> {
        self.people().iter().map(|named| named.id).collect()
    }

    /// Puts in what they are called. Somebody who is nobody goes without a name.
    pub(super) fn introduce(&mut self, names: &BTreeMap<i32, String>) {
        for named in self.people() {
            let name = names.get(&named.id).filter(|name| !name.is_empty());
            named.name = name.cloned();
        }
    }
}

/// What comes of a request in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Work {
    Answer(Answer),
    /// It has to be known first who is called this.
    WhoIs(String),
}

/// Who is called what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Lookup {
    /// Nobody has looked yet.
    #[default]
    Open,
    Somebody(i32),
    Nobody,
}

/// What is to become of a number.
#[derive(Debug, Clone, Copy)]
enum Change {
    To(i32),
    By(i32),
}

impl Change {
    fn of(self, before: Option<i32>) -> Result<i32, Refusal> {
        match self {
            Self::To(number) => Ok(number),
            Self::By(more) => {
                let sum = before.unwrap_or_default().checked_add(more);
                sum.ok_or(Refusal::Value)
            }
        }
    }
}

/// What a request is about in the room, and the room.
pub(super) struct Worker<'a> {
    pub(super) room: &'a mut dyn WebRoom,
    pub(super) request: &'a Request,
    pub(super) variables: Vec<WebVariable>,
    /// Whether the key is good for changing things.
    pub(super) may_write: bool,
}

/// Something of some sort, and nothing at all if it is of one there is none of.
type Target = (Option<WebSort>, i32);

impl Worker<'_> {
    /// Does what was asked for. `found` is who is called what they have said, once that is known.
    pub(super) fn work(&mut self, found: Lookup) -> Result<Work, Refusal> {
        let subject = &self.request.subject;
        let target = (subject.sort, subject.number);
        let answer = match self.request.route.endpoint {
            Endpoint::Names => self.names(),
            Endpoint::Definitions => self.definitions(),
            Endpoint::Get => self.get(target)?,
            Endpoint::Put => self.put(target)?,
            Endpoint::Patch => self.patch(target)?,
            Endpoint::Delete => self.delete(target)?,
            Endpoint::Holders => self.holders()?,
            Endpoint::Count => self.count()?,
            Endpoint::Clear => self.clear()?,
            Endpoint::Batch => self.batch()?,
            Endpoint::GetGlobal => {
                let variable = self.global()?;
                Answer::One(self.room.value_for_room(&variable).into())
            }
            Endpoint::PatchGlobal => self.patch_global()?,
            Endpoint::FindProfile => return self.find_profile(found),
            Endpoint::GetProfile => {
                self.require(target)?;
                self.profile(target)
            }
            Endpoint::PatchProfile => self.patch_profile(target)?,
            Endpoint::DeleteProfile => self.delete_profile(target)?,
            Endpoint::GetGlobals => self.globals(),
            Endpoint::PatchGlobals => self.patch_globals()?,
            Endpoint::Document | Endpoint::Page => return Err(Refusal::Trouble),
        };
        Ok(Work::Answer(answer))
    }

    fn names(&self) -> Answer {
        let of = |holder| {
            let own = self.variables.iter().filter(|own| own.holder == holder);
            own.map(|own| own.name.clone()).collect()
        };
        Answer::Names {
            users: of(Holder::User),
            furni: of(Holder::Furni),
            global: of(Holder::Room),
        }
    }

    fn definitions(&self) -> Answer {
        let variables = self.variables.iter().map(|variable| Definition {
            name: variable.name.clone(),
            scope: match variable.holder {
                Holder::Furni => "furni",
                Holder::Room => "global",
                Holder::User | Holder::Context => "user",
            },
            has_value: variable.has_number,
            text_connected: variable.has_names,
        });
        Answer::Definitions {
            variables: variables.collect(),
        }
    }

    /// A variable by its name.
    fn variable(&self, holder: Holder, name: &str) -> Result<WebVariable, Refusal> {
        let mut own = self.variables.iter();
        let found = own.find(|own| own.holder == holder && own.name == name);
        found.cloned().ok_or(Refusal::NotFound)
    }

    /// The one that was asked for.
    fn own(&self) -> Result<WebVariable, Refusal> {
        let subject = &self.request.subject;
        self.variable(subject.holder, &subject.variable)
    }

    fn global(&self) -> Result<WebVariable, Refusal> {
        self.variable(Holder::Room, &self.request.subject.variable)
    }

    fn body(&self) -> Result<Object, Refusal> {
        Object::read(&self.request.body)
    }

    /// Whether something is there that could have a variable.
    fn require(&self, (sort, number): Target) -> Result<(), Refusal> {
        match sort {
            Some(sort) if self.room.knows(sort, number) => Ok(()),
            Some(WebSort::Users) => Err(Refusal::NotTakingPart),
            _ => Err(Refusal::NoEntity),
        }
    }

    fn held(&self, variable: &WebVariable, (sort, number): Target) -> Option<Held> {
        self.room.value_of(variable, sort?, number)
    }

    fn had(&self, variable: &WebVariable, target: Target) -> Result<Held, Refusal> {
        self.held(variable, target).ok_or(Refusal::NotFound)
    }

    /// So much is going to be changed.
    fn writes(&self, times: usize) -> Result<(), Refusal> {
        let Request {
            limits, care, now, ..
        } = self.request;
        limits.write(self.request.subject.room, times, care, *now)
    }

    fn get(&self, target: Target) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        self.require(target)?;
        Ok(Answer::One(self.had(&variable, target)?.into()))
    }

    fn put(&mut self, target: Target) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        let body = self.body()?;
        body.only(&["value"])?;
        let value = given(&body)?;
        check(&variable, value.is_some())?;
        self.require(target)?;
        self.writes(1)?;
        Ok(Answer::One(self.give(&variable, target, value)?))
    }

    fn give(
        &mut self,
        variable: &WebVariable,
        target: Target,
        value: Option<i32>,
    ) -> Result<Stored, Refusal> {
        if let (Some(sort), number) = target {
            self.room.give(variable, sort, number, value);
        }
        let held = self.held(variable, target).ok_or(Refusal::Conflict)?;
        Ok(held.into())
    }

    fn patch(&mut self, target: Target) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        let change = change(&self.body()?, &variable, true)?;
        self.require(target)?;
        self.had(&variable, target)?;
        self.writes(usize::from(change.is_some()))?;
        Ok(Answer::One(self.change(&variable, target, change)?))
    }

    /// Changes the number of a variable something has. One that is no number stays as it is.
    fn change(
        &mut self,
        variable: &WebVariable,
        target: Target,
        change: Option<Change>,
    ) -> Result<Stored, Refusal> {
        let before = self.had(variable, target)?;
        if let (Some(change), (Some(sort), number)) = (change, target) {
            let value = change.of(before.number)?;
            self.room.change(variable, sort, number, value);
        }
        Ok(self.had(variable, target)?.into())
    }

    fn delete(&mut self, target: Target) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        self.require(target)?;
        self.had(&variable, target)?;
        self.writes(1)?;
        self.remove(&variable, target);
        Ok(Answer::Done)
    }

    fn remove(&mut self, variable: &WebVariable, target: Target) {
        if let (Some(sort), number) = target {
            self.room.remove(variable, sort, number);
        }
    }

    /// Something that has variables, as it is named. The room only knows the names of people who are there.
    fn named(&self, (sort, number): Target) -> Named {
        let is_somebody = sort.filter(|sort| sort.holder() == Holder::User);
        Named {
            id: number,
            name: is_somebody.and_then(|sort| self.room.name_of(sort, number)),
            unique_id: (sort == Some(WebSort::Users)).then(|| number.to_string()),
        }
    }

    fn holders(&self) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        let most = self.request.care.longest_page;
        let page = from_one(self.request.query("page"), 1, MOST_PAGES)?;
        let size = self.either("size", "pageSize")?;
        let size = from_one(size, USUAL_PAGE.min(most), most)?;
        let order = self.order()?;
        let is_falling = match self.either("order_dir", "order")? {
            None | Some("asc") => false,
            Some("desc") => true,
            Some(_) => return Err(Refusal::Request),
        };
        let sort = self.request.subject.sort;
        let mut holders = sort.map_or_else(Vec::new, |sort| self.room.holders(&variable, sort));
        holders.sort_by(|one, other| {
            let ordering = order(&one.1, &other.1).then(one.0.cmp(&other.0));
            if is_falling {
                ordering.reverse()
            } else {
                ordering
            }
        });
        let before = (page - 1).saturating_mul(size);
        let shown = holders.into_iter().skip(before).take(size);
        let items = shown.map(|(number, held)| Item {
            who: self.named((sort, number)),
            stored: held.into(),
        });
        Ok(Answer::Holders {
            items: items.collect(),
            page,
            size,
        })
    }

    /// What goes by one of two names after the `?`, of which only one can be there.
    fn either(&self, name: &str, older: &str) -> Result<Option<&str>, Refusal> {
        match (self.request.query(name), self.request.query(older)) {
            (Some(_), Some(_)) => Err(Refusal::Request),
            (said, older) => Ok(said.or(older)),
        }
    }

    /// What a page goes by before the number of each.
    fn order(&self) -> Result<fn(&Held, &Held) -> Ordering, Refusal> {
        let by_nothing: fn(&Held, &Held) -> Ordering = |_, _| Ordering::Equal;
        let by_number: fn(&Held, &Held) -> Ordering = |one, other| one.number.cmp(&other.number);
        match (self.request.query("order_by"), self.request.query("sort")) {
            (Some("value"), None) | (None, Some("value")) => Ok(by_number),
            (Some("creation_time"), None) => Ok(|one, other| one.since.cmp(&other.since)),
            (Some("update_time"), None) => Ok(|one, other| one.changed.cmp(&other.changed)),
            (None, None | Some("entityId")) => Ok(by_nothing),
            _ => Err(Refusal::Request),
        }
    }

    fn count(&self) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        let sort = self.request.subject.sort;
        let holders = sort.map(|sort| self.room.holders(&variable, sort));
        Ok(Answer::Count {
            count: holders.map_or(0, |holders| holders.len()),
        })
    }

    fn clear(&mut self) -> Result<Answer, Refusal> {
        let body = self.body()?;
        body.only(&["variables", "names"])?;
        let names = match (body.get("variables"), body.get("names")) {
            (Some(_), Some(_)) => return Err(Refusal::Request),
            (Some(names), None) | (None, Some(names)) => names.list()?,
            (None, None) => return Err(Refusal::NothingToClear),
        };
        if names.is_empty() {
            return Err(Refusal::NothingToClear);
        }
        if names.len() > self.request.care.most_cleared {
            return Err(Refusal::TooMuchToClear);
        }
        let mut variables: Vec<WebVariable> = Vec::with_capacity(names.len());
        for name in names {
            let name = name.text().unwrap_or_default();
            let found = self.variables.iter().find(|own| own.name == name);
            let found = found.ok_or(Refusal::NoneToClear)?;
            if variables.iter().any(|other| other.name == name) {
                return Err(Refusal::Request);
            }
            variables.push(found.clone());
        }
        self.writes(variables.len())?;
        let Request { limits, now, .. } = self.request;
        limits.clear(self.request.subject.room, *now)?;
        let deleted = variables.into_iter().map(|variable| {
            let count = self.room.clear(&variable);
            (variable.name, count)
        });
        Ok(Answer::Cleared {
            deleted: Fields(deleted.collect()),
        })
    }

    fn patch_global(&mut self) -> Result<Answer, Refusal> {
        let variable = self.global()?;
        let change = change(&self.body()?, &variable, false)?;
        let before = self.room.value_for_room(&variable).number;
        let value = change.map(|change| change.of(before)).transpose()?;
        self.writes(1)?;
        if let Some(value) = value {
            self.room.change_for_room(&variable, value);
        }
        Ok(Answer::One(self.room.value_for_room(&variable).into()))
    }

    fn find_profile(&self, found: Lookup) -> Result<Work, Refusal> {
        let user = match (self.request.query("name"), self.request.query("unique_id")) {
            (Some(name), None) => {
                if !(1..=LONGEST_NAME).contains(&name.encode_utf16().count()) {
                    return Err(Refusal::Request);
                }
                match found {
                    Lookup::Open => return Ok(Work::WhoIs(name.to_owned())),
                    Lookup::Somebody(user) => Some(user),
                    Lookup::Nobody => None,
                }
            }
            (None, Some(number)) => id(number),
            _ => return Err(Refusal::Request),
        };
        let target = (Some(WebSort::Users), user.ok_or(Refusal::NoEntity)?);
        self.require(target)?;
        Ok(Work::Answer(self.profile(target)))
    }

    /// The variables something can have.
    fn possible(&self, (sort, _): Target) -> Vec<WebVariable> {
        let own = self.variables.iter();
        let own = own.filter(|own| Some(own.holder) == sort.map(WebSort::holder));
        own.cloned().collect()
    }

    fn profile(&self, target: Target) -> Answer {
        let possible = self.possible(target).into_iter();
        let held = possible.filter_map(|variable| {
            let held = self.held(&variable, target)?;
            Some((variable.name, held.into()))
        });
        let variables = Fields(held.collect());
        let who = |sort| (target.0 == Some(sort)).then(|| self.named(target));
        Answer::Profile(Box::new(Profile {
            user: who(WebSort::Users),
            pet: who(WebSort::Pets),
            bot: who(WebSort::Bots),
            furni: who(WebSort::Floor),
            wall_item: who(WebSort::Wall),
            variables,
        }))
    }

    /// What is to become of several variables: a number, nothing if they are to be taken, or that they are to be had if they
    /// are no numbers.
    fn changes(&self, holder: Holder) -> Result<Vec<(WebVariable, Value)>, Refusal> {
        let body = self.body()?;
        body.only(&["variables"])?;
        let wanted = body.get("variables").ok_or(Refusal::Request)?.object()?;
        let wanted = wanted.fields();
        if !(1..=self.request.care.most_at_once).contains(&wanted.len()) {
            return Err(Refusal::Request);
        }
        let changes = wanted.iter().map(|(name, value)| {
            let is_one = is_name(name);
            let variable = self.variable(holder, name).ok();
            let variable = variable.filter(|_| is_one).ok_or(Refusal::NotFound)?;
            let is_for_one = holder != Holder::Room;
            let value = match value {
                Value::Number(None) => return Err(Refusal::Value),
                Value::Number(_) | Value::Text(_) => {
                    // A text that is no number at all is wrong whatever the variable is.
                    let number = value.number().ok_or(Refusal::Value)?;
                    check(&variable, true)?;
                    Value::Number(Some(number))
                }
                Value::Nothing if is_for_one => Value::Nothing,
                Value::Sign(true) if is_for_one => {
                    check(&variable, false)?;
                    Value::Sign(true)
                }
                _ => return Err(Refusal::Value),
            };
            Ok((variable, value))
        });
        changes.collect()
    }

    fn patch_profile(&mut self, target: Target) -> Result<Answer, Refusal> {
        let changes = self.changes(self.request.subject.holder)?;
        self.require(target)?;
        self.writes(changes.len())?;
        let (Some(sort), number) = target else {
            return Err(Refusal::NoEntity);
        };
        for (variable, value) in changes {
            let has_it = self.held(&variable, target).is_some();
            match value {
                Value::Number(value) => self.room.give(&variable, sort, number, value),
                Value::Nothing if has_it => self.room.remove(&variable, sort, number),
                Value::Sign(_) if !has_it => self.room.give(&variable, sort, number, None),
                _ => {}
            }
        }
        Ok(self.profile(target))
    }

    fn delete_profile(&mut self, target: Target) -> Result<Answer, Refusal> {
        self.require(target)?;
        let mut held = self.possible(target);
        held.retain(|variable| self.held(variable, target).is_some());
        self.writes(held.len())?;
        for variable in &held {
            self.remove(variable, target);
        }
        Ok(Answer::Done)
    }

    fn globals(&self) -> Answer {
        let own = self.variables.iter();
        let own = own.filter(|own| own.holder == Holder::Room);
        let own = own.map(|own| (own.name.clone(), self.room.value_for_room(own).into()));
        Answer::Globals {
            variables: Fields(own.collect()),
        }
    }

    fn patch_globals(&mut self) -> Result<Answer, Refusal> {
        let changes = self.changes(Holder::Room)?;
        self.writes(changes.len())?;
        for (variable, value) in changes {
            if let Value::Number(Some(value)) = value {
                self.room.change_for_room(&variable, value);
            }
        }
        Ok(self.globals())
    }

    fn batch(&mut self) -> Result<Answer, Refusal> {
        let variable = self.own()?;
        let body = self.body()?;
        body.only(&["requests", "operations"])?;
        let (wanted, is_older) = match (body.get("requests"), body.get("operations")) {
            (Some(_), Some(_)) => return Err(Refusal::Request),
            (Some(wanted), None) => (wanted, false),
            (None, Some(wanted)) => (wanted, true),
            (None, None) => return Err(Refusal::NothingAtOnce),
        };
        let wanted = wanted.list()?;
        if wanted.is_empty() {
            return Err(Refusal::NothingAtOnce);
        }
        if wanted.len() > self.request.care.most_at_once {
            return Err(Refusal::TooMuchAtOnce);
        }
        let holder = self.request.subject.holder;
        let steps = wanted.iter().map(|wanted| {
            let wanted = wanted.object()?;
            if is_older {
                Step::read_older(wanted, holder)
            } else {
                Step::read(wanted, holder)
            }
        });
        let steps: Vec<Step> = steps.collect::<Result<_, _>>()?;
        let writes = steps
            .iter()
            .filter(|step| step.method != Method::Get)
            .count();
        if writes > 0 && !self.may_write {
            return Err(Refusal::KeyMissing);
        }
        self.writes(writes)?;
        let results = steps.into_iter().map(|step| {
            let done = self.step(&variable, &step);
            let (status, body, error) = match done {
                Ok(Some(stored)) => (200, Some(stored), None),
                Ok(None) => (204, None, None),
                Err(refusal) => {
                    let code = refusal.code();
                    let message = code;
                    (refusal.status(), None, Some(Wrong { code, message }))
                }
            };
            Outcome {
                op_id: step.name,
                status,
                body,
                error,
            }
        });
        Ok(Answer::Batch {
            results: results.collect(),
        })
    }

    /// Does one of several things. There is nothing to say of what was taken.
    fn step(&mut self, variable: &WebVariable, step: &Step) -> Result<Option<Stored>, Refusal> {
        let target = step.target;
        self.require(target)?;
        match step.method {
            Method::Get => Ok(Some(self.had(variable, target)?.into())),
            Method::Put => {
                let value = given(&step.body)?;
                check(variable, value.is_some())?;
                self.give(variable, target, value).map(Some)
            }
            Method::Patch => {
                let change = change(&step.body, variable, true)?;
                self.change(variable, target, change).map(Some)
            }
            Method::Delete => {
                self.had(variable, target)?;
                self.remove(variable, target);
                Ok(None)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Get,
    Put,
    Patch,
    Delete,
}

/// One of several things that are wanted at once.
#[derive(Debug)]
struct Step {
    name: Option<String>,
    method: Method,
    target: Target,
    body: Object,
}

impl Step {
    fn read(wanted: &Object, holder: Holder) -> Result<Self, Refusal> {
        wanted.only(&["op_id", "method", "path", "body"])?;
        let name = match wanted.get("op_id") {
            None | Some(Value::Nothing) => None,
            Some(name) => Some(name.text()?.to_owned()),
        };
        if name
            .as_ref()
            .is_some_and(|name| name.encode_utf16().count() > LONGEST_NAME)
        {
            return Err(Refusal::Request);
        }
        let text = |name: &str| wanted.get(name).ok_or(Refusal::Request)?.text();
        let method = match text("method")? {
            "GET" => Method::Get,
            "PUT" => Method::Put,
            "PATCH" => Method::Patch,
            "DELETE" => Method::Delete,
            _ => return Err(Refusal::Request),
        };
        let target = text("path")?.split_once('/').and_then(|(kind, number)| {
            let (of, sort) = sort(kind)?;
            let target = (sort, id(number)?);
            (of == holder).then_some(target)
        });
        let target = target.ok_or(Refusal::Target)?;
        let body = match wanted.get("body") {
            None | Some(Value::Nothing) => Object::default(),
            Some(_) if matches!(method, Method::Get | Method::Delete) => {
                return Err(Refusal::Request);
            }
            Some(body) => {
                let body = body.object()?;
                let names: &[&str] = match method {
                    Method::Patch => &["value", "add"],
                    _ => &["value"],
                };
                body.only(names)?;
                if body
                    .fields()
                    .iter()
                    .any(|(_, value)| value.number().is_none())
                {
                    return Err(Refusal::Value);
                }
                body.clone()
            }
        };
        Ok(Self {
            name,
            method,
            target,
            body,
        })
    }

    /// The same as programs wrote it once.
    fn read_older(wanted: &Object, holder: Holder) -> Result<Self, Refusal> {
        wanted.only(&["op", "targetKind", "entityId", "value"])?;
        let what = wanted.get("op").ok_or(Refusal::Request)?.text()?;
        if !matches!(what, "set" | "add" | "delete") {
            return Err(Refusal::Request);
        }
        let kind = wanted.get("targetKind").and_then(|kind| kind.text().ok());
        let kind = kind.and_then(sort).filter(|&(of, _)| of == holder);
        let (_, sort) = kind.ok_or(Refusal::Target)?;
        let Some(&Value::Number(Some(number @ 1..))) = wanted.get("entityId") else {
            return Err(Refusal::Target);
        };
        let value = match wanted.get("value") {
            None => None,
            Some(value) => Some(Value::Number(Some(value.number().ok_or(Refusal::Value)?))),
        };
        let (method, body) = match (what, value) {
            ("delete", Some(_)) => return Err(Refusal::Request),
            ("add", None) => return Err(Refusal::Value),
            ("add", Some(value)) => (Method::Patch, Object::with("add", value)),
            ("set", Some(value)) => (Method::Put, Object::with("value", value)),
            ("set", None) => (Method::Put, Object::default()),
            _ => (Method::Delete, Object::default()),
        };
        Ok(Self {
            name: None,
            method,
            target: (sort, number),
            body,
        })
    }
}

/// A number from one on that is said after the `?`, or the usual one if none is.
fn from_one(said: Option<&str>, usual: usize, most: usize) -> Result<usize, Refusal> {
    let Some(said) = said else {
        return Ok(usual);
    };
    let number = id(said).and_then(|number| usize::try_from(number).ok());
    let is_short = said.len() <= 7;
    number
        .filter(|&number| is_short && number <= most)
        .ok_or(Refusal::Request)
}

/// The number a body says, if it says any.
fn given(body: &Object) -> Result<Option<i32>, Refusal> {
    let value = body.get("value");
    value
        .map(|value| value.number().ok_or(Refusal::Value))
        .transpose()
}

/// Whether a number is said for a variable that is one, and none for one that is not.
fn check(variable: &WebVariable, is_said: bool) -> Result<(), Refusal> {
    if variable.has_number == is_said {
        Ok(())
    } else {
        Err(Refusal::Value)
    }
}

/// What a body says is to become of a number. Of a variable that is none there is nothing to be said, which may be fine.
fn change(
    body: &Object,
    variable: &WebVariable,
    may_be_nothing: bool,
) -> Result<Option<Change>, Refusal> {
    body.only(&["value", "add"])?;
    let number = |value: &Value| value.number().ok_or(Refusal::Value);
    match (body.get("value"), body.get("add")) {
        (None, None) if !variable.has_number && may_be_nothing => Ok(None),
        (Some(value), None) if variable.has_number => Ok(Some(Change::To(number(value)?))),
        (None, Some(value)) if variable.has_number => Ok(Some(Change::By(number(value)?))),
        _ => Err(Refusal::Value),
    }
}
