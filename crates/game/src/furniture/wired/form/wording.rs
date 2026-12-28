//! The forms of extras that have something written into messages, take what is said apart, and say more about
//! a variable.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::catching::Catcher;
use crate::furniture::wired::kind::ExtraKind;
use crate::furniture::wired::setup::{Extra, Setup};
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::wired::table::OneCell;
use crate::furniture::wired::variable::{
    Calendar, Captions, Holder, Ladder, Levels, Occasion, Rise, Subject, Variable,
};
use crate::furniture::wired::wording::{Insert, Written};

impl Reading<'_> {
    /// What was typed, in the parts there are tabs between. A client that does not send the variable by itself
    /// has it typed first.
    fn typed_parts(&self) -> (Option<&str>, impl Iterator<Item = &str>) {
        let mut parts = self.form.text.split('\t');
        let variable = if Variable::are_sent(&self.form.variables) {
            None
        } else {
            parts.next()
        };
        (variable, parts)
    }

    /// The furniture an extra writes about. What was picked is only kept where it goes by that.
    fn furni_to_write(&self) -> Picks {
        let source = self.only_source();
        Picks {
            source,
            items: if source == FurniSource::Picked {
                self.present(&self.picks)
            } else {
                Vec::new()
            },
        }
    }

    /// What is to be written into messages.
    pub(super) fn insert(&self, kind: ExtraKind, terms: &Terms<'_>) -> Result<Insert, Fault> {
        let is_number = kind == ExtraKind::InsertNumber;
        let mut own = self.form.text.split('\t');
        let (variable, mut rest) = self.typed_parts();
        let mut part = || if is_number { rest.next() } else { own.next() };
        let name = part().unwrap_or_default();
        let between = part().unwrap_or(if is_number {
            Insert::USUALLY_BETWEEN
        } else {
            ""
        });
        let cell = part();
        let is_every = self.number(0).is_some_and(|number| number != 0);
        let name = Insert::typed(name, is_every.then_some(between)).map_err(Fault::Insert)?;
        let what = match kind {
            ExtraKind::InsertPeople => Written::People(self.users()),
            ExtraKind::InsertFurni => Written::Furni(self.furni_to_write()),
            _ => self.number_to_write(variable.unwrap_or_default(), cell, terms)?,
        };
        let insert = Insert {
            name,
            what,
            is_every,
            between: String::new(),
        };
        Ok(Insert {
            between: insert.typed_between(between),
            ..insert
        })
    }

    /// The number that is to be written, `cell` saying where in a table it is if the variable is one.
    fn number_to_write(
        &self,
        typed: &str,
        cell: Option<&str>,
        terms: &Terms<'_>,
    ) -> Result<Written, Fault> {
        let holder = self.number(1).map_or(Holder::User, Holder::sent);
        let Some(variable) = self.variable(0, typed) else {
            // One was chosen that nobody can read.
            let is_chosen = typed.trim().starts_with("custom:");
            return Err(if is_chosen {
                Fault::Variable
            } else {
                Fault::NoVariable
            });
        };
        let table = terms.table(holder, &variable);
        if table.is_none() && !terms.knows(holder, &variable, true) {
            return Err(Fault::Variable);
        }
        let address = Self::cells::<OneCell>(cell).unwrap_or_default().address;
        let cell = table.map(|table| address.is_cell_of(table));
        if cell == Some(false) {
            return Err(Fault::Address);
        }
        let column = cell.map(|_| address.column);
        let furni = self.furni_to_write();
        Ok(Written::Number {
            in_words: self.is_ticked(2) && terms.has_names(holder, &variable, column),
            what: Subject {
                variable: Some(variable),
                holder,
                furni: Picks {
                    items: if holder == Holder::Furni {
                        furni.items
                    } else {
                        Vec::new()
                    },
                    ..furni
                },
                users: self.users(),
                cell: cell.map(|_| address),
            },
        })
    }

    /// What is to be made of what is said in some place.
    pub(super) fn catcher(&self, terms: &Terms<'_>) -> Result<Catcher, Fault> {
        let (typed, mut rest) = self.typed_parts();
        let name = if typed.is_none() {
            &*self.form.text
        } else {
            rest.next().unwrap_or_default()
        };
        let variable = self.variable(0, typed.unwrap_or_default());
        let Some(Variable::Made(id)) = variable else {
            return Err(Fault::NoVariable);
        };
        let variable = Variable::Made(id);
        if !terms.knows(Holder::Context, &variable, true) {
            return Err(Fault::Variable);
        }
        Ok(Catcher {
            name: Catcher::name(name),
            variable: Some(id),
            in_words: self.is_ticked(0) && terms.has_names(Holder::Context, &variable, None),
        })
    }

    /// Whether what was typed is all of a box in the way it is stored, which only very old clients send.
    fn is_written_out(&self) -> bool {
        self.form.text.trim_start().starts_with('{')
    }

    /// What numbers are to be called.
    pub(super) fn captions(&self, terms: &Terms<'_>) -> Result<Captions, Fault> {
        if self.is_written_out() {
            return Err(Fault::Malformed(self.kind.family()));
        }
        if self.form.text.len() > Captions::LONGEST {
            return Err(Fault::TooManyCaptions);
        }
        let column = self.number(0).unwrap_or_default();
        match column {
            ..=-1 => Err(Fault::Column),
            1.. if !terms.has_column(column) => Err(Fault::NoColumn),
            _ => {
                let typed = Captions::new(&self.form.captions, column);
                Ok(Captions::new(&typed.tidy(), column))
            }
        }
    }

    /// The levels there are to be.
    pub(super) fn levels(&self, before: &Setup) -> Result<Levels, Fault> {
        if self.is_written_out() {
            return Err(Fault::Malformed(self.kind.family()));
        }
        let Some(parts) = self.number(0) else {
            return Ok(Levels::listed(&self.form.text));
        };
        let before = match before {
            Setup::Extra(Extra::Levels(levels)) => levels.ladder().clone(),
            _ => Ladder::default(),
        };
        let rise = self.number(1).map_or(Rise::Steady, Rise::sent);
        let usual = Ladder::default();
        let number = |index: usize, otherwise: i32| self.number(index).unwrap_or(otherwise);
        let ladder = match rise {
            Rise::Steady => Ladder {
                step: number(2, usual.step),
                most: number(3, usual.most),
                ..before
            },
            Rise::Growing => Ladder {
                first: number(2, usual.first),
                growth: number(3, usual.growth),
                most: number(4, usual.most),
                ..before
            },
            Rise::Listed => Ladder {
                list: self.form.text.clone(),
                ..before
            },
        };
        let [.., parts] = parts.to_be_bytes();
        Ok(Levels::new(Ladder { rise, ..ladder }, parts))
    }

    /// The parts of a time there are to be.
    pub(super) fn calendar(&self, before: &Setup) -> Calendar {
        let unit = match before {
            Setup::Extra(Extra::Calendar(calendar)) => calendar.unit(),
            _ => Calendar::default().unit(),
        };
        let occasion = self.number(1).map_or(Occasion::Number, Occasion::of);
        Calendar::new(occasion, self.number(0).unwrap_or_default(), unit)
    }
}
