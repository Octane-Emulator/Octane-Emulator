//! The forms of boxes that send something through Links, or have something come out of them.

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::Nature;
use crate::furniture::wired::letters::length;
use crate::furniture::wired::link::{
    self, Frame, Intake, LONGEST_MESSAGE, LONGEST_VALUE, Letter, LinkFault, MOST_ROWS, Row,
    Speaker, Taken, Worth,
};
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::wired::variable::{Holder, NameFault, Subject, Variable};
use crate::furniture::wired::wording::Insert;

/// How many bytes what was typed for a frame may have, and how long its numbers may be, and its variables, with
/// something between them.
const LONGEST_TEXT: usize = 3_000;
const LONGEST_NUMBERS: usize = 400;
const LONGEST_VARIABLES: usize = 240;

/// How many numbers there are for each row of a frame that is sent.
const NUMBERS_IN_A_ROW: usize = 3;

/// How long some texts are together, with something between every two.
fn length_joined(lengths: impl Iterator<Item = usize>) -> usize {
    let all: usize = lengths.map(|length| length + 1).sum();
    all.saturating_sub(1)
}

impl From<LinkFault> for Fault {
    fn from(fault: LinkFault) -> Self {
        Self::Link(fault)
    }
}

impl Reading<'_> {
    fn is_link(&self, id: ItemId) -> bool {
        let item = self.item(id);
        item.is_some_and(|item| item.definition.kind.nature == Nature::Link)
    }

    /// The Links that were picked. Whatever is not in the room is left out, and nothing else may be there.
    pub(super) fn links(&self) -> Result<Vec<ItemId>, Fault> {
        let links = self.present(&self.picks);
        if links.iter().all(|&id| self.is_link(id)) {
            Ok(links)
        } else {
            Err(LinkFault::NoLink.into())
        }
    }

    /// The Links an effect sends through. What was picked is kept though selectors are to find them, and may be
    /// anything then.
    fn links_to_send_through(&self) -> Result<Picks, Fault> {
        let source = self.furni_source(0);
        if source == FurniSource::Selector {
            let mut items = self.present(&self.picks);
            items.retain(|&id| self.is_link(id));
            return Ok(Picks { source, items });
        }
        Ok(Picks {
            source: FurniSource::Picked,
            items: self.links()?,
        })
    }

    /// A message to send.
    pub(super) fn letter(&self) -> Result<Letter, Fault> {
        if self.form.text.len() > LONGEST_MESSAGE {
            return Err(LinkFault::LongMessage.into());
        }
        Ok(Letter {
            links: self.links_to_send_through()?,
            text: self.form.text.clone(),
            is_typed: self.is_ticked(0),
        })
    }

    /// The rows of a frame as they were typed, each with a key and something else, if there are as many as its
    /// numbers say, and each has so many.
    fn rows(&self, numbers_in_a_row: usize) -> Result<Vec<(String, String)>, LinkFault> {
        let numbers = &self.form.numbers;
        if numbers.len() != 1 + MOST_ROWS * numbers_in_a_row {
            return Err(LinkFault::Malformed);
        }
        let count = numbers
            .first()
            .and_then(|&count| usize::try_from(count).ok());
        let count = count.filter(|&count| count <= MOST_ROWS);
        let count = count.ok_or(LinkFault::Malformed)?;
        let text = &self.form.text;
        let rows: Vec<(String, String)> = if text.is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(text).map_err(|_| LinkFault::Malformed)?
        };
        if rows.len() != count {
            return Err(LinkFault::Malformed);
        }

        let digits = numbers.iter().map(|number| number.to_string().len());
        let names = (0..MOST_ROWS).map(|index| length(self.chosen_for(index)));
        if text.len() > LONGEST_TEXT
            || length_joined(digits) > LONGEST_NUMBERS
            || length_joined(names) > LONGEST_VARIABLES
        {
            return Err(LinkFault::TooLarge);
        }
        Ok(rows)
    }

    /// The variable that was chosen for a row, as the client writes it.
    fn chosen_for(&self, row: usize) -> &str {
        self.form.variables.get(row).map_or("", String::as_str)
    }

    /// Texts to send.
    pub(super) fn frame(&self) -> Result<Frame, Fault> {
        let typed = self.rows(NUMBERS_IN_A_ROW)?;
        let mut rows: Vec<Row> = Vec::with_capacity(typed.len());
        for (index, (key, text)) in typed.into_iter().enumerate() {
            let number = |place: usize| {
                let number = self.number(1 + index * NUMBERS_IN_A_ROW + place);
                number.unwrap_or_default()
            };
            let key = link::key(&key).map_err(LinkFault::Key)?;
            let holder = Holder::sent(number(2));
            let worth = Worth::of(number(0), &text)
                .filter(|_| holder.on_the_wire() == number(2))
                .ok_or(LinkFault::Malformed)?;
            if rows.iter().any(|row| row.key == key) {
                return Err(LinkFault::Key(NameFault::Taken).into());
            }
            if worth.text().len() > LONGEST_VALUE {
                return Err(LinkFault::LongText.into());
            }
            let is_about_one = matches!(worth, Worth::Variable | Worth::InWords);
            let variable = Variable::stored(self.chosen_for(index)).filter(|_| is_about_one);
            if worth == Worth::Variable && variable.is_none() {
                return Err(LinkFault::NoVariable.into());
            }
            let users = self.form.user_sources.get(index).copied();
            rows.push(Row {
                key,
                worth,
                number: number(1),
                what: Subject {
                    variable,
                    holder,
                    furni: Picks {
                        source: self.furni_source(1 + index),
                        items: Vec::new(),
                    },
                    users: users.and_then(UserSource::of).unwrap_or_default(),
                    cell: None,
                },
            });
        }
        Ok(Frame {
            links: self.links_to_send_through()?,
            rows,
            furni: self.present(&self.second_picks),
        })
    }

    /// What a trigger is to make of what comes out of its Links.
    pub(super) fn intake(&self, terms: &Terms<'_>) -> Result<Intake, Fault> {
        let typed = self.rows(1)?;
        let mut rows: Vec<Taken> = Vec::with_capacity(typed.len());
        for (index, (key, place)) in typed.into_iter().enumerate() {
            let key = link::key(&key).map_err(LinkFault::Key)?;
            if rows.iter().any(|row| row.key == key) {
                return Err(LinkFault::Key(NameFault::Taken).into());
            }
            let row = match self.number(1 + index) {
                Some(0) => {
                    let place = place.to_lowercase();
                    Insert::check(&place).map_err(LinkFault::Place)?;
                    Taken {
                        key,
                        is_variable: false,
                        place,
                        variable: None,
                    }
                }
                Some(1) => {
                    let variable = match Variable::stored(self.chosen_for(index)) {
                        Some(Variable::Made(id)) if terms.makes(Holder::Context, id) => id,
                        _ => return Err(LinkFault::Variable.into()),
                    };
                    Taken {
                        key,
                        is_variable: true,
                        place: String::new(),
                        variable: Some(variable),
                    }
                }
                _ => return Err(LinkFault::Malformed.into()),
            };
            let is_same = |other: &Taken| {
                (other.is_variable, &other.place, other.variable)
                    == (row.is_variable, &row.place, row.variable)
            };
            if rows.iter().any(is_same) {
                return Err(LinkFault::Conflict.into());
            }
            rows.push(row);
        }
        Ok(Intake {
            links: self.links()?,
            rows,
        })
    }

    /// The Links others are to send through as well.
    pub(super) fn speaker(&self) -> Result<Speaker, Fault> {
        Ok(Speaker {
            links: self.links()?,
            messages: self.is_ticked(0),
            frames: self.is_ticked(1),
        })
    }
}
