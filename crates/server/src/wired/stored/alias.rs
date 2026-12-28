//! What boxes are written down as that have a variable go by another name.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{Echo, Holder, Maker, Pointer, Setup};
use serde::{Deserialize, Serialize};

use super::Source;

/// The text of a box that has a variable go by one more name.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct EchoText {
    variable_name: String,
    source_target_type: i32,
    source_variable_token: String,
    source_variable_item_id: i32,
    source_variable_name: String,
}

/// The text of one that stands for whichever is called for.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PointerText {
    variable_name: String,
    source_type: i32,
    accessor_variable_id: i32,
}

/// The box with a number, if that is one.
fn numbered(number: i32) -> Option<ItemId> {
    (number > 0).then(|| ItemId::new(number))
}

impl Source<'_> {
    pub(super) fn echo(&self) -> Echo {
        let Some(text) = self.own_fields::<Option<EchoText>>().flatten() else {
            return Echo::unset();
        };
        let of = Echo::stored(&text.source_variable_token, text.source_variable_item_id);
        let name = Maker::stored_name(&text.variable_name);
        Echo {
            name_there: text
                .source_variable_name
                .trim()
                .replace(['\t', '\r', '\n'], ""),
            ..Echo::new(Holder::of(text.source_target_type), name, of)
        }
    }

    pub(super) fn pointer(&self) -> Pointer {
        let Some(text) = self.own_fields::<Option<PointerText>>().flatten() else {
            return Pointer::unset();
        };
        let holder = match text.source_type {
            number @ (1 | -10 | -20) => Holder::sent(number),
            _ => Holder::Furni,
        };
        let name = Maker::stored_name(&text.variable_name);
        Pointer::new(holder, name, numbered(text.accessor_variable_id))
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Echo(echo) => serde_json::to_string(&EchoText {
            variable_name: echo.made.name.clone(),
            source_target_type: echo.made.of.number(),
            source_variable_token: echo
                .of
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            source_variable_item_id: echo.made_there().map_or(0, ItemId::get),
            source_variable_name: echo.name_there.clone(),
        }),
        Setup::Pointer(pointer) => serde_json::to_string(&PointerText {
            variable_name: pointer.made.name.clone(),
            source_type: pointer.made.of.on_the_wire(),
            accessor_variable_id: pointer.by.map_or(0, ItemId::get),
        }),
        _ => return None,
    })
}
