//! The forms of boxes that make variables, and of those that do something with them.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::kind::BoxKind;
use crate::furniture::wired::setup::{Check, Deed, Setup};
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::wired::table::{Cells, ChangeCells, CompareCells, RowCell, TableWatch};
use crate::furniture::wired::variable::{
    Age, Having, Holder, Maker, Moments, Operand, Operation, Order, Origins, Rank, Ranking,
    Subject, Unit, Variable, VariableWatch,
};
use crate::furniture::{ItemId, Nature};

/// The greatest number a variable can be compared with, below zero as well.
const GREATEST: i32 = 1_000_000_000;

/// How many boxes a trigger can wait for at once.
const WATCHED: usize = 20;

/// The furniture there is of two lots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lot {
    First,
    Second,
}

impl Lot {
    const fn index(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
        }
    }
}

impl Reading<'_> {
    /// What a box is to make.
    pub(super) fn maker(
        &self,
        of: Holder,
        before: &Setup,
        terms: &Terms<'_>,
    ) -> Result<Maker, Fault> {
        let description = self.description()?;
        let name = Maker::typed_name(&description.name, terms.names()).map_err(Fault::Name)?;
        let number = |index: usize| self.number(index).unwrap_or_default();
        let maker = match of {
            Holder::User => Maker::new(of, name, number(1) == 1, number(0)),
            Holder::Furni => Maker::new(of, name, number(0) == 1, number(1)),
            Holder::Room => Maker::new(of, name, true, number(0)),
            Holder::Context => Maker::new(of, name, number(0) == 1, 0),
        };
        let was_kept = matches!(before, Setup::Maker(before) if before.lasts.is_kept());
        if maker.lasts.is_kept() && !was_kept && terms.is_full(of) {
            return Err(Fault::TooManyLasting);
        }
        let layout = Self::layout(&description, &maker, before, terms);
        Ok(maker.laid_out(layout.map_err(Fault::Layout)?))
    }

    /// The variable that was chosen in some place, or typed by an older client.
    fn chosen(&self, index: usize, typed: Option<&str>) -> Option<Variable> {
        self.variable(index, typed.unwrap_or_default())
    }

    /// The same, where a box that makes one was typed by its number and nothing else.
    fn chosen_or_numbered(&self, typed: &str) -> Option<Variable> {
        let is_sent = Variable::are_sent(&self.form.variables);
        let is_named = || matches!(Variable::stored(typed), Some(Variable::BuiltIn(_)));
        if is_sent || is_named() {
            self.variable(0, typed)
        } else {
            typed_number(typed)
        }
    }

    /// The second variable of a box that knows it by the box that makes it.
    fn second(&self, typed: Option<&str>) -> Option<Variable> {
        if Variable::are_sent(&self.form.variables) {
            let named = self.form.variables.get(1);
            let named = named.and_then(|name| Variable::sent(name));
            named.filter(|variable| matches!(variable, Variable::Made(_)))
        } else {
            typed_number(typed.unwrap_or_default())
        }
    }

    /// A number that is sent in two halves.
    fn long(&self, index: usize) -> i64 {
        let (Some(high), Some(low)) = (self.number(index), self.number(index + 1)) else {
            return 0;
        };
        (i64::from(high) << 32) | i64::from(low.cast_unsigned())
    }

    /// The same where a half that is missing is nothing.
    fn long_at_least(&self, index: usize) -> i64 {
        let half = |index: usize| i64::from(self.number(index).unwrap_or_default());
        (half(index) << 32) | (half(index + 1) & i64::from(u32::MAX))
    }

    pub(super) fn whole(&self, index: usize) -> i32 {
        let number = self
            .long(index)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        i32::try_from(number).unwrap_or_default()
    }

    /// The people of one of two lots. If the box is about one lot no other is sent for it.
    fn people_of(&self, lot: Lot) -> UserSource {
        let lots = self.kind.traits().people;
        let usual = lots.get(lot.index());
        let number = self.form.user_sources.get(lot.index()).copied();
        let number = number.filter(|_| lots.is_empty() || usual.is_some());
        let number = number.or(usual.map(|lot| lot.usual));
        number.and_then(UserSource::of).unwrap_or_default()
    }

    /// Where the furniture of one of two lots comes from, neither of which can go by what was picked for the
    /// other.
    fn furni_of(&self, lot: Lot) -> FurniSource {
        match (self.furni_source(lot.index()), lot) {
            (FurniSource::SecondPicks, Lot::First) | (FurniSource::Picked, Lot::Second) => {
                FurniSource::Trigger
            }
            (source, _) => source,
        }
    }

    /// A variable and what has it, without what was picked for that.
    fn subject(&self, variable: Option<Variable>, holder: Holder, lot: Lot) -> Subject {
        Subject {
            variable,
            holder,
            furni: Picks {
                source: self.furni_of(lot),
                items: Vec::new(),
            },
            users: self.people_of(lot),
            cell: None,
        }
    }

    /// The same with what was picked, if it goes by that.
    fn with_picks(&self, subject: Subject, lot: Lot) -> Subject {
        let picks = match (lot, subject.furni.source) {
            (Lot::First, FurniSource::Picked) => &self.picks,
            (Lot::Second, FurniSource::SecondPicks) => &self.second_picks,
            _ => return subject,
        };
        if subject.holder != Holder::Furni {
            return subject;
        }
        Subject {
            furni: Picks {
                items: picks.clone(),
                ..subject.furni
            },
            ..subject
        }
    }

    /// The same for an effect, for which all of it has to be there.
    fn with_all_picks(&self, subject: Subject, lot: Lot) -> Result<Subject, Fault> {
        let subject = self.with_picks(subject, lot);
        let mut items = subject.furni.items.iter();
        match items.find(|&&id| self.item(id).is_none()) {
            Some(&id) => Err(Fault::Missing(id)),
            None => Ok(subject),
        }
    }

    /// The same for a condition, which leaves out what is not.
    fn with_present_picks(&self, subject: Subject, lot: Lot) -> Subject {
        let mut subject = self.with_picks(subject, lot);
        subject.furni.items.retain(|&id| self.item(id).is_some());
        subject
    }

    fn holder(&self, index: usize) -> Holder {
        self.number(index).map_or(Holder::User, Holder::sent)
    }

    /// The variable that a selector or an extra goes by, all of which the room has to know.
    fn known(
        &self,
        index: usize,
        of: Holder,
        has_number: bool,
        terms: &Terms<'_>,
    ) -> Option<Variable> {
        let typed = self.form.text.split('\t').nth(index);
        let variable = self.chosen(index, typed);
        variable.filter(|variable| terms.knows(of, variable, has_number))
    }

    /// What has the variable that a selector or an extra goes by, with what was picked for that. If it is
    /// picked it is known as the second lot, for want of a first.
    fn other_subject(
        &self,
        variable: Option<Variable>,
        holder: Holder,
        source: FurniSource,
        is_used: bool,
    ) -> Subject {
        let is_picked = is_used && holder == Holder::Furni && source == FurniSource::SecondPicks;
        Subject {
            variable,
            holder,
            furni: Picks {
                source,
                items: if is_picked {
                    self.present(&self.picks)
                } else {
                    Vec::new()
                },
            },
            users: self.people_of(Lot::First),
            cell: None,
        }
    }

    /// What a selector goes by that finds what has a variable.
    pub(super) fn having(&self, of: Holder, terms: &Terms<'_>) -> Result<Having, Fault> {
        let mode = self.number(1).unwrap_or_default();
        let (by_number, is_variable) = (matches!(mode, 1 | 2), mode == 2);
        let variable = self.known(0, of, by_number, terms);
        let holder = self.holder(4);
        let other = self.known(1, holder, true, terms);
        if variable.is_none() || (is_variable && other.is_none()) {
            return Err(self.incomplete());
        }
        let typed = self.form.text.split('\t').nth(1);
        let other = other.or_else(|| self.chosen(1, typed));
        let source = match self.furni_source(0) {
            FurniSource::Picked => FurniSource::Trigger,
            source => source,
        };
        let number = self.long_at_least(2);
        let number = number.clamp(i32::MIN.into(), i32::MAX.into());
        Ok(Having {
            of,
            variable,
            by_number,
            order: Order::sent(self.number(0).unwrap_or(2)),
            with: Operand {
                is_variable,
                number: i32::try_from(number).unwrap_or_default(),
                in_table: 0,
                what: self.other_subject(other, holder, source, is_variable),
                is_own: is_variable && self.is_ticked(5),
            },
        })
    }

    /// What an extra goes by that leaves only the first in the order of a variable.
    pub(super) fn ranking(&self, of: Holder, terms: &Terms<'_>) -> Result<Ranking, Fault> {
        let is_variable = self.is_ticked(2);
        let variable = self.known(0, of, false, terms);
        let holder = self.holder(3);
        let other = self.known(1, holder, true, terms);
        if variable.is_none() || (is_variable && other.is_none()) {
            return Err(Fault::Variable);
        }
        let typed = self.form.text.split('\t').nth(1);
        let other = other.or_else(|| self.chosen(1, typed));
        // Here the client knows what was picked as the first lot.
        let source = match self.furni_source(0) {
            FurniSource::Picked => FurniSource::SecondPicks,
            source => source,
        };
        Ok(Ranking {
            of,
            variable,
            rank: Rank::of(self.number(1).unwrap_or_default()),
            amount: Operand {
                is_variable,
                number: Ranking::amount(self.number(0).unwrap_or(1)),
                in_table: 0,
                what: self.other_subject(other, holder, source, is_variable),
                is_own: false,
            },
        })
    }

    pub(super) fn give(&self, terms: &Terms<'_>) -> Result<Deed, Fault> {
        let mut typed = self.form.text.splitn(2, '\t');
        let variable = self.chosen_or_numbered(typed.next().unwrap_or_default());
        let mut holder = self.holder(0);
        let mut variable = variable;
        if variable.is_none() && holder != Holder::Room && !self.names_built_in() {
            // The oldest clients had the box that makes it picked.
            let first = self.form.picks.first().map(|&id| ItemId::new(id));
            if let Some(id) = first.filter(|&id| self.makes_for_people(id)) {
                variable = Some(Variable::Made(id));
                holder = Holder::User;
            }
        }
        let what = self.subject(variable, holder, Lot::First).handed_over(true);
        terms.check_rights(&what)?;
        let what = self.with_all_picks(what, Lot::First)?;
        let is_variable = self.is_ticked(4);
        let reference = self.second(typed.next());
        Ok(Deed::Give {
            number: Operand {
                is_variable,
                number: self.whole(1),
                in_table: 0,
                what: Subject {
                    variable: reference.filter(|_| is_variable),
                    holder: self.number(5).map_or(Holder::Room, Holder::counted),
                    ..what.clone()
                },
                is_own: is_variable && self.is_ticked(6),
            },
            what,
            replaces: self.is_ticked(3),
        })
    }

    /// Whether the variable that was chosen is one that is there by itself.
    fn names_built_in(&self) -> bool {
        let chosen = self.chosen(0, self.form.text.split('\t').next());
        matches!(chosen, Some(Variable::BuiltIn(_)))
    }

    fn makes_for_people(&self, id: ItemId) -> bool {
        let nature = self.item(id).map(|item| item.definition.kind.nature);
        nature == Some(Nature::Wired(Some(BoxKind::Maker(Holder::User))))
    }

    pub(super) fn take(&self, terms: &Terms<'_>) -> Result<Deed, Fault> {
        let variable = self.chosen_or_numbered(&self.form.text);
        let what = self
            .subject(variable, self.holder(0), Lot::First)
            .handed_over(false);
        terms.check_rights(&what)?;
        self.with_all_picks(what, Lot::First).map(Deed::Take)
    }

    pub(super) fn change(&self, terms: &Terms<'_>) -> Result<Deed, Fault> {
        let cells = Self::cells::<ChangeCells>(Some(&self.form.text));
        let cells = Cells::from(cells.ok_or(Fault::Address)?);
        let sent = |index: usize| {
            let named = self.form.variables.get(index);
            named.and_then(|name| Variable::sent(name))
        };
        let is_variable = self.is_ticked(2);
        let what = self.subject(sent(0), self.holder(0), Lot::First);
        let by = self.subject(sent(1), self.holder(5), Lot::Second);
        let is_about_table = cells.are_for((&what, &by), is_variable, terms)?;
        // Where the second is only matters if the first is in a table as well.
        if terms.table_of(&what).is_some() {
            cells.has_second((&by, is_variable), terms)?;
        }
        let in_table = cells.number.unwrap_or_else(|| self.whole(3).into());
        let (first, second) = (cells.first, cells.second);
        let what = self.with_all_picks(what, Lot::First)?;
        let what = Subject {
            cell: is_about_table.then_some(first),
            ..what
        };
        let by = Subject {
            cell: is_about_table.then_some(second),
            ..by
        };
        let is_alike =
            what.holder == by.holder && matches!(what.holder, Holder::User | Holder::Furni);
        Ok(Deed::Change {
            operation: Operation::of(self.number(1).unwrap_or_default()),
            by: Operand {
                is_variable,
                number: self.whole(3),
                in_table: if is_about_table { in_table } else { 0 },
                is_own: is_variable && is_alike && self.is_ticked(6),
                what: if is_variable {
                    self.with_all_picks(by, Lot::Second)?
                } else {
                    by
                },
            },
            what,
        })
    }

    pub(super) fn has(&self, terms: &Terms<'_>) -> Result<Check, Fault> {
        let variable = self.chosen(0, self.form.text.split('\t').next());
        let what = self.subject(variable, self.holder(0), Lot::First);
        let cell = Self::cells::<RowCell>(self.cell_text()).unwrap_or_default();
        let (by_row, address) = cell.parts();
        let table = terms.table_of(&what);
        if by_row && table.is_some_and(|table| !address.is_row_of(table)) {
            return Err(self.incomplete());
        }
        Ok(Check::Has {
            what: Subject {
                cell: Some(address),
                ..self.with_present_picks(what, Lot::First)
            },
            by_row,
            quantifier: self.quantifier(),
        })
    }

    pub(super) fn compares(&self, terms: &Terms<'_>) -> Result<Check, Fault> {
        let text = if Variable::are_sent(&self.form.variables) {
            Some(&*self.form.text)
        } else {
            self.form.text.split('\t').nth(3)
        };
        let cells = Self::cells::<CompareCells>(text).unwrap_or_default();
        let cells = Cells::from(cells);
        let typed: Vec<&str> = self.form.text.split('\t').collect();
        let typed = |index: usize| typed.get(index).copied();
        let what = self.subject(self.chosen(0, typed(0)), self.holder(0), Lot::First);
        let is_variable = self.is_ticked(2);
        let mut with = self.subject(self.chosen(1, typed(1)), self.holder(5), Lot::Second);
        // Clients before this one had these two among the numbers.
        if let Some(users) = self.number(7) {
            with.users = UserSource::of(users).unwrap_or_default();
        }
        if let Some(source) = self.number(8) {
            with.furni.source = match FurniSource::of(source).unwrap_or_default() {
                FurniSource::Picked => FurniSource::Trigger,
                source => source,
            };
        }
        let number = self.long_at_least(3);
        let number = number.clamp((-GREATEST).into(), GREATEST.into());
        let is_fine = cells.are_for((&what, &with), is_variable, terms).is_ok()
            && cells.has_second((&with, is_variable), terms).is_ok();
        if !is_fine {
            return Err(self.incomplete());
        }
        let what = Subject {
            cell: Some(cells.first),
            ..what
        };
        with.cell = Some(cells.second);
        Ok(Check::Compares {
            what: self.with_present_picks(what, Lot::First),
            order: self.number(1).map_or(Order::Same, Order::sent),
            with: Operand {
                is_variable,
                number: i32::try_from(number).unwrap_or_default(),
                in_table: cells.number.unwrap_or(number),
                is_own: is_variable && self.is_ticked(6),
                what: if is_variable {
                    self.with_present_picks(with, Lot::Second)
                } else {
                    with
                },
            },
            quantifier: self.quantifier(),
        })
    }

    pub(super) fn aged(&self) -> Result<Check, Fault> {
        let mut typed = self.form.text.splitn(2, '\t');
        let what = self.subject(self.chosen(0, typed.next()), self.holder(0), Lot::First);
        let is_since_change = self.is_ticked(2);
        if what.holder == Holder::Room && !is_since_change {
            // The room has had its variables for ever.
            return Err(self.incomplete());
        }
        let what = self.with_present_picks(what, Lot::First);
        let variable = self.second(typed.next()).filter(|_| self.is_ticked(6));
        let time = self.long(3).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        Ok(Check::Aged(Age {
            is_older: self.number(1) == Some(2),
            is_since_change,
            time: Operand {
                is_variable: variable.is_some(),
                number: Age::time(i32::try_from(time).unwrap_or_default()),
                in_table: 0,
                what: Subject {
                    variable,
                    holder: self.number(7).map_or(Holder::Room, Holder::counted),
                    ..what.clone()
                },
                is_own: false,
            },
            unit: self.number(5).map_or(Unit::Seconds, Unit::of),
            quantifier: self.quantifier(),
            what,
        }))
    }

    pub(super) fn varied(&self, terms: &Terms<'_>) -> Result<VariableWatch, Fault> {
        let is_ticked = |index: usize| self.number(index).is_none_or(|number| number == 1);
        let kinds = self.number(3).unwrap_or(7);
        let typed = self.form.text.split('\t').next();
        let is_sent = Variable::are_sent(&self.form.variables);
        let first = self.form.variables.first().filter(|_| is_sent);
        let holder = match self.number(6) {
            Some(number) => Holder::sent(number),
            None => first
                .and_then(|name| Holder::named(name))
                .unwrap_or_default(),
        };
        let watch = VariableWatch {
            variable: self.chosen(0, typed),
            holder,
            moments: Moments::of(&[
                (Moments::GOT, is_ticked(0)),
                (Moments::SET, is_ticked(1)),
                (Moments::LOST, is_ticked(2)),
                (Moments::RAISED, kinds & 1 != 0),
                (Moments::LOWERED, kinds & 2 != 0),
                (Moments::SAME, kinds & 4 != 0),
            ]),
            origins: self.number(4).map_or(Origins::ANY, Origins::sent),
            is_by_picks: self.is_ticked(5),
            items: self.present(self.picks.get(..WATCHED).unwrap_or(&self.picks)),
            table: None,
        };
        let watch = watch.settled();
        let named = watch.variable.as_ref().filter(|_| !watch.is_by_picks);
        if matches!(named, Some(Variable::Made(id)) if terms.is_pointer(*id)) {
            return Err(Fault::NotOutOfStacks);
        }
        let table = named.and_then(|variable| terms.table(watch.holder, variable));
        let Some(table) = table else {
            return watch
                .waits()
                .then_some(watch)
                .ok_or_else(|| self.incomplete());
        };
        let rows = TableWatch::typed(self.cell_text().unwrap_or_default());
        let has_column = rows.column() == 0 || table.has(rows.column());
        let is_fine = rows.waits() && has_column;
        is_fine.then_some(rows).ok_or_else(|| self.incomplete())?;
        Ok(VariableWatch {
            table: Some(rows),
            ..watch
        })
    }
}

impl Cells {
    /// Whether the second can be where a number is, which only counts if it `is_variable`.
    fn has_second(
        &self,
        (by, is_variable): (&Subject, bool),
        terms: &Terms<'_>,
    ) -> Result<(), Fault> {
        match terms.table_of(by).filter(|_| is_variable) {
            Some(table) if !self.second.is_cell_of(table) => Err(Fault::Address),
            _ => Ok(()),
        }
    }

    /// Whether the first can be where a number is, and what goes with it a number if that is not a variable. It says
    /// whether either is in a table.
    fn are_for(
        &self,
        (what, by): (&Subject, &Subject),
        is_variable: bool,
        terms: &Terms<'_>,
    ) -> Result<bool, Fault> {
        let table = terms.table_of(what);
        let other = terms.table_of(by).filter(|_| is_variable);
        if let Some(table) = table {
            if !self.first.is_cell_of(table) {
                return Err(Fault::Address);
            }
            if !is_variable && self.number.is_none() {
                return Err(Fault::Number);
            }
        }
        Ok(table.is_some() || other.is_some())
    }
}

/// The variable of a box whose number was typed.
pub(super) fn typed_number(typed: &str) -> Option<Variable> {
    let number = typed.trim().parse().ok().filter(|&number: &i32| number > 0);
    number.map(|number| Variable::Made(ItemId::new(number)))
}
