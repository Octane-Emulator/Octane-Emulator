//! Rooms that are sold, in the database.

use mysql::{Transaction, TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::{ForSale, PAGE, Sale, Sold, written};
use crate::shop::till::{Price, award, id_of, take};
use crate::shop::{StoredOffer, StoredPage, in_map_order};
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// Furniture that is not copied with a room, because it is somebody's way into it from outside.
pub(crate) const NOT_COPIED: &str = "SELECT id FROM items_base \
     WHERE interaction_type = 'wf_xtra_var_web_api' OR item_name = 'wf_xtra_var_web_api'";

/// How many there are of each kind of furniture in a room, or `None` when there is no such room.
pub(crate) fn inside(conn: &mut Conn, room: i32) -> Result<Option<Vec<(i32, i64)>>, StoreError> {
    let is_there: Option<i32> = conn.exec_first("SELECT id FROM rooms WHERE id = ?", (room,))?;
    if is_there.is_none() {
        return Ok(None);
    }
    let inside = conn.exec(
        "SELECT item_id, COUNT(*) FROM items WHERE room_id = ? GROUP BY item_id ORDER BY item_id",
        (room,),
    )?;
    Ok(Some(inside))
}

/// Has every offer for a room say what is in that room now.
pub(crate) fn look_into_rooms(
    conn: &mut Conn,
    pages: &[StoredPage],
    offers: &mut [StoredOffer],
) -> Result<(), StoreError> {
    for page in pages.iter().filter(|page| page.sells_room()) {
        let Some(inside) = inside(conn, page.room)? else {
            tracing::warn!(
                page = page.id,
                room = page.room,
                "a page is for no room there is"
            );
            continue;
        };
        let on_page = offers.iter().filter(|offer| offer.page == page.id);
        let numbers = in_map_order(on_page.map(|offer| offer.id).collect());
        let sold = numbers.first().copied();
        if let Some(offer) = offers.iter_mut().find(|offer| Some(offer.id) == sold) {
            offer.contents = written(&inside, &offer.details);
        }
    }
    Ok(())
}

/// Gives somebody a room like another and takes what it costs, or neither.
pub(crate) fn buy(conn: &mut Conn, sale: &Sale) -> Result<Sold, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let sold = buy_within(&mut work, sale)?;
    match sold {
        Sold::Done { .. } => work.commit()?,
        Sold::TooMany(_) | Sold::TooPoor | Sold::NoRoom => work.rollback()?,
    }
    Ok(sold)
}

fn buy_within(work: &mut Work<'_>, sale: &Sale) -> Result<Sold, StoreError> {
    // Whatever else they buy waits for this.
    let _them: Option<i32> =
        work.exec_first("SELECT id FROM users WHERE id = ? FOR UPDATE", (sale.user,))?;
    let count: Option<i32> = work.exec_first(
        "SELECT COUNT(*) FROM rooms WHERE owner_id = ?",
        (sale.user,),
    )?;
    let count = count.unwrap_or(0);
    if count >= sale.most {
        return Ok(Sold::TooMany(count));
    }
    let price = Price {
        credits: if sale.is_spared_credits {
            0
        } else {
            sale.credits
        },
        points: if sale.is_spared_points {
            0
        } else {
            sale.points
        },
        currency: sale.currency,
    };
    let name = format!("catalog-payment:{}", sale.user);
    let Some(paid) = take(work, sale.user, price, &name, true)? else {
        return Ok(Sold::TooPoor);
    };
    let Some((room, name)) = copy(work, sale)? else {
        return Ok(Sold::NoRoom);
    };
    let mut badges = Vec::new();
    for code in &sale.badges {
        badges.extend(award(work, sale.user, code)?);
    }
    Ok(Sold::Done {
        room,
        name,
        paid,
        badges,
    })
}

/// Makes a room like another: how it looks, the furniture in it and, if they come with it, the bots.
fn copy(work: &mut Work<'_>, sale: &Sale) -> Result<Option<(i32, String)>, StoreError> {
    let written = work.exec_iter(
        "INSERT INTO rooms (owner_id, owner_name, name, description, model, password, state, \
             users_max, category, paper_floor, paper_wall, paper_landscape, thickness_wall, \
             wall_height, thickness_floor, moodlight_data, override_model) \
         SELECT ?, ?, name, description, model, password, state, users_max, category, \
             paper_floor, paper_wall, paper_landscape, thickness_wall, wall_height, \
             thickness_floor, moodlight_data, override_model \
         FROM rooms WHERE id = ?",
        (sale.user, &sale.name, sale.room),
    )?;
    let room = id_of(&written);
    drop(written);
    let made: Option<(i32, String)> =
        work.exec_first("SELECT id, name FROM rooms WHERE id = ?", (room,))?;
    let Some((room, name)) = made else {
        return Ok(None);
    };
    work.exec_drop(
        format!(
            "INSERT INTO items (user_id, room_id, item_id, wall_pos, x, y, z, rot, extra_data, \
                 wired_data, limited_data, guild_id, allow_underpass) \
             SELECT :user, :room, item_id, wall_pos, x, y, z, rot, extra_data, wired_data, '0:0', \
                 0, allow_underpass \
             FROM items WHERE room_id = :like AND item_id NOT IN ({NOT_COPIED}) ORDER BY id"
        ),
        params! { "user" => sale.user, "room" => room, "like" => sale.room },
    )?;
    work.exec_drop(
        "INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) \
         SELECT :room, CONCAT('custom_', :room), m.door_x, m.door_y, m.door_dir, m.heightmap \
         FROM room_models_custom m JOIN rooms r ON r.id = m.id \
         WHERE m.id = :like AND r.override_model = '1' LIMIT 1",
        params! { "room" => room, "like" => sale.room },
    )?;
    if sale.has_bots {
        // As the emulator writes them: each line with an end behind it, and none for a bot that had none.
        work.exec_drop(
            "INSERT INTO bots (user_id, room_id, name, motto, figure, gender, x, y, z, \
                 chat_lines, chat_auto, chat_random, chat_delay, dance, type) \
             SELECT :user, :room, name, motto, figure, gender, x, y, z, \
                 CASE WHEN chat_lines = '' THEN '\r' \
                     WHEN TRIM(TRAILING '\r' FROM chat_lines) = '' THEN '' \
                     ELSE CONCAT(TRIM(TRAILING '\r' FROM chat_lines), '\r') END, \
                 chat_auto, chat_random, chat_delay, dance, type \
             FROM bots WHERE room_id = :like ORDER BY id",
            params! { "user" => sale.user, "room" => room, "like" => sale.room },
        )?;
    }
    Ok(Some((room, name)))
}

/// Puts up a room for sale on a page of its own, and gives back the number of that.
pub(crate) fn list(conn: &mut Conn, listing: &ForSale) -> Result<Option<i32>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let made = work.exec_iter(
        "INSERT INTO catalog_pages (parent_id, caption, caption_save, icon_image, icon_color, \
             visible, enabled, min_rank, page_layout, room_id, catalog_mode, order_num, \
             club_only, vip_only, page_headline, page_teaser, page_special, page_text1, \
             page_text2, page_text_details, page_text_teaser, includes) \
         SELECT ?, CONCAT('Room Bundle: ', name), CONCAT(?, id), 0, 1, '1', '1', ?, \
             'room_bundle', id, 'NORMAL', 1, '0', '0', '', '', '', '', '', '', '', '' \
         FROM rooms WHERE id = ?",
        (listing.parent, PAGE, listing.min_rank, listing.room),
    )?;
    let page = made.last_insert_id();
    drop(made);
    let Some(page) = page.and_then(|page| i32::try_from(page).ok()) else {
        return Ok(None);
    };
    work.exec_drop(
        "INSERT INTO catalog_items (page_id, item_ids, catalog_name, cost_credits, cost_points, \
             points_type) VALUES (?, '', 'room_bundle', ?, ?, ?)",
        (page, listing.credits, listing.points, listing.currency),
    )?;
    work.commit()?;
    Ok(Some(page))
}
