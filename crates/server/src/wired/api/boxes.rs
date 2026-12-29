//! The box with the keys, as the database has it.
//!
//! It never changes hands: whatever else is said of it, it cannot be traded, sold, given away or put in a chest. Nobody can
//! have more of them than the hotel says, which is one unless it says something else.

use mysql::{PooledConn, Row, Transaction, params};
use polaris_game::ItemId;
use polaris_game::furniture::wired::WebKeys;
use polaris_persistence::Prepared;

use crate::store::{Columns, StoreError};
use crate::wired::stored;

/// What the box is called, and how it behaves.
const NAME: &str = "wf_xtra_var_web_api";

/// The most of them somebody can be let have.
const MOST: i64 = 100;

/// How many of those in a room are looked at. There should be no more than one.
const MOST_IN_A_ROOM: u32 = 4;

/// Whether something is such a box, by either of what says so. It is one whatever else somebody makes of it.
pub(crate) fn is_one(behaviour: &str, name: &str) -> bool {
    [behaviour, name]
        .iter()
        .any(|is| is.trim().eq_ignore_ascii_case(NAME))
}

/// Why somebody cannot have another: they have as many as they can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enough {
    /// Whether that is just one.
    pub is_one: bool,
}

impl Enough {
    /// The name of the text that says so.
    #[must_use]
    pub const fn text(self) -> &'static str {
        if self.is_one {
            "wiredfurni.web_api.error.one_per_user"
        } else {
            "wiredfurni.web_api.error.max_per_user"
        }
    }
}

/// How many somebody can have, as the settings about wired say or, if those do not, the others.
fn most(work: &mut Prepared<Transaction<'_>>) -> Result<i64, StoreError> {
    const SETTING: &str = "wired.api.max_per_user";
    let mut said: Option<String> = work.exec_first(
        "SELECT `value` FROM wired_emulator_settings WHERE `key` = ? LIMIT 1",
        (SETTING,),
    )?;
    if said.is_none() {
        said = work.exec_first(
            "SELECT `value` FROM emulator_settings WHERE `key` = ? LIMIT 1",
            (SETTING,),
        )?;
    }
    let said = said.and_then(|said| said.trim().parse().ok());
    Ok(said.unwrap_or(1).clamp(1, MOST))
}

/// Why somebody cannot have so many more of some furniture, if it is such a box and they cannot.
pub(crate) fn refuses(
    work: &mut Prepared<Transaction<'_>>,
    user: i32,
    article: i32,
    more: i64,
) -> Result<Option<Enough>, StoreError> {
    let is_one: Option<i32> = work.exec_first(
        "SELECT id FROM items_base WHERE id = :id AND (interaction_type = :name OR item_name = :name)",
        params! { "id" => article, "name" => NAME },
    )?;
    if is_one.is_none() {
        return Ok(None);
    }
    let most = most(work)?;
    let owned: Option<i64> = work.exec_first(
        "SELECT COUNT(*) FROM items INNER JOIN items_base ON items_base.id = items.item_id \
         WHERE items.user_id = :user AND (items_base.interaction_type = :name OR items_base.item_name = :name)",
        params! { "user" => user, "name" => NAME },
    )?;
    let is_too_much = owned.unwrap_or_default().saturating_add(more) > most;
    Ok(is_too_much.then_some(Enough { is_one: most == 1 }))
}

/// Whether somebody may have one more of some furniture. Of all but such a box they may.
pub(crate) fn may_have(
    work: &mut Prepared<Transaction<'_>>,
    user: i32,
    article: i32,
) -> Result<bool, StoreError> {
    Ok(refuses(work, user, article, 1)?.is_none())
}

/// The keys of the boxes in a room, if they are of whoever has the box now.
pub(crate) fn keys_in(
    conn: &mut Prepared<PooledConn>,
    room: i32,
) -> Result<Vec<WebKeys>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!(
            "SELECT items.id, items.user_id, items.wired_data FROM items \
             INNER JOIN items_base ON items_base.id = items.item_id \
             WHERE items.room_id = :room AND (items_base.interaction_type = :name OR items_base.item_name = :name) \
             LIMIT {MOST_IN_A_ROOM}"
        ),
        params! { "room" => room, "name" => NAME },
    )?;
    let keys = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        let text: String = row.get_or("wired_data", String::new())?;
        let (id, owner) = (row.get("id")?, row.get("user_id")?);
        Ok(stored::keys(&text).bound_to(ItemId::new(id), owner))
    });
    keys.collect()
}
