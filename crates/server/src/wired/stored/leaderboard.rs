//! What boards beside variables are written down as, and the box that lets programs at the variables of a room.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    BoxKind, Extra, ExtraKind, Leaderboard, Setup, WebKey, WebKeys,
};
use serde::{Deserialize, Serialize};

use super::Source;

/// The text of a board. If anything of it is missing nobody has set it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct BoardText {
    int_params: Option<Vec<i32>>,
    variable_ids: Option<Vec<Option<String>>>,
    string_param: Option<String>,
}

/// The text of the box with keys. It says for which box and for whom they were made.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct KeysText {
    item_id: i32,
    owner_id: i32,
    read_key: Option<String>,
    write_key: Option<String>,
    bulk_delete: bool,
}

/// Whether what a box is written down as has fields that are something else in the text of others.
pub(super) const fn has_own_text(kind: BoxKind) -> bool {
    matches!(
        kind,
        BoxKind::Extra(ExtraKind::Leaderboard | ExtraKind::WebApi)
    )
}

impl From<KeysText> for WebKeys {
    fn from(text: KeysText) -> Self {
        let key = |key: Option<String>| key.and_then(|key| WebKey::read(&key));
        let write = key(text.write_key);
        Self {
            of: Some((ItemId::new(text.item_id), text.owner_id)),
            read: key(text.read_key),
            clears: text.bulk_delete && write.is_some(),
            write,
        }
    }
}

/// The keys in the text of a box, or none if it has no such text.
pub(crate) fn keys(text: &str) -> WebKeys {
    let text = Some(text).filter(|text| text.starts_with('{'));
    let text = text.and_then(|text| serde_json::from_str::<KeysText>(text).ok());
    text.unwrap_or_default().into()
}

impl Source<'_> {
    pub(super) fn leaderboard(&self) -> Option<Box<Leaderboard>> {
        let text: BoardText = self.own_fields().flatten()?;
        let variables = text.variable_ids?.into_iter().collect::<Option<Vec<_>>>()?;
        let (numbers, texts) = (text.int_params?, text.string_param?);
        let board = Leaderboard::read(&numbers, &texts, &variables).ok()?;
        Some(Box::new(board))
    }

    pub(super) fn web_keys(&self) -> WebKeys {
        let text: Option<KeysText> = self.own_fields().flatten();
        text.unwrap_or_default().into()
    }
}

/// The text of such a box, or nothing if it is another.
pub(super) fn write(setup: &Setup) -> Option<serde_json::Result<String>> {
    Some(match setup {
        Setup::Extra(Extra::Leaderboard(None)) => Ok(String::new()),
        Setup::Extra(Extra::Leaderboard(Some(board))) => serde_json::to_string(&BoardText {
            int_params: Some(board.numbers()),
            variable_ids: Some(board.variables().into_iter().map(Some).collect()),
            string_param: Some(board.text()),
        }),
        Setup::Extra(Extra::WebApi(keys)) => {
            let key = |key: &Option<WebKey>| Some(key.as_ref().map_or("", WebKey::text).to_owned());
            let (item_id, owner_id) = keys.of.map_or((0, 0), |(item, owner)| (item.get(), owner));
            serde_json::to_string(&KeysText {
                item_id,
                owner_id,
                read_key: key(&keys.read),
                write_key: key(&keys.write),
                bulk_delete: keys.clears,
            })
        }
        _ => return None,
    })
}
