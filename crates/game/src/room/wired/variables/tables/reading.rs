//! What is in tables, and what boxes that are about them go by.

use std::sync::Arc;

use super::super::reading::{References, Target};
use super::super::{Keeper, Values};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Address, Amount, Criterion, FurniSource, Holder, Layout, Named, Operand, Order, Owned, Picks,
    Quantifier, Subject, Table, TableRow, UserSource, Variable,
};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;

/// Something that has a table, and where a box has it from, by the client's number.
///
/// Whatever else such a box goes by and has from the same source is that of this very bearer, and not of the first that
/// comes from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Bearer {
    pub(super) target: Target,
    source: Option<i32>,
}

impl Bearer {
    /// One that nobody was looked for by.
    pub(super) const fn plain(target: Target) -> Self {
        Self {
            target,
            source: None,
        }
    }
}

/// A criterion with the number it stands for.
type Settled = (i32, Order, i64);

/// Whether a row is as all of these want it, or as any does.
pub(super) fn is_met(table: &Table, row: &TableRow, criteria: &[Settled], by_any: bool) -> bool {
    for &(column, order, other) in criteria {
        let Some(number) = table.number(row, column) else {
            return false;
        };
        // The first that is met is enough for any, and the first that is not is too much for all.
        if order.holds(number, other) == by_any {
            return by_any;
        }
    }
    !by_any
}

impl Values {
    /// The number of a variable that something has, or zero.
    fn number(&self, place: (Keeper, ItemId)) -> i64 {
        let held = self.get(place).and_then(|held| held.number);
        held.unwrap_or_default().into()
    }
}

impl<C: Client> Room<C> {
    /// How the variable a box is about is laid out, if it is a table. One of another room is a table even while nobody can
    /// get at what is in it.
    pub(in crate::room::wired::variables) fn layout_of(
        &self,
        what: &Subject,
    ) -> Option<&Arc<Layout>> {
        self.wired.maker(what.made()?, what.holder)?.table.as_ref()
    }

    /// The table something has of a variable, if it is here. The room has all of its own, if only with nothing in them.
    pub(super) fn table_at(
        &self,
        target: Target,
        variable: ItemId,
        scene: &Scene,
    ) -> Option<Arc<Table>> {
        let layout = self.wired.layout(variable, target.holder())?;
        let table = match target {
            Target::Occasion => self.wired.scopes.table(scene.scope, variable),
            Target::Lasting(keeper) => {
                let place = (keeper, variable);
                let table = self.wired.values.table(place);
                if table.is_none() && keeper == Keeper::Room {
                    let is_unread = self.wired.values.is_unread(place);
                    return (!is_unread).then(|| Arc::new(Table::new(Arc::clone(layout))));
                }
                table.filter(|_| self.is_here(keeper))
            }
        };
        table
            .filter(|table| table.layout().is_like(layout))
            .map(Arc::clone)
    }

    /// Whatever has the table a box is about, each once. Pets and bots have none. If there are too many it is none.
    pub(super) fn bearers(&self, what: &Subject, scene: &Scene) -> Vec<Bearer> {
        let source = match what.holder {
            Holder::Furni => what.furni.source.number(),
            Holder::User => what.users.number(),
            Holder::Room | Holder::Context => 0,
        };
        // Wherever else somebody might come from, a table is that of whoever set the trigger off.
        let what = &Subject {
            users: match what.users {
                UserSource::Reached => UserSource::Trigger,
                users => users,
            },
            ..what.clone()
        };
        let is_one_of_many = matches!(what.holder, Holder::Furni | Holder::User);
        let source = is_one_of_many.then(|| what.holder.source(source));
        let most = self.table_limits().tables;
        let mut bearers = Vec::new();
        for target in self.targets(what, scene) {
            let bearer = Bearer { target, source };
            let is_pet = matches!(target, Target::Lasting(Keeper::Somebody(..=0)));
            if !is_pet && !bearers.contains(&bearer) {
                bearers.push(bearer);
            }
            if bearers.len() > most {
                return Vec::new();
            }
        }
        bearers
    }

    /// The same for a box that is only about tables, these being the pieces that were picked for it.
    pub(super) fn bearers_of(&self, owned: &Owned, items: &[ItemId], scene: &Scene) -> Vec<Bearer> {
        self.bearers(&owned.subject(items), scene)
    }

    /// The place of a row in a table that is laid out like this, if there can be one.
    pub(super) fn row_at(
        &self,
        address: &Address,
        items: &[ItemId],
        table: &Layout,
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<u16> {
        let place = match address.place()? {
            Ok(place) => place,
            Err(named) => self.named_number(named, items, bearer, scene)?,
        };
        u16::try_from(place)
            .ok()
            .filter(|&place| place < table.most)
    }

    /// What a number is that a box goes by.
    pub(super) fn amount(
        &self,
        amount: &Amount,
        items: &[ItemId],
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<i64> {
        match amount.number()? {
            Ok(number) => Some(number),
            Err((named, address)) => {
                let what = named.subject(items);
                if self.layout_of(&what).is_some() {
                    let what = Subject {
                        cell: Some(address.clone()),
                        ..what
                    };
                    self.number_in_table(&what, bearer, scene)
                } else {
                    self.named_number(named, items, bearer, scene)
                }
            }
        }
    }

    /// A number in a table that a box goes by: in that of the same bearer, if it has one, or else in the first.
    pub(super) fn number_in_table(
        &self,
        what: &Subject,
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<i64> {
        let bearers = self.bearers(what, scene);
        let mut same = bearers.iter();
        let same = same.find(|other| bearer.target == other.target);
        let bearer = *same.or_else(|| bearers.first())?;
        self.cell(what, bearer, scene)
    }

    /// The number that is meant in the table of one of those that have it.
    pub(super) fn cell(&self, what: &Subject, bearer: Bearer, scene: &Scene) -> Option<i64> {
        let table = self.table_at(bearer.target, what.made()?, scene)?;
        let address = what.cell.clone().unwrap_or_default();
        let items = &what.furni.items;
        let place = self.row_at(&address, items, table.layout(), bearer, scene)?;
        table.number(table.row(place)?, address.column)
    }

    /// What something is that is no table: something that is there by itself, of a row that is marked, or the number of a
    /// variable.
    fn named_number(
        &self,
        named: &Named,
        items: &[ItemId],
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<i64> {
        let holder = named.holder();
        let what = Subject {
            furni: Picks {
                source: match FurniSource::of(named.source()) {
                    Some(source) if holder == Holder::Furni => source,
                    _ => FurniSource::Trigger,
                },
                items: items.to_vec(),
            },
            ..named.subject(items)
        };
        let is_theirs = |bearer: &Bearer| {
            bearer.target.holder() == holder && bearer.source == Some(named.source())
        };
        let own = is_theirs(&bearer).then_some(bearer.target);
        let targets = || own.map_or_else(|| self.targets(&what, scene), |own| vec![own]);
        if let Some(name) = named.fact() {
            if !holder.can_be_asked_for(&name) {
                return None;
            }
            return targets()
                .into_iter()
                .find_map(|target| self.fact(target, &name, scene));
        }
        if let Some(mark) = named.mark() {
            return self.marked_number(mark, scene);
        }
        let variable = named.item()?;
        if !self.wired.own_maker(variable, holder)?.has_value {
            return None;
        }
        match targets().into_iter().next()? {
            Target::Occasion => {
                let held = self.wired.scopes.get(scene.scope, variable)?;
                held.number.map(i64::from)
            }
            Target::Lasting(keeper) => Some(self.wired.values.number((keeper, variable))),
        }
    }

    /// The numbers that some criteria stand for, if each stands for one.
    pub(super) fn settled(
        &self,
        criteria: &[Criterion],
        items: &[ItemId],
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<Vec<Settled>> {
        let settled = criteria.iter().map(|own| {
            let number = self.amount(&own.with, items, bearer, scene)?;
            Some((own.column, own.order(), number))
        });
        let settled: Vec<Settled> = settled.collect::<Option<_>>()?;
        (!settled.is_empty()).then_some(settled)
    }

    /// The numbers something is done or compared with, if they are in tables.
    pub(in crate::room::wired::variables) fn references_in_tables(
        &self,
        what: &Subject,
        with: &Operand,
        scene: &Scene,
    ) -> Option<References> {
        let bearers = self.bearers(&with.what, scene).into_iter();
        let numbers = bearers
            .filter_map(|bearer| Some((bearer.target, self.cell(&with.what, bearer, scene)?)));
        let numbers: Vec<_> = numbers.collect();
        (!numbers.is_empty()).then_some(References::Of {
            numbers,
            is_own: with.is_own && what.holder == with.what.holder,
            dealt: None,
        })
    }

    /// Whether something, or all of it, has a table, and a row in the place that is meant if there has to be one.
    pub(in crate::room::wired::variables) fn has_table(
        &self,
        what: &Subject,
        by_row: bool,
        quantifier: Quantifier,
        scene: &Scene,
    ) -> bool {
        let address = what.cell.clone().unwrap_or_default();
        let items = &what.furni.items;
        quantifier.holds(self.bearers(what, scene), |bearer| {
            let variable = what.made();
            let table = variable.and_then(|variable| self.table_at(bearer.target, variable, scene));
            table.is_some_and(|table| {
                let place = || self.row_at(&address, items, table.layout(), bearer, scene);
                !by_row || place().is_some_and(|place| table.row(place).is_some())
            })
        })
    }

    /// Whether a number in tables compares with another as it is to.
    pub(in crate::room::wired::variables) fn compares_in_tables(
        &self,
        what: &Subject,
        order: Order,
        with: &Operand,
        quantifier: Quantifier,
        scene: &Scene,
    ) -> bool {
        let is_in_table = with.is_variable && self.layout_of(&with.what).is_some();
        let references = if with.is_variable && !is_in_table {
            self.references(what, with, scene)
        } else {
            None
        };
        let bearers = self.bearers(what, scene).into_iter().enumerate();
        quantifier.holds(bearers, |(index, bearer)| {
            let other = if !with.is_variable {
                Some(with.in_table)
            } else if is_in_table {
                self.number_in_table(&with.what, bearer, scene)
            } else {
                let references = references.as_ref();
                references.and_then(|all| all.number_in_place(bearer.target, index))
            };
            let number = self.cell(what, bearer, scene);
            number
                .zip(other)
                .is_some_and(|(number, other)| order.holds(number, other))
        })
    }

    /// What the numbers in tables are called, for all that has one.
    pub(in crate::room::wired::variables) fn cells_in_words(
        &self,
        what: &Subject,
        layout: &Layout,
        scene: &Scene,
    ) -> Vec<String> {
        let Some(Variable::Made(variable)) = what.variable else {
            return Vec::new();
        };
        let column = what.cell.clone().unwrap_or_default().column;
        let naming = self.trimmings(variable).naming_in(layout, column);
        let bearers = self.bearers(what, scene).into_iter();
        let numbers = bearers.filter_map(|bearer| self.cell(what, bearer, scene));
        numbers.map(|number| naming.name_of(number)).collect()
    }
}
