//! The forms of boxes that are about more than their own room, or about all of it.

use serde::Deserialize;

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::wired::shared::{Neighbour, Notice, Reference, SharedId, Ticks, Words};
use crate::furniture::wired::variable::{Holder, Maker};

/// What older clients have typed for a variable of another room.
#[derive(Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Described {
    variable_name: String,
    source_room_id: i32,
    source_variable_item_id: i32,
    source_target_type: i32,
    read_only: bool,
}

impl Default for Described {
    fn default() -> Self {
        Self {
            variable_name: String::new(),
            source_room_id: 0,
            source_variable_item_id: 0,
            source_target_type: 0,
            read_only: true,
        }
    }
}

impl Reading<'_> {
    /// Which variable of which other room is to be one of this, and what it is to be called.
    ///
    /// Whoever may not say who has rights in the room may not write to others either, and is not told so.
    pub(super) fn reference(&self, terms: &Terms<'_>) -> Result<Reference, Fault> {
        let Described {
            variable_name: name,
            source_room_id: room,
            source_variable_item_id: item,
            source_target_type: holder,
            read_only,
        } = self.described(terms);
        let name = Maker::typed_name(&name, &terms.names()).map_err(Fault::Name)?;
        if room <= 0 || item <= 0 {
            return Err(Fault::NoVariable);
        }
        let of = SharedId {
            room,
            item: ItemId::new(item),
        };
        let holder = Holder::of(holder);
        let (neighbour, offered) =
            Neighbour::variable(terms.neighbours, of, holder).ok_or(Fault::NotShared)?;
        if terms.refers_to(of) {
            return Err(Fault::ReferredTwice);
        }
        Ok(Reference {
            of,
            room_title: neighbour.title.clone(),
            name_there: offered.made.name.clone(),
            is_read_only: read_only || !terms.may_write_elsewhere(),
            made: Maker {
                table: offered.made.table.clone(),
                ..Reference::new(holder, name, offered.made.has_value).made
            },
        })
    }

    fn described(&self, terms: &Terms<'_>) -> Described {
        let text = &self.form.text;
        if text.trim_matches(|c| c <= ' ').starts_with('{') {
            return serde_json::from_str(text).unwrap_or_default();
        }
        let chosen = self.form.variables.first().map_or("", String::as_str);
        let chosen = chosen.trim_matches(|c| c <= ' ');
        let holder = if chosen.starts_with("room:") {
            Holder::Room
        } else {
            Holder::User
        };
        let item = chosen.split_once(':').map(|(_, item)| item.parse());
        let item = item.and_then(Result::ok).unwrap_or_default();
        let room = Neighbour::room_of(terms.neighbours, ItemId::new(item), holder);
        Described {
            variable_name: text.clone(),
            source_room_id: room.unwrap_or_default(),
            source_variable_item_id: item,
            source_target_type: holder.number(),
            read_only: self.number(0) != Some(0),
        }
    }

    /// What is to be written into every message of the room.
    pub(super) fn notice(&self, terms: &Terms<'_>) -> Result<Notice, Fault> {
        let mut typed = self.form.text.split('\t');
        let name = Notice::name(typed.next().unwrap_or_default());
        if !self.is_ticked(0) {
            return Ok(Notice {
                name,
                words: Words::Typed(self.form.notice.clone()),
            });
        }
        let there = Notice::name(typed.next().unwrap_or_default());
        let room = self.number(2).unwrap_or_default();
        let mut all = Neighbour::notices(terms.neighbours);
        let found = all.find(|(other, name, _)| other.offer.room == room && *name == there);
        let words = found.map(|(_, _, words)| Notice::words(words));
        let words = words.ok_or(Fault::NoNotice)?;
        let name = if name.is_empty() { there.clone() } else { name };
        Notice::of_room(name, room, there, words).ok_or(Fault::NoNotice)
    }

    /// What goes along with variables from room to room.
    pub(super) fn ticks(&self) -> Ticks {
        Ticks {
            names: self.is_ticked(0),
            parts: self.is_ticked(1),
            drawings: self.is_ticked(2),
        }
    }
}
