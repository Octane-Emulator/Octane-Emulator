//! What is in the shop, and what people have seen and bought of it.

use std::collections::{BTreeSet, HashMap};

use mysql::Row;
use mysql::prelude::Queryable;
use octane_persistence::{PooledConn, Prepared};

use super::{
    Assortment, Deal, Dealings, Featured, Leads, Mode, StoredEdition, StoredOffer, StoredPage,
    Wing, Wrapping,
};
use crate::bundle::table as bundles;
use crate::club::table as club;
use crate::store::{Columns, StoreError};
use crate::studio::Edition;

type Conn = Prepared<PooledConn>;

/// How many offers somebody is shown that they have bought from.
const MOST_RECENT: i32 = 50;
/// How many numbers of an edition are written down at once.
const AT_ONCE: usize = 500;

/// Everything that is sold.
const OFFERS: &str = "SELECT id, item_ids, page_id, catalog_name, cost_credits, cost_points, points_type, \
     amount, limited_stack, limited_sells, extradata, club_only, have_offer, offer_id, order_number, \
     rent_days, habbicon_id FROM catalog_items";

/// The same of what builders have on loan.
const BUILDERS_OFFERS: &str = "SELECT id, item_ids, page_id, catalog_name, 0 AS cost_credits, \
     0 AS cost_points, 0 AS points_type, 1 AS amount, 0 AS limited_stack, 0 AS limited_sells, extradata, \
     '0' AS club_only, '1' AS have_offer, id AS offer_id, order_number, 0 AS rent_days, 0 AS habbicon_id \
     FROM catalog_items_bc";

/// Everything about the shop. What cannot be read is reported, and is not in it.
pub(crate) fn assortment(conn: &mut Conn) -> Result<Assortment, StoreError> {
    let mut offers = read(
        conn.exec(format!("{OFFERS} ORDER BY id"), ())?,
        "an offer",
        offer,
    );
    let mut pages = read(
        conn.exec(
            "SELECT id, parent_id, caption_save, caption, page_layout, icon_image, min_rank, \
                     order_num, visible, enabled, club_only, catalog_mode, page_headline, \
                     page_teaser, page_special, page_text1, page_text2, page_text_details, \
                     page_text_teaser, includes, room_id \
                 FROM catalog_pages ORDER BY parent_id, id",
            (),
        )?,
        "a page",
        page,
    );
    bundles::look_into_rooms(conn, &mut pages, &mut offers)?;
    let players_rooms = bundles::players_rooms(conn, &pages).unwrap_or_else(|error| {
        tracing::error!(%error, "it is not known whose rooms are for sale");
        Vec::new()
    });
    Ok(Assortment {
        pages,
        players_rooms,
        builders_pages: read(
            conn.exec(
                "SELECT id, parent_id, caption AS caption_save, caption, page_layout, icon_image, \
                     1 AS min_rank, order_num, visible, enabled, '0' AS club_only, \
                     'BUILDERS_CLUB' AS catalog_mode, page_headline, page_teaser, page_special, \
                     page_text1, page_text2, page_text_details, page_text_teaser, '' AS includes, \
                     0 AS room_id \
                 FROM catalog_pages_bc ORDER BY parent_id, id",
                (),
            )?,
            "a builders' page",
            page,
        ),
        builders_offers: read(
            conn.exec(format!("{BUILDERS_OFFERS} ORDER BY id"), ())?,
            "a builders' offer",
            offer,
        ),
        editions: editions(conn, &offers)?,
        offers,
        featured: read(
            conn.exec(
                "SELECT slot_id, caption, image, type, expire_timestamp, page_name, page_id, \
                     product_name \
                 FROM catalog_featured_pages ORDER BY slot_id",
                (),
            )?,
            "what is to be seen",
            featured,
        ),
        wrapping: wrapping(conn)?,
        plans: club::plans(conn)?,
        deals: read(
            conn.exec(
                "SELECT id, offer_code, title, description, image, icon, end_timestamp, credits, \
                     points, points_type, purchase_limit, catalog_item, vars \
                 FROM catalog_target_offers WHERE end_timestamp > UNIX_TIMESTAMP() ORDER BY id",
                (),
            )?,
            "a deal",
            deal,
        ),
    })
}

/// What can be read of these.
fn read<T>(
    rows: Vec<Row>,
    what: &str,
    one: impl Fn(&mut Columns) -> Result<T, StoreError>,
) -> Vec<T> {
    rows.into_iter()
        .filter_map(|row| {
            one(&mut Columns(row))
                .inspect_err(|error| tracing::error!(%error, "{what} is left out"))
                .ok()
        })
        .collect()
}

fn page(row: &mut Columns) -> Result<StoredPage, StoreError> {
    let mode: String = row.get("catalog_mode")?;
    let includes: String = row.get("includes")?;
    Ok(StoredPage {
        id: row.get("id")?,
        parent: row.get("parent_id")?,
        name: row.get("caption_save")?,
        caption: row.get("caption")?,
        layout: row.get("page_layout")?,
        icon: row.get("icon_image")?,
        min_rank: row.get("min_rank")?,
        position: row.get("order_num")?,
        is_visible: row.flag("visible")?,
        is_enabled: row.flag("enabled")?,
        is_for_the_club: row.flag("club_only")?,
        mode: Mode::of(&mode),
        headline: row.get("page_headline")?,
        teaser: row.get("page_teaser")?,
        special: row.get_or("page_special", String::new())?,
        first_text: row.get_or("page_text1", String::new())?,
        second_text: row.get_or("page_text2", String::new())?,
        details: row.get_or("page_text_details", String::new())?,
        teaser_text: row.get_or("page_text_teaser", String::new())?,
        room: row.get_or("room_id", 0)?,
        includes: includes
            .split(';')
            .filter_map(|page| page.parse().ok())
            .collect(),
    })
}

fn offer(row: &mut Columns) -> Result<StoredOffer, StoreError> {
    Ok(StoredOffer {
        id: row.get("id")?,
        contents: row.get("item_ids")?,
        page: row.get("page_id")?,
        name: row.get("catalog_name")?,
        credits: row.get("cost_credits")?,
        points: row.get("cost_points")?,
        currency: row.get("points_type")?,
        amount: row.get("amount")?,
        edition: row.get("limited_stack")?,
        sold: row.get("limited_sells")?,
        details: row.get_or("extradata", String::new())?,
        is_for_the_club: row.flag("club_only")?,
        is_cheaper_by_the_dozen: row.flag("have_offer")?,
        finds: row.get("offer_id")?,
        position: row.get("order_number")?,
        rented_for: row.get("rent_days")?,
        icon: row.get("habbicon_id")?,
    })
}

fn featured(row: &mut Columns) -> Result<Featured, StoreError> {
    let leads: String = row.get("type")?;
    Ok(Featured {
        slot: row.get("slot_id")?,
        caption: row.get("caption")?,
        image: row.get("image")?,
        leads: match leads.as_str() {
            "page_id" => Leads::ToPage(row.get("page_id")?),
            "product_name" => Leads::ToProduct(row.get("product_name")?),
            _ => Leads::ToPageNamed(row.get("page_name")?),
        },
        until: row.get("expire_timestamp")?,
    })
}

fn wrapping(conn: &mut Conn) -> Result<Wrapping, StoreError> {
    let rows: Vec<(i32, i32, String)> = conn.exec(
        "SELECT sprite_id, item_id, type FROM gift_wrappers ORDER BY sprite_id DESC, id",
        (),
    )?;
    let (paper, boxes): (Vec<_>, Vec<_>) =
        rows.into_iter().partition(|(_, _, sort)| sort == "wrapper");
    let plain = |rows: Vec<(i32, i32, String)>| {
        rows.into_iter()
            .map(|(look, furniture, _)| (look, furniture))
            .collect()
    };
    Ok(Wrapping {
        paper: plain(paper),
        boxes: plain(boxes),
    })
}

/// The numbers of what there is an end to. Those that are not there yet are written down.
fn editions(
    conn: &mut Conn,
    offers: &[StoredOffer],
) -> Result<HashMap<i32, StoredEdition>, StoreError> {
    let rows: Vec<(i32, i32, i32)> = conn.exec(
        "SELECT catalog_item_id, number, user_id FROM catalog_items_limited \
         ORDER BY catalog_item_id, number",
        (),
    )?;
    let mut editions: HashMap<i32, StoredEdition> = HashMap::new();
    for (offer, number, user) in rows {
        let edition = editions.entry(offer).or_default();
        edition.total = edition.total.saturating_add(1);
        if user == 0 {
            edition.left.push(number);
        }
    }
    let pages: BTreeSet<i32> = conn
        .exec("SELECT id FROM catalog_pages", ())?
        .into_iter()
        .collect();
    for offer in offers {
        let is_sold = offer.problem().is_none() && pages.contains(&offer.page);
        if !is_sold || offer.edition <= 0 {
            continue;
        }
        let edition = editions.entry(offer.id).or_default();
        // The new ones follow the last that was made.
        let new: Vec<i32> = (edition.total.saturating_add(1)..=offer.edition).collect();
        number(conn, offer.id, &new)?;
        edition.total = edition.total.max(offer.edition);
        edition.left.extend(new);
    }
    Ok(editions)
}

/// Has there be so many more of an offer, with these numbers.
fn number<C: Queryable>(conn: &mut Prepared<C>, offer: i32, new: &[i32]) -> Result<(), StoreError> {
    for some in new.chunks(AT_ONCE) {
        let places = vec!["(?, ?)"; some.len()].join(", ");
        let values: Vec<i32> = some.iter().flat_map(|&number| [offer, number]).collect();
        conn.exec_drop(
            format!("INSERT INTO catalog_items_limited (catalog_item_id, number) VALUES {places}"),
            values,
        )?;
    }
    Ok(())
}

/// One offer, if it is there.
pub(crate) fn offer_of<C: Queryable>(
    conn: &mut Prepared<C>,
    wing: Wing,
    id: i32,
) -> Result<Option<StoredOffer>, StoreError> {
    let offers = match wing {
        Wing::Normal => OFFERS,
        Wing::Builders => BUILDERS_OFFERS,
    };
    let row: Option<Row> = conn.exec_first(format!("{offers} WHERE id = ?"), (id,))?;
    row.map(|row| offer(&mut Columns(row))).transpose()
}

/// What there is of an offer that there is an end to, once there are this many.
pub(crate) fn topped_up<C: Queryable>(
    conn: &mut Prepared<C>,
    offer: i32,
    most: i32,
) -> Result<Edition, StoreError> {
    let rows: Vec<(i32, i32)> = conn.exec(
        "SELECT number, user_id FROM catalog_items_limited WHERE catalog_item_id = ? ORDER BY number",
        (offer,),
    )?;
    let made = i32::try_from(rows.len()).unwrap_or(i32::MAX);
    let new: Vec<i32> = (made.saturating_add(1)..=most).collect();
    number(conn, offer, &new)?;
    let left = rows.into_iter().filter(|&(_, user)| user == 0);
    Ok(Edition {
        total: made.max(most),
        left: left.map(|(number, _)| number).collect(),
        new,
    })
}

/// The offers somebody has bought from last, the latest first.
pub(crate) fn bought_by(conn: &mut Conn, user: i32) -> Result<Vec<i32>, StoreError> {
    let rows: Vec<(i32, i64)> = conn.exec(
        "SELECT catalog_item_id, MAX(timestamp) AS last_ts FROM logs_shop_purchases \
         WHERE user_id = ? AND catalog_item_id > 0 \
         GROUP BY catalog_item_id ORDER BY last_ts DESC, MAX(id) DESC LIMIT ?",
        (user, MOST_RECENT),
    )?;
    Ok(rows.into_iter().map(|(offer, _)| offer).collect())
}

fn deal(row: &mut Columns) -> Result<Deal, StoreError> {
    Ok(Deal {
        id: row.get("id")?,
        code: row.get("offer_code")?,
        title: row.get("title")?,
        description: row.get("description")?,
        image: row.get("image")?,
        icon: row.get("icon")?,
        ends: row.get("end_timestamp")?,
        credits: row.get("credits")?,
        points: row.get("points")?,
        currency: row.get("points_type")?,
        most: row.get("purchase_limit")?,
        offer: row.get("catalog_item")?,
        words: row.get("vars")?,
    })
}

/// What somebody has done with a deal. From now on it is known that they have seen it.
pub(crate) fn dealings(conn: &mut Conn, user: i32, deal: i32) -> Result<Dealings, StoreError> {
    conn.exec_drop(
        "INSERT IGNORE INTO users_target_offer_purchases (user_id, offer_id) VALUES (?, ?)",
        (user, deal),
    )?;
    let found: Option<(i32, i32)> = conn.exec_first(
        "SELECT state, amount FROM users_target_offer_purchases WHERE user_id = ? AND offer_id = ?",
        (user, deal),
    )?;
    let (state, had) = found.unwrap_or_default();
    Ok(Dealings { state, had })
}

/// Writes down how somebody has left the window with a deal, if they have seen it.
pub(crate) fn leave_deal(
    conn: &mut Conn,
    user: i32,
    deal: i32,
    state: i32,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_target_offer_purchases SET state = ? WHERE user_id = ? AND offer_id = ?",
        (state, user, deal),
    )?)
}

/// The newest offer somebody has seen, or 0.
pub(crate) fn newest_seen(conn: &mut Conn, user: i32) -> Result<i32, StoreError> {
    let seen: Option<i32> = conn.exec_first(
        "SELECT last_seen_offer_id FROM users_catalog_new_additions WHERE user_id = ?",
        (user,),
    )?;
    Ok(seen.unwrap_or(0))
}

/// Writes down that somebody has seen what is new.
pub(crate) fn see_newest(conn: &mut Conn, user: i32, offer: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO users_catalog_new_additions (user_id, last_seen_offer_id, seen_at) \
         VALUES (?, ?, UNIX_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE \
             last_seen_offer_id = GREATEST(last_seen_offer_id, VALUES(last_seen_offer_id)), \
             seen_at = VALUES(seen_at)",
        (user, offer),
    )?)
}
