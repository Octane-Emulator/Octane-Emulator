//! What somebody has for good, be they there or not.
//!
//! The room knows what everybody has whom it remembers something of, but not who they are. The hotel is asked for that, and
//! whoever wants to know is told once it has said so.

use std::collections::{BTreeMap, BTreeSet};

use super::{HolderQuery, named, packet};
use crate::furniture::ItemId;
use crate::furniture::wired::{Held, Holder, Setup};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::event::Who;
use crate::room::wired::variables::{Keeper, VariableEntry};

/// How many people a room keeps in mind who are not there.
const MOST_KNOWN: usize = 4_096;

/// How many cycles go by before the hotel is asked again who somebody is.
const FRESH_FOR: u64 = 20;

/// Who somebody is, for those who see what they have.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Face {
    /// Their number.
    pub user: i32,
    /// Their name, or nothing if there is no such user.
    pub name: String,
    /// How they look.
    pub figure: String,
}

/// What somebody waits to see until it is known who some people are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Awaited {
    /// What somebody has for good.
    Kept(i32),
    /// A page of all that have a variable.
    Page(HolderQuery),
}

/// What a room has been told of people who are not there.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Faces {
    /// What it was told, and in which cycle.
    known: BTreeMap<i32, (Face, u64)>,
    /// Whom it has asked for and not heard of yet.
    asked: BTreeSet<i32>,
    /// Who waits to see what.
    waiting: Vec<(VisitId, Awaited)>,
}

impl Faces {
    /// Who somebody is, as far as the room was told.
    pub(in crate::room::wired) fn of(&self, user: i32) -> Option<&Face> {
        self.known.get(&user).map(|(face, _)| face)
    }

    /// Which of some people the hotel is to be asked for: those it was not told of lately.
    fn sought(&mut self, users: impl IntoIterator<Item = i32>, now: u64) -> Vec<i32> {
        let mut sought = Vec::new();
        for user in users {
            let known = self.known.get(&user);
            let is_fresh = known.is_some_and(|(_, at)| now < at.saturating_add(FRESH_FOR));
            if !is_fresh && self.asked.insert(user) {
                sought.push(user);
            }
        }
        sought
    }

    fn note(&mut self, faces: Vec<Face>, now: u64) {
        if self.known.len() + faces.len() > MOST_KNOWN {
            self.known.clear();
        }
        for face in faces {
            self.asked.remove(&face.user);
            self.known.insert(face.user, (face, now));
        }
    }
}

/// Whether anybody can keep variables under a number.
const fn is_somebody(holder: i32) -> bool {
    holder != 0 && holder != i32::MIN
}

impl<C: Client> Room<C> {
    /// Asks the hotel who some people are, unless it has said so lately.
    pub(in crate::room::wired) fn ask_for_faces(&mut self, users: impl IntoIterator<Item = i32>) {
        let now = self.wired.clock.cycle();
        let sought = self.wired.faces.sought(users, now);
        if !sought.is_empty() {
            self.ledger.enter(Entry::FacesAsked(sought));
        }
    }

    /// The hotel has said who some people are.
    pub(in crate::room::wired) fn hear_faces(&mut self, faces: Vec<Face>) {
        let now = self.wired.clock.cycle();
        self.wired.faces.note(faces, now);
        let waiting = std::mem::take(&mut self.wired.faces.waiting);
        for (visit, what) in waiting {
            // It waits again if there is still somebody nobody knows.
            match what {
                Awaited::Kept(holder) => self.show_kept(visit, holder),
                Awaited::Page(query) => self.page_holders(visit, query),
            }
        }
        self.rank_known_people();
    }

    /// Whether it is known who some people are. The hotel is asked if it is not.
    pub(super) fn knows_faces(&mut self, users: &[i32]) -> bool {
        self.ask_for_faces(users.iter().copied());
        let asked = &self.wired.faces.asked;
        !users.iter().any(|user| asked.contains(user))
    }

    /// Has somebody wait to see something until the hotel has said more.
    pub(super) fn await_faces(&mut self, visit: VisitId, what: Awaited) {
        let (waiting, one) = (&mut self.wired.faces.waiting, (visit, what));
        if !waiting.contains(&one) {
            waiting.push(one);
        }
    }

    /// Whose the pet or the bot is that keeps variables under a number, if it is there.
    fn owner_of(&self, holder: i32) -> Option<i32> {
        let owner = match self.who_is(Keeper::Somebody(holder))? {
            Who::Pet(id) => {
                let pet = self.companions.iter().find(|c| c.pet.id == id);
                pet.map(|companion| companion.pet.owner.id)
            }
            Who::Bot(id) => {
                let bot = self.residents.iter().find(|r| r.bot.id == id);
                bot.map(|resident| resident.bot.owner.id)
            }
            Who::Visitor(_) => None,
        };
        owner.filter(|&owner| owner > 0)
    }

    /// What somebody is called and how they look, as far as that is known.
    fn face_of(&self, holder: i32) -> Face {
        let who = self.who_is(Keeper::Somebody(holder));
        let Some(who) = who else {
            let known = self.wired.faces.of(holder).filter(|_| holder > 0);
            return known.cloned().unwrap_or_default();
        };
        let figure = match who {
            Who::Visitor(visit) => self.visitor(visit).map(|v| v.profile.figure.clone()),
            Who::Pet(id) => {
                let pet = self.companions.iter().find(|c| c.pet.id == id);
                pet.map(|companion| companion.pet.outline())
            }
            Who::Bot(id) => {
                let bot = self.residents.iter().find(|r| r.bot.id == id);
                bot.map(|resident| resident.bot.figure.clone())
            }
        };
        Face {
            user: holder,
            name: self.name_of(who).unwrap_or_default(),
            figure: figure.unwrap_or_default(),
        }
    }

    /// Shows somebody what somebody has for good.
    pub(super) fn show_kept(&mut self, visit: VisitId, holder: i32) {
        if !self.may_look_into(visit) {
            return;
        }
        let person = if holder > 0 {
            Some(holder)
        } else {
            self.owner_of(holder)
        };
        let absent = person.filter(|&person| self.who_is(Keeper::Somebody(person)).is_none());
        if absent.is_some_and(|absent| !self.knows_faces(&[absent])) {
            return self.await_faces(visit, Awaited::Kept(holder));
        }
        self.tell_of_kept(visit, holder);
    }

    fn tell_of_kept(&self, visit: VisitId, holder: i32) {
        let face = self.face_of(holder);
        let is_a_person = holder > 0 || !is_somebody(holder);
        let owner = (!is_a_person).then(|| {
            // Nobody knows whose it is once it is not there any more.
            let owner = self.owner_of(holder);
            owner.map_or_else(Face::default, |user| Face {
                user,
                ..self.face_of(user)
            })
        });
        let held = self.kept_for_good(holder);
        let zone = &self.settings.zone;
        self.tell_one(
            visit,
            packet::kept(holder, &face, owner.as_ref(), &held, zone),
        );
    }

    /// Whether a box makes something for people that is a number or nothing, and remembered for good.
    fn is_for_good(&self, id: ItemId) -> bool {
        let is_own = matches!(
            self.wired.setup(id).map(|setup| &**setup),
            Some(Setup::Maker(_))
        );
        is_own && self.wired.is_kept(id, Holder::User) && !self.makes_tables(id, Holder::User)
    }

    /// What somebody has for good, in the order of the names of the variables.
    fn kept_for_good(&self, holder: i32) -> Vec<(ItemId, Held)> {
        if !is_somebody(holder) {
            return Vec::new();
        }
        let boxes = self.wired.boxes.keys();
        let names = boxes.filter(|&&id| self.is_for_good(id)).filter_map(|&id| {
            let maker = self.wired.maker(id, Holder::User)?;
            Some((maker.name.to_lowercase(), id))
        });
        let mut names: Vec<(String, ItemId)> = names.collect();
        names.sort();
        let held = names
            .into_iter()
            .filter_map(|(_, id)| Some((id, self.kept_today((Keeper::Somebody(holder), id))?)));
        held.collect()
    }

    /// Somebody changes what somebody has for good. They are told whether that could be, and how it is then.
    pub(super) fn set_kept(
        &mut self,
        visit: VisitId,
        holder: i32,
        name: &str,
        (number, action): (i32, i32),
    ) {
        if self.visitor(visit).is_none() {
            return;
        }
        let keeper = Keeper::Somebody(holder);
        let is_done = match named(name) {
            Some((Holder::User, id)) if is_somebody(holder) && self.is_for_good(id) => {
                let may = self.may_set_by_hand(visit) && self.may_reach(visit, keeper, id);
                may && self.change_by_hand(|room| {
                    if room.is_there(keeper) {
                        room.change_kept((keeper, id), number, action)
                    } else {
                        room.change_kept_quietly((keeper, id), number, action)
                    }
                })
            }
            _ => false,
        };
        self.tell_one(visit, packet::kept_changed(is_done));
        self.show_kept(visit, holder);
    }

    /// Changes what somebody has who is there, as if they were anybody else.
    fn change_kept(&mut self, place: (Keeper, ItemId), number: i32, action: i32) -> bool {
        let has_it = self.wired.values.get(place).is_some();
        match action {
            SET if has_it => {
                if self.can_be_set(place) {
                    self.set(place, number);
                }
                // It is done even if it was that number already.
                true
            }
            GIVE => !has_it && self.give_one(place, number),
            TAKE => self.take_one(place),
            _ => false,
        }
    }

    /// The same of somebody who is not there. No trigger hears of it, and other rooms only what it is.
    pub(super) fn change_kept_quietly(
        &mut self,
        place: (Keeper, ItemId),
        number: i32,
        action: i32,
    ) -> bool {
        let before = self.wired.values.get(place).copied();
        let number = self.can_be_set(place).then_some(number);
        let now = self.wired.seconds();
        let held = match (action, before) {
            (SET, Some(before)) => Held {
                number,
                changed: now,
                ..before
            },
            (GIVE, None) => Held {
                number,
                since: now,
                changed: now,
            },
            (TAKE, Some(_)) => {
                self.wired.values.take(place);
                self.note(VariableEntry::Lost(place.0, place.1));
                return true;
            }
            _ => return false,
        };
        self.write(place, held);
        true
    }

    /// Gives somebody a variable who is not there, or gives it them anew. No trigger hears of it.
    pub(super) fn keep_quietly(&mut self, place: (Keeper, ItemId), number: Option<i32>) {
        let now = self.wired.seconds();
        let before = self.wired.values.get(place).copied();
        let held = Held {
            number: number.filter(|_| self.can_be_set(place)),
            since: before.map_or(now, |before| before.since),
            changed: now,
        };
        self.write(place, held);
    }

    /// Changes the number of what somebody has who is not there. No trigger hears of it.
    pub(super) fn set_quietly(&mut self, place: (Keeper, ItemId), number: i32) {
        self.change_kept_quietly(place, number, SET);
    }
}

/// What is to be done with something somebody has for good, by the client's number.
const SET: i32 = 0;
const GIVE: i32 = 1;
const TAKE: i32 = 2;
