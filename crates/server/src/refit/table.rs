//! Furniture as staff look at it and change it, in the table `items_base`.

use mysql::{Row, Value as Bound};
use octane_persistence::{PooledConn, Prepared};

use super::records::RefitRecords;
use super::{Change, Dossier, Extras, Mention, Note, PAGE, Piece, Removal, Search, Value};
use crate::store::{Columns, MySqlStore, StoreError, escaped};

type Conn = Prepared<PooledConn>;

/// Whether an offer has a piece among its furniture.
const HAS_PIECE: &str = "CONCAT(',', REPLACE(item_ids, ' ', ''), ',') LIKE ?";

fn piece(row: &mut Columns) -> Result<Piece, StoreError> {
    let text = String::new;
    Ok(Piece {
        id: row.get("id")?,
        sprite: row.get_or("sprite_id", 0)?,
        name: row.get_or("item_name", text())?,
        title: row.get_or("public_name", text())?,
        sort: row.get_or("type", text())?,
        width: row.get_or("width", 0)?,
        length: row.get_or("length", 0)?,
        height: row.get_or("stack_height", 0.0)?,
        is_stacked_on: row.flag("allow_stack")?,
        is_walked_on: row.flag("allow_walk")?,
        is_sat_on: row.flag("allow_sit")?,
        is_lain_on: row.flag("allow_lay")?,
        behaviour: row.get_or("interaction_type", text())?,
        states: row.get_or("interaction_modes_count", 0)?,
    })
}

fn extras(row: &mut Columns) -> Result<Extras, StoreError> {
    let text = String::new;
    Ok(Extras {
        is_giftable: row.flag("allow_gift")?,
        is_tradable: row.flag("allow_trade")?,
        is_recyclable: row.flag("allow_recycle")?,
        is_sellable: row.flag("allow_marketplace_sell")?,
        is_stackable: row.flag("allow_inventory_stack")?,
        gives: row.get_or("vending_ids", text())?,
        details: row.get_or("customparams", text())?,
        effect: row.get_or("effect_id_male", 0)?,
        effect_on_women: row.get_or("effect_id_female", 0)?,
        costume: row.get_or("clothing_on_walk", text())?,
        heights: row.get_or("multiheight", text())?,
        // Not every hotel has that.
        description: if row.has("description") {
            row.get_or("description", text())?
        } else {
            text()
        },
    })
}

fn count(conn: &mut Conn, query: &str, value: impl Into<Bound>) -> Result<i32, StoreError> {
    let count: Option<i64> = conn.exec_first(query, (value.into(),))?;
    Ok(i32::try_from(count.unwrap_or(0)).unwrap_or(i32::MAX))
}

/// What is looked for, and what goes into its places. As in the emulator, a piece that people call this is found
/// next to the others.
fn condition(search: &Search) -> (String, Vec<Bound>) {
    let mut condition = String::from("WHERE 1=1");
    let mut values: Vec<Bound> = Vec::new();
    if !search.text.is_empty() {
        let like = format!("%{}%", escaped(&search.text));
        if let Ok(number) = search.text.parse::<i32>() {
            condition.push_str(
                " AND (id = ? OR sprite_id = ? OR item_name LIKE ? OR public_name LIKE ?)",
            );
            values.extend([number.into(), number.into()]);
        } else {
            condition.push_str(" AND (item_name LIKE ? OR public_name LIKE ?)");
        }
        values.extend([like.clone().into(), like.into()]);
    }
    if !search.sort.is_empty() {
        condition.push_str(" AND type = ?");
        values.push(search.sort.as_str().into());
    }
    if !search.text.is_empty() && !search.called.is_empty() {
        let places = vec!["?"; search.called.len()].join(", ");
        condition.push_str(" OR (LOWER(item_name) IN (");
        condition.push_str(&places);
        condition.push(')');
        values.extend(search.called.iter().map(|name| Bound::from(name.as_str())));
        if !search.sort.is_empty() {
            condition.push_str(" AND type = ?");
            values.push(search.sort.as_str().into());
        }
        condition.push(')');
    }
    (condition, values)
}

fn search(conn: &mut Conn, search: &Search) -> Result<(Vec<Piece>, i32), StoreError> {
    let (condition, mut values) = condition(search);
    let total: Option<i64> = conn.exec_first(
        format!("SELECT COUNT(*) FROM items_base {condition}"),
        values.clone(),
    )?;
    let by = match search.by.as_str() {
        "spriteId" => "sprite_id",
        "itemName" => "item_name",
        "publicName" => "public_name",
        "type" => "type",
        "interactionType" => "interaction_type",
        _ => "id",
    };
    let is_down = search.direction.eq_ignore_ascii_case("desc");
    let direction = if is_down { "DESC" } else { "ASC" };
    values.extend([PAGE.into(), search.skipped.into()]);
    let rows: Vec<Row> = conn.exec(
        format!("SELECT * FROM items_base {condition} ORDER BY {by} {direction}, id ASC LIMIT ? OFFSET ?"),
        values,
    )?;
    let pieces: Result<Vec<Piece>, StoreError> = rows
        .into_iter()
        .map(|row| piece(&mut Columns(row)))
        .collect();
    let total = i32::try_from(total.unwrap_or(0)).unwrap_or(i32::MAX);
    Ok((pieces?, total))
}

fn dossier(conn: &mut Conn, id: i32) -> Result<Option<Dossier>, StoreError> {
    let row: Option<Row> = conn.exec_first("SELECT * FROM items_base WHERE id = ?", (id,))?;
    let Some(mut row) = row.map(Columns) else {
        return Ok(None);
    };
    let (piece, extras) = (piece(&mut row)?, extras(&mut row)?);
    let copies = count(conn, "SELECT COUNT(*) FROM items WHERE item_id = ?", id)?;
    let rows: Vec<Row> = conn.exec(
        format!(
            "SELECT ci.id AS ci_id, ci.catalog_name, ci.cost_credits, ci.cost_points, ci.points_type, \
             ci.page_id AS ci_page_id, COALESCE(cp.caption, '') AS page_caption \
             FROM catalog_items ci LEFT JOIN catalog_pages cp ON ci.page_id = cp.id WHERE {}",
            HAS_PIECE.replace("item_ids", "ci.item_ids")
        ),
        (among(id),),
    )?;
    let mention = |row: Row| {
        let mut row = Columns(row);
        Ok(Mention {
            id: row.get("ci_id")?,
            name: row.get_or("catalog_name", String::new())?,
            credits: row.get_or("cost_credits", 0)?,
            points: row.get_or("cost_points", 0)?,
            currency: row.get_or("points_type", 0)?,
            page: row.get_or("ci_page_id", 0)?,
            caption: row.get_or("page_caption", String::new())?,
        })
    };
    let offers: Result<Vec<Mention>, StoreError> = rows.into_iter().map(mention).collect();
    Ok(Some(Dossier {
        piece,
        extras,
        copies,
        offers: offers?,
    }))
}

fn among(id: i32) -> String {
    format!("%,{id},%")
}

fn exists(conn: &mut Conn, id: i32) -> Result<bool, StoreError> {
    let found: Option<i32> = conn.exec_first("SELECT id FROM items_base WHERE id = ?", (id,))?;
    Ok(found.is_some())
}

fn refit(conn: &mut Conn, id: i32, changes: &[Change]) -> Result<bool, StoreError> {
    let columns: Vec<String> = changes
        .iter()
        .map(|(column, _)| format!("`{}` = ?", column.name()))
        .collect();
    let mut values: Vec<Bound> = changes
        .iter()
        .map(|(_, value)| match value {
            Value::Number(number) => Bound::from(*number),
            Value::Height(height) => Bound::from(*height),
            Value::Text(text) => Bound::from(text.as_str()),
        })
        .collect();
    values.push(id.into());
    let query = format!("UPDATE items_base SET {} WHERE id = ?", columns.join(", "));
    conn.exec_drop(query, values)?;
    // What the database counts is what is other than before.
    exists(conn, id)
}

fn remove(conn: &mut Conn, id: i32) -> Result<Removal, StoreError> {
    if !exists(conn, id)? {
        return Ok(Removal::NotFound);
    }
    for query in [
        "SELECT COUNT(*) FROM items WHERE item_id = ?",
        "SELECT COUNT(*) FROM wired_chest_items WHERE item_id = ?",
    ] {
        let copies = count(conn, query, id)?;
        if copies > 0 {
            return Ok(Removal::InUse(copies));
        }
    }
    let query = format!("SELECT COUNT(*) FROM catalog_items WHERE {HAS_PIECE}");
    let offers = count(conn, &query, among(id))?;
    if offers > 0 {
        return Ok(Removal::Offered(offers));
    }
    conn.exec_drop("DELETE FROM items_base WHERE id = ?", (id,))?;
    Ok(Removal::Gone)
}

impl RefitRecords for MySqlStore {
    fn search_furniture(&self, wanted: &Search) -> Result<(Vec<Piece>, i32), StoreError> {
        search(&mut self.conn()?, wanted)
    }

    fn piece_with_sprite(&self, sprite: i32) -> Result<Option<i32>, StoreError> {
        let query = "SELECT id FROM items_base WHERE sprite_id = ? LIMIT 1";
        Ok(self.conn()?.exec_first(query, (sprite,))?)
    }

    fn classname(&self, piece: i32) -> Result<Option<String>, StoreError> {
        let query = "SELECT item_name FROM items_base WHERE id = ?";
        let name: Option<Option<String>> = self.conn()?.exec_first(query, (piece,))?;
        Ok(name.flatten())
    }

    fn piece_dossier(&self, piece: i32) -> Result<Option<Dossier>, StoreError> {
        dossier(&mut self.conn()?, piece)
    }

    fn refit_piece(&self, piece: i32, changes: &[Change]) -> Result<bool, StoreError> {
        refit(&mut self.conn()?, piece, changes)
    }

    fn remove_piece(&self, piece: i32) -> Result<Removal, StoreError> {
        remove(&mut self.conn()?, piece)
    }

    fn entitle_piece(&self, piece: i32, title: &str) -> Result<(), StoreError> {
        let query = "UPDATE items_base SET public_name = ? WHERE id = ?";
        Ok(self.conn()?.exec_drop(query, (title, piece))?)
    }

    fn note_refit(&self, note: &Note) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO furnidata_edit_log \
             (user_id, classname, action, old_name, new_name, old_description, new_description, timestamp) \
             VALUES (?, ?, ?, ?, ?, '', ?, ?)",
            (
                note.user,
                &note.classname,
                note.action,
                &note.before,
                &note.after,
                &note.description,
                note.at,
            ),
        )?)
    }

    fn piece_added_at(&self, classname: &str) -> Result<Option<i64>, StoreError> {
        let query = "SELECT MAX(timestamp) FROM furnidata_edit_log WHERE classname = ? AND action = 'create'";
        let at: Option<Option<i64>> = self.conn()?.exec_first(query, (classname,))?;
        Ok(at.flatten())
    }

    fn list_clothing(&self, found: &[(String, String)]) -> Result<usize, StoreError> {
        crate::clothing::table::list(&mut self.conn()?, found)
    }
}
