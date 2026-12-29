//! All that have one variable, at once or page by page.
//!
//! On a page of people are also those who are not there and have it for good. The hotel is asked what they are called, and the
//! page is shown once it has said so.

use std::cmp::Ordering;

use super::absent::Awaited;
use super::named;
use super::overview::number_of;
use super::packet::{self, Holding, Page};
use crate::furniture::ItemId;
use crate::furniture::wired::{Held, Holder, Setup};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::variables::Keeper;

/// Somebody who has a variable, by the number people, pets and bots are told apart by.
type Bearing = (i32, Held);

/// How many there can be on a page.
const MOST_ON_A_PAGE: i32 = 200;

/// What sort of thing has a variable, by the client's number.
const THE_ROOM: i32 = 0;
const SOMEBODY: i32 = 1;
const A_PIECE: i32 = 2;

/// Which of all that have a variable somebody wants to see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolderQuery {
    /// The client's name for the variable.
    pub variable: String,
    /// Which page, counted from one.
    pub page: i32,
    /// How many there are to be on it.
    pub size: i32,
    /// In which order they come, by the client's number.
    pub order: i32,
    /// Whether only people are wanted, or pets or bots. Any other number is for all of them.
    pub people: i32,
}

impl HolderQuery {
    /// Whether somebody is wanted, by the number people, pets and bots are told apart by.
    const fn wants(&self, number: i32) -> bool {
        match self.people {
            1 => number > 0,
            2 => number < 0 && number % 2 == 0,
            4 => number % 2 == -1,
            _ => true,
        }
    }

    /// How many come before those on the page. There is an end to how far anybody can go.
    fn before(&self, size: i32) -> usize {
        let before = i64::from(self.page.max(1) - 1) * i64::from(size);
        let before = before.min(i64::from(i32::MAX - MOST_ON_A_PAGE));
        usize::try_from(before).unwrap_or_default()
    }

    /// Which of two people comes first. Where the order goes down, those who are the same come the other way round as well,
    /// and what is no number is less than any.
    fn compare(&self, (one, held): &Bearing, (other, others): &Bearing) -> Ordering {
        let order = match self.order {
            2 | 3 => held.since.cmp(&others.since),
            4 | 5 => held.changed.cmp(&others.changed),
            _ => held.number.cmp(&others.number),
        };
        let order = order.then(one.cmp(other));
        if matches!(self.order, 1 | 2 | 4) {
            order
        } else {
            order.reverse()
        }
    }

    /// Puts all that have a variable in the order somebody wants. Those that are the same come by their numbers.
    fn sort(&self, holders: &mut [Holding]) {
        let by = |holding: &Holding| {
            let (value, since) = (i64::from(holding.value), i64::from(holding.since.max(0)));
            let changed = i64::from(holding.changed.max(0));
            match self.order {
                1 => value,
                2 => since,
                3 => -since,
                4 => changed,
                5 => -changed,
                _ => -value,
            }
        };
        holders.sort_by_key(|holding| (by(holding), holding.number));
    }
}

impl<C: Client> Room<C> {
    /// All that are there and have a variable, by the client's name for it, in the order of theirs.
    fn holdings(&self, name: &str) -> Vec<Holding> {
        let Some((holder, id)) = named(name) else {
            return Vec::new();
        };
        if holder == Holder::Room {
            let all = self.known_variables();
            let known = all.iter().find(|known| known.is(id, holder));
            let room = known.map(|known| {
                let held = self.kept_by_room(known);
                Holding {
                    sort: THE_ROOM,
                    number: self.id.get(),
                    name: self.settings.name.clone(),
                    value: held.number.unwrap_or_default(),
                    since: held.since,
                    changed: held.changed,
                }
            });
            return room.into_iter().collect();
        }
        if self.wired.pointer(id).is_some() || self.known(id, holder).is_none() {
            return Vec::new();
        }
        let having = self.having((id, holder), &self.everybody_here());
        let having = having.into_iter().map(|(keeper, held)| Holding {
            sort: if holder == Holder::Furni {
                A_PIECE
            } else {
                SOMEBODY
            },
            number: number_of(keeper),
            name: self.name_of_holder(keeper),
            value: held.number.unwrap_or_default(),
            since: held.since,
            changed: held.changed,
        });
        let mut having: Vec<Holding> = having.collect();
        having.sort_by_key(|holding| holding.number);
        having
    }

    /// The number the client knows it by that has a variable.
    fn number_on_the_wire(&self, holding: &Holding) -> i32 {
        if holding.sort == A_PIECE {
            self.shown_number(Keeper::Piece(ItemId::new(holding.number)))
        } else {
            holding.number
        }
    }

    /// What something is called that has variables, or its number if it is called nothing.
    fn name_of_holder(&self, keeper: Keeper) -> String {
        let name = match keeper {
            Keeper::Somebody(_) => self.who_is(keeper).and_then(|who| self.name_of(who)),
            Keeper::Piece(id) => {
                let item = self.ground.arrangement.item(id);
                item.map(|item| item.definition.name.clone())
            }
            Keeper::Room => None,
        };
        let name = name.filter(|name| !name.is_empty());
        name.unwrap_or_else(|| keeper.sort().1.to_string())
    }

    /// Shows somebody all that have a variable, if there is one that goes by this.
    pub(super) fn show_holders(&self, visit: VisitId, name: &str) {
        if !self.may_look_into(visit) {
            return;
        }
        let all = self.listed();
        let Some(listed) = all.iter().find(|listed| listed.id() == name) else {
            return;
        };
        let holders = self.holdings(name).into_iter();
        let holders = holders.map(|own| (self.number_on_the_wire(&own), own.value));
        let holders: Vec<(i32, i32)> = holders.collect();
        self.tell_one(visit, packet::holders(self.id.get(), listed, &holders));
    }

    /// Whether people keep a variable for good that a box makes here, or in another room that lends it.
    fn is_kept_by_people(&self, id: ItemId) -> bool {
        let made = match self.wired.setup(id).map(|setup| &**setup) {
            Some(Setup::Maker(maker)) => maker,
            Some(Setup::Reference(reference)) => &reference.made,
            _ => return false,
        };
        made.of == Holder::User && made.lasts.is_kept() && made.table.is_none()
    }

    /// Everybody of some sort who has a variable: whoever is there, and those who are not and have it for good.
    fn bearers_of_one(&self, id: ItemId, query: &HolderQuery) -> Vec<Bearing> {
        let Some(known) = self.known(id, Holder::User) else {
            return Vec::new();
        };
        if self.wired.pointer(id).is_some() {
            return Vec::new();
        }
        let present = self.everybody_here();
        let bearing = |keeper: Keeper| {
            let held = self.kept((keeper, id))?;
            let number = held.number.filter(|_| known.has_number);
            Some((number_of(keeper), Held { number, ..held }))
        };
        let here = present.iter().filter_map(|&keeper| bearing(keeper));
        let mut all: Vec<Bearing> = here.collect();
        if self.is_kept_by_people(id) {
            let absent = self.wired.values.of(id).map(|(keeper, _)| keeper);
            let absent = absent.filter(|keeper| {
                matches!(keeper, Keeper::Somebody(1..)) && !present.contains(keeper)
            });
            all.extend(absent.filter_map(bearing));
        }
        all.retain(|&(number, _)| query.wants(number));
        all.sort_by(|one, other| query.compare(one, other));
        all
    }

    /// Somebody who has a variable, as a page says it.
    fn holding_of(&self, (number, held): Bearing) -> Holding {
        let keeper = Keeper::Somebody(number);
        let face = self.wired.faces.of(number);
        let face = face.filter(|face| !face.name.is_empty() && !self.is_there(keeper));
        Holding {
            sort: SOMEBODY,
            number,
            name: face.map_or_else(|| self.name_of_holder(keeper), |face| face.name.clone()),
            value: held.number.unwrap_or_default(),
            since: held.since,
            changed: held.changed,
        }
    }

    /// Shows somebody a page of all that have one, once it is known what everybody on it is called.
    pub(super) fn page_holders(&mut self, visit: VisitId, query: HolderQuery) {
        if !self.may_look_into(visit) {
            return;
        }
        let size = query.size.clamp(1, MOST_ON_A_PAGE);
        let (before, most) = (
            query.before(size),
            usize::try_from(size).unwrap_or_default(),
        );
        let (all, shown) = if let Some((Holder::User, id)) = named(&query.variable) {
            let everybody = self.bearers_of_one(id, &query);
            let all = everybody.len();
            let shown: Vec<Bearing> = everybody.into_iter().skip(before).take(most).collect();
            let absent = shown.iter().map(|&(number, _)| number);
            let absent =
                absent.filter(|&number| number > 0 && !self.is_there(Keeper::Somebody(number)));
            let absent: Vec<i32> = absent.collect();
            if !self.knows_faces(&absent) {
                return self.await_faces(visit, Awaited::Page(query));
            }
            let shown = shown.into_iter().map(|one| self.holding_of(one));
            (all, shown.collect::<Vec<Holding>>())
        } else {
            let mut all = self.holdings(&query.variable);
            query.sort(&mut all);
            let shown = all.iter().skip(before).take(most).map(|holding| Holding {
                number: self.number_on_the_wire(holding),
                ..holding.clone()
            });
            (all.len(), shown.collect())
        };
        let page = Page {
            all,
            number: query.page.max(1),
            size,
            people: query.people,
            order: query.order,
        };
        let zone = &self.settings.zone;
        self.tell_one(
            visit,
            packet::holders_page(&query.variable, page, &shown, zone),
        );
    }
}
