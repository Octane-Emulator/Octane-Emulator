//! What boxes are written down as that are about more than their own room, or about all of it.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    BoxKind, Description, Extra, ExtraKind, Holder, Layout, Maker, Notice, Reference, Setup,
    SharedId, Ticks, Words,
};
use serde::{Deserialize, Serialize};

use super::Source;
use super::variable::definition;

/// How the text says that the words are another room's.
const ANOTHER: i32 = 1;

/// The text of a box that has a variable of another room be one of this. One that does not say so can be written to.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ReferenceText {
    variable_name: String,
    source_room_id: i32,
    source_room_name: String,
    source_variable_item_id: i32,
    source_variable_name: String,
    source_target_type: i32,
    has_value: bool,
    read_only: bool,
    /// What makes the variable a whole table of numbers, if it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    definition: Option<Description>,
}

/// The text of an extra whose words hold in all of the room.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct NoticeText {
    placeholder_name: String,
    mode: i32,
    value: String,
    source_room_id: i32,
    source_placeholder_name: String,
    source_value: String,
}

/// The text of one that has other things go along with a variable.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TicksText {
    text_connectors: bool,
    subvariable_creators: bool,
    variable_fx: bool,
}

/// Whether what a box is written down as has fields that are something else in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Reference
            | BoxKind::Echo
            | BoxKind::Pointer
            | BoxKind::Extra(
                ExtraKind::Notice | ExtraKind::Share | ExtraKind::Import | ExtraKind::Gauge(_)
            )
    )
}

impl Source<'_> {
    pub(super) fn reference(&self) -> Reference {
        // One that cannot be read is as if nobody had set it, and not one that says nothing.
        let Some(text) = self.own_fields::<Option<ReferenceText>>().flatten() else {
            return Reference::unset();
        };
        // A table that cannot be laid out is as good as none.
        let table = text.definition.as_ref();
        let table = table.and_then(|table| Layout::described(table, Layout::MOST_ROWS).ok());
        let name = Maker::stored_name(&text.variable_name);
        let holder = Holder::of(text.source_target_type);
        let made = Reference::new(holder, name, text.has_value).made;
        Reference {
            made: made.laid_out(table.flatten()),
            of: SharedId {
                room: text.source_room_id.max(0),
                item: ItemId::new(text.source_variable_item_id.max(0)),
            },
            room_title: Reference::title(&text.source_room_name),
            name_there: Maker::stored_name(&text.source_variable_name),
            is_read_only: text.read_only,
        }
    }

    pub(super) fn notice(&self) -> Notice {
        let text: NoticeText = self.own_fields().unwrap_or_default();
        let name = Notice::name(&text.placeholder_name);
        let there = Notice::name(&text.source_placeholder_name);
        let otherwise = Notice::words(&text.source_value);
        let of_room = (text.mode == ANOTHER)
            .then(|| Notice::of_room(name.clone(), text.source_room_id, there, otherwise));
        of_room.flatten().unwrap_or_else(|| Notice {
            name,
            words: Words::Typed(Notice::words(&text.value)),
        })
    }

    pub(super) fn ticks(&self) -> Ticks {
        let text: TicksText = self.own_fields().unwrap_or_default();
        Ticks {
            names: text.text_connectors,
            parts: text.subvariable_creators,
            drawings: text.variable_fx,
        }
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Reference(reference) => serde_json::to_string(&ReferenceText {
            variable_name: reference.made.name.clone(),
            source_room_id: reference.of.room,
            source_room_name: reference.room_title.clone(),
            source_variable_item_id: reference.of.item.get(),
            source_variable_name: reference.name_there.clone(),
            source_target_type: reference.made.of.number(),
            has_value: reference.made.is_in_numbers(),
            read_only: reference.is_read_only,
            definition: definition(&reference.made),
        }),
        Setup::Extra(Extra::Notice(notice)) => serde_json::to_string(&NoticeText::of(notice)),
        Setup::Extra(Extra::Share(ticks) | Extra::Import(ticks)) => {
            serde_json::to_string(&TicksText {
                text_connectors: ticks.names,
                subvariable_creators: ticks.parts,
                variable_fx: ticks.drawings,
            })
        }
        _ => return None,
    })
}

impl NoticeText {
    fn of(notice: &Notice) -> Self {
        let text = Self {
            placeholder_name: notice.name.clone(),
            ..Self::default()
        };
        match &notice.words {
            Words::Typed(words) => Self {
                value: words.clone(),
                ..text
            },
            Words::Of {
                room,
                name,
                otherwise,
            } => Self {
                mode: ANOTHER,
                source_room_id: *room,
                source_placeholder_name: name.clone(),
                source_value: otherwise.clone(),
                ..text
            },
        }
    }
}
