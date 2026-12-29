//! Rows that extras have marked for the boxes of their stack.
//!
//! A mark holds on to its row, wherever that goes: what is read of it is what is so now. If the row is taken out only the
//! mark is left, and says that there was one.

use super::super::reading::Target;
use super::Keeper;
use super::reading::{Bearer, is_met};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Bookmark, Described, Extra, Held, Holder, Operation, RowId, Setup, TableNews, Which,
    mark_and_column,
};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::stack::{Scene, Stack};

/// What the variable is that goes with a mark if there is no such row.
const NOWHERE: i32 = -1;

/// A row that an extra has marked, or that there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::room::wired) enum Mark {
    /// There is no such row, among so many.
    Nowhere(usize),
    /// This is it.
    Row(MarkedRow),
}

/// Such a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::room::wired) struct MarkedRow {
    variable: ItemId,
    target: Target,
    id: RowId,
    /// Where it was when it was marked.
    place: u16,
    /// What the columns were called then, in small letters.
    columns: Vec<(String, i32)>,
}

impl MarkedRow {
    fn column(&self, name: &str) -> Option<i32> {
        let mut columns = self.columns.iter();
        columns
            .find(|(own, _)| own == name)
            .map(|&(_, column)| column)
    }
}

impl<C: Client> Room<C> {
    /// What a variable that goes with an occasion is called, under which a row can be marked.
    fn mark_name(&self, mark: &Bookmark) -> Option<String> {
        let maker = self.wired.maker(mark.name?, Holder::Context)?;
        Some(maker.name.to_lowercase())
    }

    /// Has the extras of a stack mark their rows. Two that would do so under one name do not.
    pub(in crate::room::wired) fn mark_rows(&mut self, stack: &Stack, scene: &Scene) {
        let marks = stack.extras.iter().filter_map(|(_, setup)| match &**setup {
            Setup::Extra(Extra::Bookmark(mark)) => Some((self.mark_name(mark)?, mark)),
            _ => None,
        });
        let marks: Vec<(String, &Box<Bookmark>)> = marks.collect();
        for (name, mark) in &marks {
            let is_only = marks.iter().filter(|(other, _)| other == name).count() == 1;
            let has_number = |id: ItemId| {
                let maker = self.wired.maker(id, Holder::Context);
                maker.is_some_and(|maker| maker.has_value)
            };
            if is_only && !mark.name.is_some_and(has_number) {
                continue;
            }
            self.put_mark(name, mark, Mark::Nowhere(0), scene);
            if is_only {
                let found = self.find_row(mark, scene);
                self.put_mark(name, mark, found, scene);
            }
        }
    }

    /// Marks something under a name, and has the variable of that name be its place.
    fn put_mark(&mut self, name: &str, by: &Bookmark, mark: Mark, scene: &Scene) {
        let place = match &mark {
            Mark::Nowhere(_) => NOWHERE,
            Mark::Row(row) => row.place.into(),
        };
        self.wired.scopes.mark(scene.scope, name, mark);
        let held = by.name.and_then(|variable| {
            let now = self.wired.seconds();
            let maker = self.wired.maker(variable, Holder::Context)?;
            let held = Held {
                number: maker.has_value.then_some(place),
                since: now,
                changed: now,
            };
            maker.table.is_none().then_some((variable, held))
        });
        if let Some((variable, held)) = held {
            self.wired.scopes.give(scene.scope, variable, held, true);
        }
    }

    /// The row an extra is to mark: that of the first that has one like that.
    fn find_row(&mut self, mark: &Bookmark, scene: &Scene) -> Mark {
        let what = mark.table.subject(&mark.items);
        let Some(variable) = what.made().filter(|_| self.layout_of(&what).is_some()) else {
            return Mark::Nowhere(0);
        };
        let mut longest = 0;
        for bearer in self.bearers(&what, scene) {
            let Some(table) = self.table_at(bearer.target, variable, scene) else {
                continue;
            };
            longest = longest.max(table.len());
            let place = if mark.is_search {
                self.search(mark, bearer, scene)
            } else {
                let layout = table.layout();
                self.row_at(&mark.place, &mark.items, layout, bearer, scene)
            };
            if let Some((place, row)) = place.and_then(|place| Some((place, table.row(place)?))) {
                let columns = table.layout().columns.iter();
                return Mark::Row(MarkedRow {
                    variable,
                    target: bearer.target,
                    id: row.id(),
                    place,
                    columns: columns
                        .map(|column| (column.name.to_lowercase(), column.number))
                        .collect(),
                });
            }
        }
        Mark::Nowhere(longest)
    }

    /// The place of a row that is as an extra wants it.
    fn search(&mut self, mark: &Bookmark, bearer: Bearer, scene: &Scene) -> Option<u16> {
        let criteria = self.settled(&mark.criteria, &mark.items, bearer, scene)?;
        let table = self.table_at(bearer.target, mark.table.variable?, scene)?;
        let rows = table.rows();
        let met = rows.filter(|(_, row)| is_met(&table, row, &criteria, mark.is_any_enough));
        let places: Vec<u16> = met.map(|(place, _)| place).collect();
        match mark.which {
            Which::First => places.first(),
            Which::Last => places.last(),
            Which::Any => self.chance.pick(&places),
        }
        .copied()
    }

    /// What there is to know of a marked row by such a name.
    pub(in crate::room::wired::variables) fn marked_number(
        &self,
        name: &str,
        scene: &Scene,
    ) -> Option<i64> {
        let (name, what) = mark_and_column(name)?;
        let what = what.to_lowercase();
        let mark = self
            .wired
            .scopes
            .marked(scene.scope, &name.to_lowercase())?;
        let count = |count: usize| i64::try_from(count).ok();
        let row = match mark {
            Mark::Nowhere(length) => {
                return match &*what {
                    Bookmark::FOUND | Bookmark::IS_THERE => Some(0),
                    Bookmark::PLACE => Some(NOWHERE.into()),
                    Bookmark::LENGTH => count(*length),
                    _ => None,
                };
            }
            Mark::Row(row) => row,
        };
        if what == Bookmark::FOUND {
            return Some(1);
        }
        self.wired.layout(row.variable, row.target.holder())?;
        let table = self.table_at(row.target, row.variable, scene);
        let table = table.filter(|_| self.is_bearer_here(row.target));
        let place = table.as_ref().and_then(|table| table.place_of(row.id));
        match &*what {
            Bookmark::PLACE => Some(place.unwrap_or(row.place).into()),
            Bookmark::LENGTH => count(table?.len()),
            Bookmark::IS_THERE => Some(place.is_some().into()),
            _ => {
                let table = table?;
                table.number(table.row(place?)?, row.column(&what)?)
            }
        }
    }

    /// Whether whoever has a marked table has not left.
    fn is_bearer_here(&self, target: Target) -> bool {
        match target {
            Target::Lasting(keeper @ Keeper::Somebody(_)) => self.who_is(keeper).is_some(),
            _ => true,
        }
    }

    /// Changes a number in a row that is marked, by the newer of the two names it goes by.
    pub(in crate::room::wired::variables) fn change_marked(
        &mut self,
        name: &str,
        (operation, by): (Operation, i64),
        scene: &Scene,
    ) {
        if name.starts_with('@') {
            return;
        }
        let Some((name, column)) = mark_and_column(name) else {
            return;
        };
        let mark = self.wired.scopes.marked(scene.scope, &name.to_lowercase());
        let Some(Mark::Row(row)) = mark.cloned() else {
            return;
        };
        let Some(column) = row.column(&column.to_lowercase()) else {
            return;
        };
        let Some(table) = self.table_at(row.target, row.variable, scene) else {
            return;
        };
        let (length, columns) = (table.len(), table.layout().columns.len());
        let place = table.place_of(row.id);
        if !self.is_bearer_here(row.target)
            || !self.may_change(row.target, row.variable)
            || !self.allows_work(
                row.variable,
                (
                    1,
                    length,
                    self.written(row.target, row.variable, columns + 1),
                ),
            )
        {
            return;
        }
        let Some(place) = place else {
            return;
        };
        let changed = self.change_number(
            (row.target, row.variable),
            (place, column),
            (operation, by),
            scene,
        );
        if let Some((exchange, _)) = changed {
            let news = TableNews::number(column, exchange, (length, length));
            self.tell_of_table(row.variable, Bearer::plain(row.target), news, scene);
        }
    }

    /// What clients can choose of the rows that extras mark, among the variables that go with an occasion.
    pub(in crate::room::wired::variables) fn marked_variables(&self) -> Vec<Described<'static>> {
        let setups = self.wired.boxes.values().map(|placed| &*placed.setup);
        let marks = setups.filter_map(|setup| match setup {
            Setup::Extra(Extra::Bookmark(mark)) => {
                let name = self.wired.maker(mark.name?, Holder::Context)?.name.clone();
                let variable = mark.table.variable?;
                let made = self.wired.maker(variable, mark.table.of)?;
                let is_set = self.wired.layout(variable, mark.table.of).is_some()
                    && self
                        .wired
                        .reference(variable)
                        .is_none_or(|reference| !reference.is_read_only);
                Some((name, made.table.clone()?, is_set))
            }
            _ => None,
        });
        let marks: Vec<_> = marks.collect();
        let mut names: Vec<String> = Vec::new();
        for name in marks
            .iter()
            .flat_map(|(name, table, _)| Bookmark::names(name, table))
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let is_set = |name: &str| {
            let parts = mark_and_column(name).filter(|_| !name.starts_with('@'));
            parts.is_some_and(|(mark, column)| {
                marks.iter().any(|(own, table, is_set)| {
                    *is_set && own.eq_ignore_ascii_case(mark) && table.named(column).is_some()
                })
            })
        };
        let numbered = (1..).zip(names);
        numbered
            .map(|(number, name): (i32, String)| {
                let is_set = is_set(&name);
                Described::marked(-number, name, is_set)
            })
            .collect()
    }
}
