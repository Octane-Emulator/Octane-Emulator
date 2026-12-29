//! All that have one variable, at once or page by page.

use super::named;
use super::overview::number_of;
use super::packet::{self, Holding, Page};
use crate::furniture::ItemId;
use crate::furniture::wired::Holder;
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::variables::Keeper;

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
    /// All that have a number of a variable, by the client's name for it, in the order of theirs.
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
        let having = having.into_iter().filter_map(|(keeper, held)| {
            Some(Holding {
                sort: if holder == Holder::Furni {
                    A_PIECE
                } else {
                    SOMEBODY
                },
                number: number_of(keeper),
                name: self.name_of_holder(keeper),
                value: held.number?,
                since: held.since,
                changed: held.changed,
            })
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

    /// Shows somebody a page of all that have one.
    pub(super) fn page_holders(&self, visit: VisitId, query: &HolderQuery) {
        if !self.may_look_into(visit) {
            return;
        }
        let mut all = self.holdings(&query.variable);
        all.retain(|holding| holding.sort != SOMEBODY || query.wants(holding.number));
        query.sort(&mut all);
        let size = query.size.clamp(1, MOST_ON_A_PAGE);
        let page = query.page.max(1);
        let before = i64::from(page - 1) * i64::from(size);
        let before = usize::try_from(before).unwrap_or(usize::MAX);
        let shown = all.iter().skip(before);
        let shown = shown.take(usize::try_from(size).unwrap_or(1));
        let shown = shown.map(|holding| Holding {
            number: self.number_on_the_wire(holding),
            ..holding.clone()
        });
        let shown: Vec<Holding> = shown.collect();
        let page = Page {
            all: all.len(),
            number: page,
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
