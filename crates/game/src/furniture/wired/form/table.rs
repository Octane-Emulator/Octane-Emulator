//! The forms of boxes that lay out tables or do something with them.

use serde::de::DeserializeOwned;

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::wired::setup::Setup;
use crate::furniture::wired::table::{
    Address, Amount, Bookmark, Criterion, Description, Handling, Layout, LayoutFault, Named, Owned,
    Share, State, Survey, Upkeep, Which,
};
use crate::furniture::wired::variable::{Holder, Maker, Order, Subject, Variable};

/// Why a box that does something with tables cannot do that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableFault {
    /// Its form cannot be made out.
    Upkeep,
    /// The same of one that marks a row.
    Bookmark,
    /// No table was chosen.
    NoTable,
    /// Nothing of the sort can be done with rows that lie like that.
    Handling,
    /// What was typed is no place in a table.
    Place,
    /// It is one behind the last there is room for.
    PlaceBeyond,
    /// It goes by a variable that is no number.
    NoNumber,
    /// There is no such column.
    NoColumn,
    /// What is to be in a column is no number.
    Input,
    /// Something is said of more columns than there can be.
    TooManyInputs,
    /// It would wait for less than nothing.
    Delay,
    /// Something that was picked is not in the room.
    Missing,
    /// The variable a row is to be marked with is none that goes with an occasion and is a number.
    NoName,
    /// Another row is marked with it on the same square.
    NameTaken,
    /// It does not say what is to be so of a row, or too much, or not all of it.
    Criteria,
    /// It says it of a column there is not, or not how it has to compare.
    Criterion,
    /// What it has to compare with is no number.
    CriterionNumber,
}

impl TableFault {
    /// What whoever has filled in the form is told.
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Upkeep => "Invalid Modify Array data",
            Self::Bookmark => "Invalid Array Capturer data",
            Self::NoTable => "Choose an array variable",
            Self::Handling => "Invalid operation for this array mode",
            Self::Place => "Invalid array index",
            Self::PlaceBeyond => "Array index is outside the configured maximum",
            Self::NoNumber => "Choose a scalar variable with a value",
            Self::NoColumn => "Unknown array field",
            Self::Input => "Invalid array field input",
            Self::TooManyInputs => "Too many array field values",
            Self::Delay => "Delay too long",
            Self::Missing => "Selected furni is no longer in the room",
            Self::NoName => "Choose a scalar Context variable with a value",
            Self::NameTaken => "Context capture variable is already used in this Wired stack",
            Self::Criteria => "Add between 1 and 8 valid criteria",
            Self::Criterion => "Invalid array criterion",
            Self::CriterionNumber => "Invalid array criterion reference",
        }
    }
}

impl From<TableFault> for Fault {
    fn from(fault: TableFault) -> Self {
        Self::Table(fault)
    }
}

/// What there is of a variable already, which matters if it is to be laid out otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Holdings {
    /// Whether anything has a number of it.
    pub has_numbers: bool,
    /// How many rows there are in the longest table.
    pub rows: usize,
}

impl Holdings {
    /// Nothing at all.
    pub(super) const NONE: Self = Self {
        has_numbers: false,
        rows: 0,
    };

    /// Whether a variable can be laid out like that from now on, and last for good or not, where it was as it is
    /// `before`.
    fn allow(
        self,
        before: (Option<&Layout>, bool),
        after: (Option<&Layout>, bool),
        cells: usize,
    ) -> Result<(), LayoutFault> {
        let fits = match (before.0, after.0) {
            (None, None) => return Ok(()),
            (None, Some(_)) if self.has_numbers => return Err(LayoutFault::HasNumbers),
            (Some(before), Some(after)) => {
                if self.rows * after.columns.len() > cells {
                    return Err(LayoutFault::TooManyCells);
                }
                before.fits_in(after)
            }
            _ => false,
        };
        if self.rows > 0 && !fits {
            return Err(LayoutFault::HasRows);
        }
        if self.rows > 0 && before.0.is_some() && before.1 != after.1 {
            return Err(LayoutFault::HasRowsThatLast);
        }
        Ok(())
    }
}

impl Terms<'_> {
    /// Whether a box can go by this for a number.
    fn has_number(&self, named: &Named) -> bool {
        named.is_known(|holder, item| self.makes(holder, item))
    }

    /// Whether there can be such a row in a table, by a variable that is there if it goes by one.
    fn has_row(&self, address: &Address, table: &Layout) -> bool {
        address.is_row_of(table)
            && match address.place() {
                Some(Err(named)) => self.has_number(named),
                _ => true,
            }
    }

    /// Whether something can be a number.
    fn has_amount(&self, amount: &Amount) -> bool {
        match amount.number() {
            Some(Ok(_)) => true,
            Some(Err((named, address))) => {
                let holder = named.holder();
                let table = named
                    .item()
                    .filter(|_| named.fact().is_none() && named.mark().is_none());
                let table = table.and_then(|item| self.table(holder, &Variable::Made(item)));
                table.map_or_else(
                    || self.has_number(named),
                    |table| table.has(address.column) && self.has_row(address, table),
                )
            }
            None => false,
        }
    }

    /// Whether a table can be searched by all of this, or what is wrong with it.
    fn check_criteria(&self, criteria: &[Criterion], table: &Layout) -> Result<(), TableFault> {
        for criterion in criteria {
            if !table.has(criterion.column) {
                return Err(TableFault::Criterion);
            }
            if !self.has_amount(&criterion.with) {
                return Err(TableFault::CriterionNumber);
            }
        }
        Ok(())
    }

    /// The table of a variable, if it is one.
    pub(super) fn table_of(&self, what: &Subject) -> Option<&Layout> {
        self.table(what.holder, what.variable.as_ref()?)
    }
}

/// Whether there are as many criteria as there can be, and each says something.
fn are_there(criteria: &[Criterion]) -> bool {
    (1..=Layout::MOST_COLUMNS).contains(&criteria.len())
        && criteria.iter().all(Criterion::says_something)
}

impl Reading<'_> {
    /// What was typed for a box that makes a variable: its name, or a whole description.
    pub(super) fn description(&self) -> Result<Description, Fault> {
        let text = &self.form.text;
        if text.trim_matches(|c| c <= ' ').starts_with('{') {
            serde_json::from_str(text).map_err(|_| Fault::Description)
        } else {
            Ok(Description::named(text))
        }
    }

    /// How a variable is to be laid out, if it is to be a table.
    pub(super) fn layout(
        description: &Description,
        maker: &Maker,
        before: &Setup,
        terms: &Terms<'_>,
    ) -> Result<Option<Layout>, LayoutFault> {
        let was = before.made();
        let table = was.and_then(|was| was.table.as_deref());
        let lasted = was.is_some_and(|was| was.lasts.is_kept());
        let limits = terms.limits.tables;
        // One that has room for more than there can be now may stay so.
        let most = limits.rows.max(table.map_or(0, |table| table.most));
        let layout = Layout::described(description, most)?;
        let after = (layout.as_ref(), maker.lasts.is_kept());
        let holdings = terms.holdings;
        holdings.allow((table, lasted), after, limits.cells)?;
        Ok(layout)
    }

    /// Where in tables something is that such a form says after what else was typed, if it says so in a way that can be
    /// made out.
    pub(super) fn cells<T: DeserializeOwned + Default>(text: Option<&str>) -> Option<T> {
        match text.map(|text| text.trim_matches(|c| c <= ' ')) {
            None | Some("") => Some(T::default()),
            // A list would do as well for all that reads this.
            Some(text) if text.starts_with('{') => serde_json::from_str(text).ok(),
            Some(_) => None,
        }
    }

    /// The part of what was typed that says where in a table something is: all of it, or what comes after a variable.
    pub(super) fn cell_text(&self) -> Option<&str> {
        let text = &self.form.text;
        match text.split_once('\t') {
            Some((_, after)) => Some(after),
            None => Variable::are_sent(&self.form.variables).then_some(text),
        }
    }

    /// What was picked, all of which has to be there.
    fn picked_for_tables(&self) -> Result<Vec<ItemId>, TableFault> {
        if self.picks.iter().any(|&item| self.item(item).is_none()) {
            return Err(TableFault::Missing);
        }
        Ok(self.picks.clone())
    }

    /// The table that was chosen, by the first number on the form for what has it.
    fn chosen_table<'t>(
        &self,
        variable: Option<ItemId>,
        source: usize,
        terms: &'t Terms<'_>,
    ) -> Option<(Owned, &'t Layout)> {
        let number = |index: usize| self.number(index).unwrap_or_default();
        let holder = Holder::on_a_table(number(0));
        let table = terms.table(holder, &Variable::Made(variable?))?;
        Some((Owned::new(holder, variable, number(source)), table))
    }

    pub(super) fn upkeep(&self, terms: &Terms<'_>) -> Result<Upkeep, TableFault> {
        let typed = Upkeep::typed(&self.form.text).filter(|_| self.form.numbers.len() >= 3);
        let typed = typed.ok_or(TableFault::Upkeep)?;
        let table = self.chosen_table(typed.table.variable, 2, terms);
        let (owned, table) = table.ok_or(TableFault::NoTable)?;
        let handling = self.number(1).and_then(Handling::of);
        let handling = handling.filter(|handling| handling.is_for(table.rows));
        let handling = handling.ok_or(TableFault::Handling)?;

        let has_all_numbers = typed.has_all_numbers();
        let has_too_many = typed.numbers.len() > Layout::MOST_COLUMNS;
        let (first, second) = (typed.first.clone(), typed.second.clone());
        let upkeep = Upkeep {
            table: owned,
            handling,
            ..typed.simplified()
        };
        let (takes_first, takes_second) = handling.takes_places();
        let places = [
            (takes_first, first, &upkeep.first),
            (takes_second, second, &upkeep.second),
        ];
        for (_, typed, place) in places.into_iter().filter(|(is_taken, ..)| *is_taken) {
            match typed.place() {
                None => return Err(TableFault::Place),
                Some(Ok(_)) if !place.is_row_of(table) => return Err(TableFault::PlaceBeyond),
                Some(Err(_)) if !terms.has_row(place, table) => return Err(TableFault::NoNumber),
                _ => {}
            }
        }
        if has_too_many {
            return Err(TableFault::TooManyInputs);
        }
        if !has_all_numbers {
            return Err(TableFault::Input);
        }
        if handling.takes_numbers() {
            for (column, amount) in &upkeep.numbers {
                if !table.has(*column) {
                    return Err(TableFault::NoColumn);
                }
                if !terms.has_amount(amount) {
                    return Err(TableFault::Input);
                }
            }
        }
        if self.form.delay < 0 {
            return Err(TableFault::Delay);
        }
        Ok(Upkeep {
            items: self.picked_for_tables()?,
            ..upkeep
        })
    }

    /// What a condition asks of tables. Whoever fills it in is not told what is wrong with it.
    pub(super) fn survey(&self, terms: &Terms<'_>) -> Option<Survey> {
        let typed = Survey::typed(&self.form.text).filter(|_| self.form.numbers.len() >= 9)?;
        let (owned, table) = self.chosen_table(typed.table.variable, 1, terms)?;
        let number = |index: usize| self.number(index).unwrap_or_default();
        let order = number(8);
        let survey = Survey {
            table: owned,
            is_about_state: number(2) == 1,
            is_about_one: number(3) == 1,
            is_any_enough: number(4) == 1,
            share: Share::of(number(5)),
            state: State::of(number(7)),
            order: Order::of(order),
            quantifier: self.quantifier(),
            items: self.picked_for_tables().ok()?,
            ..typed.clone().simplified()
        };
        let is_fine = if survey.is_about_state {
            let is_amount = typed.with.says_something() && terms.has_amount(&survey.with);
            !survey.state.is_number() || is_amount
        } else {
            let is_fine = if survey.is_about_one {
                typed.place.place().is_some() && terms.has_row(&survey.place, table)
            } else {
                let is_amount = typed.count.says_something() && terms.has_amount(&survey.count);
                !survey.share.takes_number() || is_amount
            };
            is_fine
                && are_there(&typed.criteria)
                && terms.check_criteria(&survey.criteria, table).is_ok()
        };
        is_fine.then_some(survey)
    }

    pub(super) fn bookmark(&self, terms: &Terms<'_>) -> Result<Bookmark, TableFault> {
        let typed = Bookmark::typed(&self.form.text).filter(|_| self.form.numbers.len() >= 5);
        let typed = typed.ok_or(TableFault::Bookmark)?;
        let table = self.chosen_table(typed.table.variable, 1, terms);
        let (owned, table) = table.ok_or(TableFault::NoTable)?;
        let name = typed
            .name
            .filter(|&name| terms.makes(Holder::Context, name));
        let name = name.ok_or(TableFault::NoName)?;
        if terms.marks_already(name) {
            return Err(TableFault::NameTaken);
        }
        let number = |index: usize| self.number(index).unwrap_or_default();
        let is_search = number(2) == 1;
        let has_criteria = are_there(&typed.criteria);
        let says_place = typed.place.place().is_some();
        let mark = Bookmark {
            table: owned,
            name: Some(name),
            is_search,
            which: Which::of(number(3)),
            is_any_enough: number(4) == 1,
            ..typed.simplified()
        };
        if is_search {
            if !has_criteria {
                return Err(TableFault::Criteria);
            }
            terms.check_criteria(&mark.criteria, table)?;
        } else if !says_place || !terms.has_row(&mark.place, table) {
            return Err(TableFault::Place);
        }
        Ok(Bookmark {
            items: self.picked_for_tables()?,
            ..mark
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Description, Holdings, Layout, LayoutFault};

    fn layout(rows: u16, columns: &[i32]) -> Option<Layout> {
        let columns: Vec<String> = columns
            .iter()
            .map(|number| format!(r#"{{"id":{number},"name":"c{number}"}}"#))
            .collect();
        let columns = columns.join(",");
        let text = format!(
            r#"{{"valueShape":"array","arrayFormat":"record","maxEntries":{rows},"nextFieldId":0,"fields":[{columns}]}}"#
        );
        let description: Description = serde_json::from_str(&text).ok()?;
        Layout::described(&description, 100).ok()?
    }

    #[test]
    fn a_table_with_something_in_it_can_only_grow() {
        let rows = Holdings {
            rows: 3,
            ..Holdings::default()
        };
        let (small, wide, long) = (layout(5, &[1]), layout(5, &[1, 2]), layout(9, &[1]));
        let allow = |before: &Option<Layout>, after: &Option<Layout>, is_kept, cells| {
            rows.allow((before.as_ref(), false), (after.as_ref(), is_kept), cells)
        };
        assert_eq!(allow(&small, &wide, false, 6), Ok(()));
        assert_eq!(
            allow(&small, &wide, false, 5),
            Err(LayoutFault::TooManyCells)
        );
        assert_eq!(allow(&small, &long, false, 6), Ok(()));
        assert_eq!(allow(&wide, &small, false, 6), Err(LayoutFault::HasRows));
        assert_eq!(allow(&long, &small, false, 6), Err(LayoutFault::HasRows));
        assert_eq!(allow(&small, &None, false, 6), Err(LayoutFault::HasRows));
        assert_eq!(
            allow(&small, &long, true, 6),
            Err(LayoutFault::HasRowsThatLast)
        );
    }

    #[test]
    fn a_variable_that_something_has_a_number_of_is_no_table() {
        let numbers = Holdings {
            has_numbers: true,
            rows: 0,
        };
        let table = layout(5, &[1]);
        let after = (table.as_ref(), true);
        let allowed = numbers.allow((None, true), after, 9);
        assert_eq!(allowed, Err(LayoutFault::HasNumbers));
        assert_eq!(numbers.allow((None, true), (None, false), 9), Ok(()));
        assert_eq!(numbers.allow(after, (None, false), 9), Ok(()));
    }
}
