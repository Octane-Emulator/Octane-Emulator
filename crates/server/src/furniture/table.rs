//! The catalogue and everybody's furniture.

use std::sync::Arc;

use mysql::{PooledConn, params};
use polaris_game::furniture::{Drawing, Kind, Limited, Mount, Nature, Record, Spot};
use polaris_game::{Definition, Item, ItemId};
use polaris_persistence::Prepared;

use super::{Article, Category, Place, StoredItem};
use crate::link::table as link;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// How high something is that is said to have no height: enough for what is on top of it to be above
/// it, and too little to see.
const HARDLY_ANY_HEIGHT: f64 = 1e-6;

/// Copies, with the names of their owners. What they are to be of follows.
const ITEMS: &str = "\
    SELECT i.id, i.item_id, i.user_id, i.room_id, i.x, i.y, i.z, i.rot, i.wall_pos, i.extra_data, \
        i.wired_data, i.limited_data, i.expires, i.allow_underpass, u.username AS owner_name \
    FROM items i LEFT JOIN users u ON u.id = i.user_id ";

/// The whole catalogue. A piece that cannot be read is reported, and is not in it.
pub(crate) fn catalogue(conn: &mut Conn) -> Result<Vec<Article>, StoreError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT id, sprite_id, public_name, item_name, type, width, length, stack_height, \
             allow_stack, allow_walk, allow_sit, allow_lay, allow_trade, allow_recycle, \
             allow_marketplace_sell, allow_inventory_stack, interaction_type, \
             interaction_modes_count, multiheight \
         FROM items_base",
        (),
    )?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            article(&mut Columns(row))
                .inspect_err(|error| tracing::error!(%error, "a piece of furniture is left out"))
                .ok()
        })
        .collect())
}

/// The furniture in a room.
pub(crate) fn in_room(conn: &mut Conn, room: i32) -> Result<Vec<StoredItem>, StoreError> {
    stored(conn.exec(format!("{ITEMS} WHERE i.room_id = ?"), (room,))?)
}

/// The boxes in a room that somebody has set.
pub(crate) fn boxes_in(conn: &mut Conn, room: i32) -> Result<Vec<StoredItem>, StoreError> {
    let query = format!("{ITEMS} WHERE i.room_id = ? AND i.wired_data <> ''");
    stored(conn.exec(query, (room,))?)
}

/// The boxes in the rooms of somebody, but for one, that others may go by and that somebody has set.
pub(crate) fn offered_by(
    conn: &mut Conn,
    owner: i32,
    but: i32,
) -> Result<Vec<StoredItem>, StoreError> {
    const KINDS: &str = "('wf_var_user', 'wf_var_room', 'wf_xtra_text_output_global')";
    let query = format!(
        "{ITEMS} INNER JOIN rooms r ON r.id = i.room_id INNER JOIN items_base b ON b.id = i.item_id \
         WHERE r.owner_id = ? AND r.id <> ? AND i.wired_data <> '' \
             AND (b.interaction_type IN {KINDS} OR b.item_name IN {KINDS}) ORDER BY i.id"
    );
    stored(conn.exec(query, (owner, but))?)
}

/// The furniture somebody has that is in no room. What they have on loan from a builders' club is
/// not theirs.
pub(crate) fn of_user(conn: &mut Conn, user: i32) -> Result<Vec<StoredItem>, StoreError> {
    stored(conn.exec(
        format!(
            "{ITEMS} WHERE i.user_id = ? AND i.room_id = 0 \
             AND NOT EXISTS (SELECT 1 FROM builders_club_items b WHERE b.item_id = i.id)"
        ),
        (user,),
    )?)
}

/// Writes down where in a room a copy is, and its state.
pub(crate) fn put(conn: &mut Conn, room: i32, record: &Record) -> Result<(), StoreError> {
    let (square, facing, z, wall) = match &record.spot {
        Spot::Floor {
            position,
            rotation,
            z,
        } => (Some(position), Some(rotation.rotation()), Some(z), None),
        Spot::Wall(place) => (None, None, None, Some(place.as_str())),
    };
    // What a piece on a wall has for a square stays what it was, and the other way round.
    Ok(conn.exec_drop(
        "UPDATE items SET user_id = :owner, room_id = :room, extra_data = :state, \
             allow_underpass = :underpass, x = COALESCE(:x, x), y = COALESCE(:y, y), \
             z = COALESCE(:z, z), rot = COALESCE(:facing, rot), \
             wall_pos = COALESCE(:wall, wall_pos) \
         WHERE id = :id",
        params! {
            "id" => record.id.get(),
            "owner" => record.owner,
            "room" => room,
            "state" => &record.state,
            "underpass" => record.allows_underpass,
            "x" => square.map(|square| square.x),
            "y" => square.map(|square| square.y),
            "z" => z,
            "facing" => facing,
            "wall" => wall,
        },
    )?)
}

/// Writes down that a copy is in no room, and its state. A box is no longer set to anything then, and a Link is on no
/// network.
pub(crate) fn put_away(conn: &mut Conn, item: &Item) -> Result<(), StoreError> {
    let nature = item.definition.kind.nature;
    if nature == Nature::Link {
        link::forget(conn, item.id)?;
    }
    let is_wired = matches!(nature, Nature::Wired(_));
    Ok(conn.exec_drop(
        "UPDATE items SET user_id = ?, room_id = 0, extra_data = ?, \
             wired_data = IF(?, '', wired_data) \
         WHERE id = ?",
        (item.owner.id, &item.state, is_wired, item.id.get()),
    )?)
}

/// Writes down what a box is set to.
pub(crate) fn wire(conn: &mut Conn, item: ItemId, setup: &str) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE items SET wired_data = ? WHERE id = ?",
        (setup, item.get()),
    )?)
}

fn article(row: &mut Columns) -> Result<Article, StoreError> {
    let name: String = row.get("item_name")?;
    let public_name: String = row.get("public_name")?;
    let behaviour: String = row.get_or("interaction_type", String::new())?;
    let mount: String = row.get("type")?;
    let height: f64 = row.get("stack_height")?;
    let heights: String = row.get_or("multiheight", String::new())?;

    Ok(Article {
        category: Category::of(&behaviour, &name),
        is_tradable: row.flag("allow_trade")?,
        is_recyclable: row.flag("allow_recycle")?,
        is_sellable: row.flag("allow_marketplace_sell")?,
        is_stackable: row.flag("allow_inventory_stack")?,
        definition: Arc::new(Definition {
            id: row.get("id")?,
            sprite: row.get("sprite_id")?,
            // There are other letters than these two, for what is no furniture at all.
            mount: if mount.eq_ignore_ascii_case("i") {
                Mount::Wall
            } else {
                Mount::Floor
            },
            width: row.get("width")?,
            length: row.get("length")?,
            height: if height == 0.0 {
                HARDLY_ANY_HEIGHT
            } else {
                height
            },
            heights: heights_of(&heights),
            allows_stacking: row.flag("allow_stack")?,
            allows_walking: row.flag("allow_walk")?,
            allows_sitting: row.flag("allow_sit")?,
            allows_lying: row.flag("allow_lay")?,
            states: row.get("interaction_modes_count")?,
            kind: Kind::of(&behaviour, &public_name, &name),
            drawing: Drawing::default(),
            name,
            title: public_name,
        }),
    })
}

fn stored(rows: Vec<mysql::Row>) -> Result<Vec<StoredItem>, StoreError> {
    rows.into_iter()
        .map(|row| {
            let mut row = Columns(row);
            let limited: String = row.get("limited_data")?;
            let expires: i64 = row.get("expires")?;
            Ok(StoredItem {
                id: row.get("id")?,
                article: row.get_or("item_id", 0)?,
                owner: row.get("user_id")?,
                owner_name: row.get_or("owner_name", String::new())?,
                place: Place {
                    room: row.get("room_id")?,
                    x: row.get("x")?,
                    y: row.get("y")?,
                    z: row.get("z")?,
                    rotation: row.get("rot")?,
                    wall: row.get("wall_pos")?,
                },
                state: row.get("extra_data")?,
                setup: row.get_or("wired_data", String::new())?,
                limited: limited_of(&limited),
                rented_until: (expires > 0).then_some(expires),
                allows_underpass: row.flag("allow_underpass")?,
            })
        })
        .collect()
}

/// `0;1.5;2` is three heights. A single number is none: the piece has the one it has.
fn heights_of(heights: &str) -> Vec<f64> {
    if !heights.contains(';') {
        return Vec::new();
    }
    heights
        .split(';')
        .filter_map(|height| height.trim().parse().ok())
        .filter(|height: &f64| height.is_finite())
        .collect()
}

/// `50:3` is the third of fifty, and `0:0` is a copy like any other.
fn limited_of(text: &str) -> Option<Limited> {
    let (of, number) = text.split_once(':')?;
    let (of, number) = (of.parse().ok()?, number.parse().ok()?);
    (of > 0).then_some(Limited { number, of })
}

#[cfg(test)]
mod tests {
    use polaris_game::furniture::Limited;

    use super::{heights_of, limited_of};

    #[test]
    fn heights_come_in_lists() {
        assert_eq!(heights_of("0;1.5; 2"), [0.0, 1.5, 2.0]);
        assert_eq!(heights_of("1;much;NaN;2"), [1.0, 2.0]);
        assert_eq!(heights_of("1.5"), [0.0; 0]);
        assert_eq!(heights_of(""), [0.0; 0]);
    }

    #[test]
    fn a_copy_of_an_edition_says_which_one_it_is() {
        assert_eq!(limited_of("50:3"), Some(Limited { number: 3, of: 50 }));
        for none in ["0:0", "", "3", "a:b"] {
            assert_eq!(limited_of(none), None, "{none:?}");
        }
    }
}
