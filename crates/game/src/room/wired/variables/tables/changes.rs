//! Tables being given, taken and changed, and the triggers that wait for it.

use std::sync::Arc;

use super::super::reading::Target;
use super::super::{Keeper, VariableEntry, Varied};
use super::reading::Bearer;
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Exchange, Handling, Layout, Moments, Operand, Operation, Subject, Table, TableNews, Upkeep,
    Variable,
};
use crate::room::Room;
use crate::room::chance::Chance;
use crate::room::visitor::Client;
use crate::room::wired::event::{Cause, Event};
use crate::room::wired::monitor::About;
use crate::room::wired::stack::Scene;

/// How many rows and columns can be written down because of what one effect does.
const MOST_WRITTEN: usize = 8_192;

/// How many rows that are gone through are as much work as anything else, and how many that are written down.
const ROWS_A_PIECE: usize = 16;
const WRITTEN_A_PIECE: usize = 8;

/// Something an effect is about to do with the rows of one table.
#[derive(Debug)]
struct Prepared {
    bearer: Bearer,
    places: (u16, u16),
    numbers: Option<Vec<i64>>,
    length: usize,
}

/// How many rows are not where they were once something is done with the rows in some places.
fn moved(what: Handling, (first, second): (u16, u16), length: usize) -> usize {
    let first_on = length.saturating_sub(first.into());
    match what {
        Handling::Append | Handling::Replace | Handling::Empty => 1,
        Handling::Swap => 2,
        Handling::Move => usize::from(first.abs_diff(second)) + 1,
        Handling::Insert => first_on + 1,
        Handling::Remove => first_on,
        Handling::RemoveFirst | Handling::Clear | Handling::Shuffle => length,
        Handling::RemoveLast => length.min(1),
    }
}

impl<C: Client> Room<C> {
    /// Whether the room may change the tables something has of a variable. One of another room may be there only to be
    /// read.
    pub(super) fn may_change(&self, target: Target, variable: ItemId) -> bool {
        match target {
            Target::Occasion => true,
            Target::Lasting(keeper) => {
                let place = (keeper, variable);
                self.may_write(place) && !self.wired.values.is_unread(place)
            }
        }
    }

    /// So much is written down because of something, if that is for good.
    pub(super) fn written(&self, target: Target, variable: ItemId, count: usize) -> usize {
        let is_kept = match target {
            Target::Occasion => false,
            Target::Lasting(keeper) => self.wired.is_kept(variable, keeper.holder()),
        };
        if is_kept { count } else { 0 }
    }

    /// Whether there is time left for something that is about so many tables, goes through so many rows and has so many
    /// written down.
    ///
    /// The variable is only named if there is not.
    pub(super) fn allows_work(
        &mut self,
        variable: ItemId,
        (tables, rows, written): (usize, usize, usize),
    ) -> bool {
        let work = rows.div_ceil(ROWS_A_PIECE) + written.div_ceil(WRITTEN_A_PIECE);
        let work = u32::try_from(work).unwrap_or(u32::MAX);
        (1..=self.table_limits().tables).contains(&tables)
            && written <= MOST_WRITTEN
            && self.admits_work(
                work,
                "array work budget",
                About::new("array", variable.get()),
            )
    }

    /// Does something with a table something has, if there is room for what comes of it: `what` is told how many numbers
    /// there can be then. It says what `what` did, and how many rows there are.
    fn change_table<T>(
        &mut self,
        (target, variable): (Target, ItemId),
        scene: &Scene,
        what: impl FnOnce(&mut Table, usize, &mut Chance) -> Option<(T, Vec<u16>)>,
    ) -> Option<(T, usize)> {
        if !self.may_change(target, variable) {
            return None;
        }
        // Where the room has none yet, this is the one it has from now on.
        let table = self.table_at(target, variable, scene)?;
        let cells = self.table_limits().cells;
        let place = match target {
            Target::Occasion => {
                drop(table);
                let table = self.wired.scopes.table_mut(scene.scope, variable)?;
                let (outcome, _) = what(Arc::make_mut(table), cells, &mut self.chance)?;
                return Some((outcome, table.len()));
            }
            Target::Lasting(keeper) => (keeper, variable),
        };
        let (now, row) = (table.cells(), table.layout().columns.len());
        // No more than one row is ever put in at once.
        let cells = if self.has_room_for(place, now + row) {
            cells
        } else {
            cells.min(now)
        };
        // Unless somebody else still has it, there is no need for another to take its place.
        let table = self.wired.values.table_mut(place, table);
        let (outcome, touched) = what(Arc::make_mut(table), cells, &mut self.chance)?;
        let length = table.len();
        self.note_table(place, Some(touched));
        Some((outcome, length))
    }

    /// Does something with one number in a table, and says what has become of it and how many rows there are then.
    pub(super) fn change_number(
        &mut self,
        of: (Target, ItemId),
        cell: (u16, i32),
        step: (Operation, i64),
        scene: &Scene,
    ) -> Option<(Exchange, usize)> {
        self.change_table(of, scene, |table, cells, chance| {
            let exchange = table.change(cell, step, cells, |below| {
                let below = usize::try_from(below).unwrap_or(usize::MAX);
                i64::try_from(chance.below(below)).unwrap_or(i64::MAX)
            })?;
            Some((exchange, vec![exchange.row]))
        })
    }

    /// Has the triggers go off that wait for what has become of a table.
    pub(super) fn tell_of_table(
        &mut self,
        variable: ItemId,
        bearer: Bearer,
        news: TableNews,
        scene: &Scene,
    ) {
        let event = self.table_event(variable, bearer, news);
        self.interject(&Event {
            who: event.who.or(scene.event.who),
            scope: scene.scope,
            ..event.by_wired()
        });
    }

    /// What has become of a table, as something that triggers wait for.
    pub(super) fn table_event(&self, variable: ItemId, bearer: Bearer, news: TableNews) -> Event {
        let who = match bearer.target {
            Target::Lasting(keeper @ Keeper::Somebody(_)) => self.who_is(keeper),
            _ => None,
        };
        let item = match bearer.target {
            Target::Lasting(Keeper::Piece(id)) => Some(id),
            _ => None,
        };
        let varied = Varied {
            variable: Variable::Made(variable),
            holder: bearer.target.holder(),
            became: Moments::NONE,
            numbers: (0, 0),
            origin: self.wired.values.origin(),
            table: Some(news),
        };
        Event {
            varied: Some(varied),
            item,
            ..Event::new(Cause::Varied, who)
        }
    }

    /// Whether there is time left to give or take the tables of a variable.
    fn allows_handing_over(&mut self, variable: ItemId, bearers: &[Bearer], scene: &Scene) -> bool {
        let written = bearers.iter().map(|bearer| {
            let cells = self.table_at(bearer.target, variable, scene);
            let cells = cells.map_or(0, |table| table.cells());
            self.written(bearer.target, variable, 1 + cells)
        });
        let written = written.sum();
        self.allows_work(variable, (bearers.len(), 0, written))
    }

    /// Gives a table to whatever an effect is about. It has nothing in it then: what has one already only gets it anew
    /// if there is something in that, and if that is wanted.
    pub(in crate::room::wired::variables) fn give_table(
        &mut self,
        scene: &Scene,
        what: &Subject,
        replaces: bool,
    ) {
        let Some(variable) = what.made() else {
            return;
        };
        let bearers = self.bearers(what, scene);
        if !self.allows_handing_over(variable, &bearers, scene) {
            return;
        }
        for bearer in bearers {
            let Some(layout) = self.wired.layout(variable, what.holder).map(Arc::clone) else {
                return;
            };
            let length = match bearer.target {
                Target::Occasion => {
                    let table = self.wired.scopes.table(scene.scope, variable);
                    table.map(|table| table.len())
                }
                Target::Lasting(_) => {
                    let table = self.table_at(bearer.target, variable, scene);
                    table.map(|table| table.len())
                }
            };
            if length.is_some_and(|length| length == 0 || !replaces)
                || !self.may_change(bearer.target, variable)
            {
                continue;
            }
            let table = Arc::new(Table::new(layout));
            match bearer.target {
                Target::Occasion => {
                    let scopes = &mut self.wired.scopes;
                    scopes.give_table(scene.scope, variable, table);
                }
                Target::Lasting(keeper) => {
                    let place = (keeper, variable);
                    if !self.has_room_for(place, 0) {
                        continue;
                    }
                    self.wired.values.put_table(place, table);
                    self.note_table(place, None);
                }
            }
            let news = length.map_or_else(TableNews::created, |length| {
                TableNews::handled(Handling::Clear, (0, 0), (length, 0))
            });
            self.tell_of_table(variable, bearer, news, scene);
        }
    }

    /// Takes a table from whatever an effect is about. No trigger hears of it.
    pub(in crate::room::wired::variables) fn take_table(&mut self, scene: &Scene, what: &Subject) {
        let Some(variable) = what.made() else {
            return;
        };
        let bearers = self.bearers(what, scene);
        if !self.allows_handing_over(variable, &bearers, scene) {
            return;
        }
        for bearer in bearers {
            match bearer.target {
                Target::Occasion => self.wired.scopes.take_table(scene.scope, variable),
                Target::Lasting(keeper) => {
                    let place = (keeper, variable);
                    if self.may_write(place)
                        && self.table_at(bearer.target, variable, scene).is_some()
                        && self.wired.values.take_table(place).is_some()
                        && self.wired.is_kept(variable, keeper.holder())
                    {
                        self.note(VariableEntry::Untabled(keeper, variable));
                    }
                }
            }
        }
    }

    /// Changes a number in the tables of whatever an effect is about.
    pub(in crate::room::wired::variables) fn change_cells(
        &mut self,
        scene: &Scene,
        what: &Subject,
        operation: Operation,
        by: &Operand,
    ) {
        let address = what.cell.clone().unwrap_or_default();
        let (Some(variable), Some(layout)) = (what.made(), self.layout_of(what).map(Arc::clone))
        else {
            return;
        };
        if !layout.has(address.column) {
            return;
        }
        let bearers = self.bearers(what, scene);
        let rows = bearers.iter().map(|bearer| {
            let table = self.table_at(bearer.target, variable, scene);
            table.map_or(0, |table| table.len())
        });
        let rows = rows.sum();
        let written = bearers.iter().map(|bearer| {
            let columns = layout.columns.len();
            self.written(bearer.target, variable, columns + 1)
        });
        let written = written.sum();
        if !self.allows_work(variable, (bearers.len(), rows, written)) {
            return;
        }
        for bearer in bearers {
            let items = &what.furni.items;
            let place = self.row_at(&address, items, &layout, bearer, scene);
            let Some(place) = place else {
                continue;
            };
            let Some(other) = self.other_number((what, by), operation, bearer, scene) else {
                continue;
            };
            let before = self.table_at(bearer.target, variable, scene);
            let before = before.map_or(0, |table| table.len());
            let of = (bearer.target, variable);
            let cell = (place, address.column);
            if let Some((exchange, after)) = self.change_number(of, cell, (operation, other), scene)
            {
                let news = TableNews::number(address.column, exchange, (before, after));
                self.tell_of_table(variable, bearer, news, scene);
            }
        }
    }

    /// The number that goes with what is done to one in a table.
    fn other_number(
        &mut self,
        (what, by): (&Subject, &Operand),
        operation: Operation,
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<i64> {
        if operation.is_alone() {
            return Some(0);
        }
        if !by.is_variable {
            return Some(by.in_table);
        }
        if self.layout_of(&by.what).is_some() {
            return self.number_in_table(&by.what, bearer, scene);
        }
        let references = self.references_for(what, operation, by, scene);
        references?.number(bearer.target, 0, &mut self.chance)
    }

    /// Does what an effect does with the rows of tables: first with those of all it is about, and then triggers hear of
    /// it. Says whether it could: if the place of a row is not known in one of them nothing is done with any.
    pub(in crate::room::wired) fn keep_up(
        &mut self,
        scene: &Scene,
        id: ItemId,
        upkeep: &Upkeep,
    ) -> bool {
        let what = upkeep.table.subject(&upkeep.items);
        let handling = upkeep.handling;
        let (Some(variable), Some(layout)) = (what.made(), self.layout_of(&what).map(Arc::clone))
        else {
            return true;
        };
        if !handling.is_for(layout.rows) {
            return true;
        }
        let bearers = self.bearers_of(&upkeep.table, &upkeep.items, scene);
        let places = bearers
            .iter()
            .map(|&bearer| self.places((upkeep, &layout), bearer, scene));
        let Some(places) = places.collect::<Option<Vec<_>>>() else {
            return false;
        };
        let prepared = bearers
            .into_iter()
            .zip(places)
            .filter_map(|(bearer, places)| self.prepare((upkeep, &layout), bearer, places, scene));
        let prepared: Vec<Prepared> = prepared.collect();
        let rows = prepared.iter().map(|own| own.length).sum();
        let written = prepared.iter().map(|own| {
            let moved = moved(handling, own.places, own.length);
            let count = moved * layout.columns.len() * 2 + 1;
            self.written(own.bearer.target, variable, count)
        });
        let written = written.sum();
        if !self.allows_work(variable, (prepared.len(), rows, written)) {
            return true;
        }

        let mut news = Vec::new();
        for own in prepared {
            let of = (own.bearer.target, variable);
            let handled = self.change_table(of, scene, |table, cells, chance| {
                let shuffle = |rows: &mut Vec<_>| chance.shuffle(rows);
                let touched = table.handle(handling, own.places, own.numbers, cells, shuffle)?;
                Some(((), touched))
            });
            if let Some(((), length)) = handled {
                let own_news = TableNews::handled(handling, own.places, (own.length, length));
                news.push((own.bearer, own_news));
            }
        }
        let has_changed = !news.is_empty();
        for (bearer, news) in news {
            self.tell_of_table(variable, bearer, news, scene);
        }
        // One that had to wait lights up a second time.
        if has_changed {
            self.flash(id);
        }
        true
    }

    /// The places in one table an effect goes by, if they are known. Those it does not go by are nothing.
    fn places(
        &self,
        (upkeep, layout): (&Upkeep, &Layout),
        bearer: Bearer,
        scene: &Scene,
    ) -> Option<(u16, u16)> {
        let items = &upkeep.items;
        let (takes_first, takes_second) = upkeep.handling.takes_places();
        let place = |is_taken: bool, address| {
            if is_taken {
                self.row_at(address, items, layout, bearer, scene)
            } else {
                Some(0)
            }
        };
        Some((
            place(takes_first, &upkeep.first)?,
            place(takes_second, &upkeep.second)?,
        ))
    }

    /// What an effect does with the rows of one table, if all the numbers it goes by are there.
    fn prepare(
        &self,
        (upkeep, layout): (&Upkeep, &Layout),
        bearer: Bearer,
        places: (u16, u16),
        scene: &Scene,
    ) -> Option<Prepared> {
        let variable = upkeep.table.variable?;
        let items = &upkeep.items;
        let numbers = upkeep.handling.takes_numbers().then(|| {
            let columns = layout.columns.iter();
            let numbers = columns.map(|column| match upkeep.number_in(column.number) {
                Some(amount) => self.amount(amount, items, bearer, scene),
                None => Some(0),
            });
            numbers.collect::<Option<Vec<i64>>>()
        });
        let numbers = match numbers {
            Some(None) => return None,
            Some(numbers) => numbers,
            None => None,
        };
        let table = self.table_at(bearer.target, variable, scene);
        Some(Prepared {
            bearer,
            places,
            numbers,
            length: table.map_or(0, |table| table.len()),
        })
    }
}
