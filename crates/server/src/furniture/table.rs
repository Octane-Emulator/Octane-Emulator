//! The catalogue and everybody's furniture.

use std::collections::HashMap;
use std::sync::Arc;

use mysql::prelude::Queryable;
use mysql::{Transaction, TxOpts, params};
use octane_game::furniture::highscore::Marks;
use octane_game::furniture::{
    Cracks, Crest, CrestLook, Dial, Drawing, Kind, Lights, Limited, Membership, Mount, Nature,
    Parcel, Record, Service, Shuffle, Spot, Worth,
};
use octane_game::{Definition, Item, ItemId, Lease};
use octane_persistence::{PooledConn, Prepared};

use super::catalogue::is_for_pets;
use super::letting::{Hindrance, Let, Tenancy};
use super::plants;
use super::rental::{self, Extended, Extension};
use super::{Article, Category, Haul, Make, Place, Remains, Sort, StoredItem, palette};
use crate::chest::table::{self as chest, Release};
use crate::chest::{Emptied, StoredChest};
use crate::games::boards;
use crate::link::table as link;
use crate::pet::attire::attire;
use crate::purse::{Verdict, table::book_within};
use crate::shop::till::{begun, id_of};
use crate::store::{Columns, StoreError};
use crate::wired::api::boxes;

type Conn = Prepared<PooledConn>;

/// How high something is that is said to have no height: enough for what is on top of it to be above
/// it, and too little to see.
const HARDLY_ANY_HEIGHT: f64 = 1e-6;

/// Copies, with the names of their owners and what the groups they belong to look like. What they are to be of follows.
const ITEMS: &str = "\
    SELECT i.id, i.item_id, i.user_id, i.room_id, i.x, i.y, i.z, i.rot, i.wall_pos, i.extra_data, \
        i.wired_data, i.limited_data, i.expires, i.allow_underpass, u.username AS owner_name, \
        i.guild_id, g.badge AS guild_badge, s.firstvalue AS guild_colour, \
        b.firstvalue AS guild_ground, l.user_id AS borrower \
    FROM items i LEFT JOIN users u ON u.id = i.user_id \
    LEFT JOIN builders_club_items l ON l.item_id = i.id \
    LEFT JOIN (guilds g INNER JOIN users o ON o.id = g.user_id INNER JOIN rooms r ON r.id = g.room_id) \
        ON g.id = i.guild_id \
    LEFT JOIN guilds_elements s ON s.id = g.color_one AND s.type = 'symbol_color' \
    LEFT JOIN guilds_elements b ON b.id = g.color_two AND b.type = 'background_color' ";

/// The whole catalogue. A piece that cannot be read is reported, and is not in it.
pub(crate) fn catalogue(conn: &mut Conn) -> Result<Vec<Article>, StoreError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT id, sprite_id, public_name, item_name, type, width, length, stack_height, \
             allow_stack, allow_walk, allow_sit, allow_lay, allow_trade, allow_recycle, \
             allow_marketplace_sell, allow_inventory_stack, allow_gift, effect_id_male, effect_id_female, \
             clothing_on_walk, interaction_type, interaction_modes_count, multiheight, customparams, vending_ids \
         FROM items_base",
        (),
    )?;
    let mut cracks = cracks(conn)?;
    let plants = plants::sorts(conn)?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            article(&mut Columns(row), &mut cracks, &plants)
                .inspect_err(|error| tracing::error!(%error, "a piece of furniture is left out"))
                .ok()
        })
        .collect())
}

/// What it takes to break some pieces, and what is in them. What the table gives last of a piece counts, as an
/// old hotel may have several rows of one.
fn cracks(conn: &mut Conn) -> Result<HashMap<i32, Cracks>, StoreError> {
    type Row = (
        i32,
        i32,
        String,
        i32,
        Option<i32>,
        Option<String>,
        String,
        String,
    );
    let rows: Vec<Row> = conn.exec(
        "SELECT item_id, count, prizes, required_effect, subscription_duration, subscription_type, \
         achievement_tick, achievement_cracked FROM items_crackable",
        (),
    )?;
    let cracks = |(item, blows, prizes, costume, days, club, each, last): Row| {
        let club = match club.as_deref() {
            Some("hc") => Some(Membership::Club),
            Some("bc") => Some(Membership::Builders),
            _ => None,
        };
        let cracks = Cracks {
            blows,
            costume,
            prizes: Cracks::prizes(&prizes),
            membership: club.zip(days),
            counts_for: (each, last),
        };
        (item, cracks)
    };
    Ok(rows.into_iter().map(cracks).collect())
}

/// Gives somebody what was in something that is broken, and is rid of it if it is gone, or neither. `None` when it
/// was gone already.
pub(crate) fn empty(
    conn: &mut Conn,
    remains: &Remains,
) -> Result<Option<Vec<StoredItem>>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    if remains.is_gone {
        let gone = work
            .exec_iter("DELETE FROM items WHERE id = ?", (remains.item,))?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(None);
        }
    }
    let mut prize = Vec::new();
    if let Some(article) = remains.prize
        && boxes::may_have(&mut work, remains.finder, article)?
    {
        let id = id_of(&work.exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, ?, '0:0')",
            (remains.finder, article, &remains.state),
        )?);
        prize.extend(one(&mut work, id)?);
    }
    work.commit()?;
    Ok(Some(prize))
}

/// What may be in a box of some colour, or of none, that two people open: what the shop sells, and how likely each is.
pub(crate) fn mysteries(
    conn: &mut Conn,
    colour: Option<&str>,
) -> Result<Vec<(i32, i32)>, StoreError> {
    Ok(conn.exec(
        "SELECT catalog_item_id, weight FROM mystery_box_prizes \
         WHERE enabled = 1 AND (colour = ? OR colour = '')",
        (colour.unwrap_or_default(),),
    )?)
}

/// Makes a piece of furniture for somebody. `None` is when there is no such article.
pub(crate) fn make(
    work: &mut Prepared<Transaction<'_>>,
    user: i32,
    article: i32,
) -> Result<Option<StoredItem>, StoreError> {
    let known: Option<i32> =
        work.exec_first("SELECT id FROM items_base WHERE id = ?", (article,))?;
    if known.is_none() || !boxes::may_have(work, user, article)? {
        return Ok(None);
    }
    let id = id_of(&work.exec_iter(
        "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, '', '0:0')",
        (user, article),
    )?);
    one(work, id)
}

/// Makes some copies of an article for somebody, all of them or none.
pub(crate) fn make_several(
    conn: &mut Conn,
    user: i32,
    article: i32,
    amount: u8,
) -> Result<Vec<StoredItem>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut made = Vec::new();
    for _ in 0..amount {
        let Some(item) = make(&mut work, user, article)? else {
            break;
        };
        made.push(item);
    }
    work.commit()?;
    Ok(made)
}

/// Makes so many copies of an article for somebody who gives them to themselves, in this state if it is any, and all of them
/// or none. There are none of what there is only so much of, nor of what nobody can have as many of.
pub(crate) fn donate(
    conn: &mut Conn,
    user: i32,
    article: i32,
    state: &str,
    amount: u16,
) -> Result<Vec<StoredItem>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let known: Option<i32> =
        work.exec_first("SELECT id FROM items_base WHERE id = ?", (article,))?;
    let limited: Option<i32> = work.exec_first(
        "SELECT 1 FROM items WHERE item_id = ? AND limited_data <> '0:0' LIMIT 1",
        (article,),
    )?;
    let is_too_much = boxes::refuses(&mut work, user, article, amount.into())?.is_some();
    if known.is_none() || limited.is_some() || is_too_much {
        work.rollback()?;
        return Ok(Vec::new());
    }
    let state = begun(&mut work, article, state)?;
    let mut made = Vec::with_capacity(amount.into());
    for _ in 0..amount {
        made.push(id_of(&work.exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, ?, '0:0')",
            (user, article, &state),
        )?));
    }
    // There is nothing in a chest that is new.
    let made = several(&mut work, &made)?;
    work.commit()?;
    Ok(made)
}

/// Deletes these copies of somebody's, but for those that are in a room or are not theirs. Whoever a chest among them
/// belongs to has what was in it. `None` when that cannot be given to them, and then all of it stays.
pub(crate) fn take_several(
    conn: &mut Conn,
    user: i32,
    items: &[ItemId],
) -> Result<Option<Vec<(i32, Emptied)>>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut released = Vec::new();
    for item in items {
        let id = item.get();
        let is_theirs: Option<i32> = work.exec_first(
            "SELECT 1 FROM items WHERE id = ? AND user_id = ? AND room_id = 0 FOR UPDATE",
            (id, user),
        )?;
        if is_theirs.is_none() {
            continue;
        }
        let Release::Done(emptied) = chest::release_within(&mut work, id)? else {
            work.rollback()?;
            return Ok(None);
        };
        released.extend(emptied);
        work.exec_drop("DELETE FROM items WHERE id = ?", (id,))?;
        link::forget(&mut work, *item)?;
    }
    work.commit()?;
    Ok(Some(released))
}

/// Uses up a box and its key, and gives both people what they get, or nothing of it. `None` when one was gone already.
pub(crate) fn share_out(
    conn: &mut Conn,
    haul: &Haul,
) -> Result<Option<[Vec<StoredItem>; 2]>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    for spent in haul.spent {
        let gone = work
            .exec_iter("DELETE FROM items WHERE id = ? AND user_id = ?", spent)?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(None);
        }
    }
    let mut shares = [Vec::new(), Vec::new()];
    let people = haul.spent.iter().map(|&(_, user)| user);
    for ((user, prizes), share) in people.zip(&haul.prizes).zip(&mut shares) {
        for &article in prizes {
            if !boxes::may_have(&mut work, user, article)? {
                continue;
            }
            let id = id_of(&work.exec_iter(
                "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, '', '0:0')",
                (user, article),
            )?);
            share.extend(one(&mut work, id)?);
        }
    }
    work.commit()?;
    Ok(Some(shares))
}

/// The furniture in a room.
pub(crate) fn in_room(conn: &mut Conn, room: i32) -> Result<Vec<StoredItem>, StoreError> {
    const WHICH: &str = "i.room_id = ?";
    let rows = conn.exec(format!("{ITEMS} WHERE {WHICH}"), (room,))?;
    let chests = chest::chests(conn, WHICH, (room,).into())?;
    let boards = boards::marks(conn, WHICH, (room,).into())?;
    stored(rows, pairs(conn, WHICH, &[room])?, chests, boards)
}

/// The boxes in a room that somebody has set.
pub(crate) fn boxes_in(conn: &mut Conn, room: i32) -> Result<Vec<StoredItem>, StoreError> {
    let query = format!("{ITEMS} WHERE i.room_id = ? AND i.wired_data <> ''");
    stored(
        conn.exec(query, (room,))?,
        Vec::new(),
        HashMap::new(),
        HashMap::new(),
    )
}

/// The boxes in the rooms of somebody, but for one, that others may go by and that somebody has set.
pub(crate) fn offered_by(
    conn: &mut Conn,
    owner: i32,
    but: i32,
) -> Result<Vec<StoredItem>, StoreError> {
    const KINDS: &str = "('wf_var_user', 'wf_var_room', 'wf_xtra_text_output_global')";
    let query = format!(
        "{ITEMS} INNER JOIN rooms home ON home.id = i.room_id \
             INNER JOIN items_base base ON base.id = i.item_id \
         WHERE home.owner_id = ? AND home.id <> ? AND i.wired_data <> '' \
             AND (base.interaction_type IN {KINDS} OR base.item_name IN {KINDS}) ORDER BY i.id"
    );
    stored(
        conn.exec(query, (owner, but))?,
        Vec::new(),
        HashMap::new(),
        HashMap::new(),
    )
}

/// The furniture somebody has that is in no room. What they have on loan from a builders' club is
/// not theirs.
pub(crate) fn of_user(conn: &mut Conn, user: i32) -> Result<Vec<StoredItem>, StoreError> {
    const WHICH: &str = "i.user_id = ? AND i.room_id = 0";
    let rows = conn.exec(
        format!(
            "{ITEMS} WHERE {WHICH} \
             AND NOT EXISTS (SELECT 1 FROM builders_club_items b WHERE b.item_id = i.id)"
        ),
        (user,),
    )?;
    let chests = chest::chests(conn, WHICH, (user,).into())?;
    let boards = boards::marks(conn, WHICH, (user,).into())?;
    stored(rows, pairs(conn, WHICH, &[user])?, chests, boards)
}

/// One copy, if there is such a one.
pub(crate) fn one<C: Queryable>(
    conn: &mut Prepared<C>,
    item: i32,
) -> Result<Option<StoredItem>, StoreError> {
    const WHICH: &str = "i.id = ?";
    let rows = conn.exec(format!("{ITEMS} WHERE {WHICH}"), (item,))?;
    let chests = chest::chests(conn, WHICH, (item,).into())?;
    let boards = boards::marks(conn, WHICH, (item,).into())?;
    let copies = stored(rows, pairs(conn, WHICH, &[item])?, chests, boards)?;
    Ok(copies.into_iter().next())
}

/// These copies, in this order. None of them is a chest.
pub(crate) fn several<C: Queryable>(
    conn: &mut Prepared<C>,
    items: &[i32],
) -> Result<Vec<StoredItem>, StoreError> {
    let mut copies = Vec::with_capacity(items.len());
    for items in items.chunks(500) {
        let marks = vec!["?"; items.len()].join(", ");
        let which = format!("i.id IN ({marks})");
        let rows = conn.exec(format!("{ITEMS} WHERE {which}"), items.to_vec())?;
        let boards = boards::marks(conn, &which, items.to_vec().into())?;
        let pairs = pairs(conn, &which, items)?;
        copies.extend(stored(rows, pairs, HashMap::new(), boards)?);
    }
    let place: HashMap<i32, usize> = items.iter().copied().zip(0..).collect();
    copies.sort_by_key(|copy| place.get(&copy.id).copied());
    Ok(copies)
}

/// Which teleporters lead to which others, of those that are so. The other may be in a chest, and come out again.
fn pairs<C: Queryable>(
    conn: &mut Prepared<C>,
    which: &str,
    of: &[i32],
) -> Result<Vec<(i32, i32)>, StoreError> {
    let from = |one, other| {
        format!(
            "SELECT i.id, t.teleport_{other}_id FROM items i \
             INNER JOIN items_teleports t ON t.teleport_{one}_id = i.id \
             LEFT JOIN items o ON o.id = t.teleport_{other}_id \
             LEFT JOIN wired_chest_items stowed ON stowed.id = t.teleport_{other}_id \
             WHERE {which} AND (o.id IS NOT NULL OR stowed.id IS NOT NULL)"
        )
    };
    let (there, back) = (from("one", "two"), from("two", "one"));
    Ok(conn.exec(format!("{there} UNION ALL {back}"), of.repeat(2))?)
}

/// The room and the number of the teleporter another leads to, if that is in a room.
pub(crate) fn leads_to(conn: &mut Conn, item: i32) -> Result<Option<(i32, i32)>, StoreError> {
    let Some((_, to)) = pairs(conn, "i.id = ?", &[item])?.into_iter().next() else {
        return Ok(None);
    };
    let place: Option<(i32, i32)> =
        conn.exec_first("SELECT room_id, id FROM items WHERE id = ?", (to,))?;
    Ok(place.filter(|(room, _)| *room > 0))
}

/// The room and the number of any hopper but this one, of those that are of a kind of furniture and in a room open to
/// everybody.
pub(crate) fn another_hopper(
    conn: &mut Conn,
    item: i32,
    kind: i32,
) -> Result<Option<(i32, i32)>, StoreError> {
    Ok(conn.exec_first(
        "SELECT i.room_id, i.id FROM items_hoppers h \
         INNER JOIN items i ON i.id = h.item_id \
         INNER JOIN rooms r ON r.id = i.room_id \
         WHERE h.base_item = ? AND i.id != ? AND i.room_id > 0 AND r.state = 'open' \
         ORDER BY RAND() LIMIT 1",
        (kind, item),
    )?)
}

/// Has two teleporters lead to each other, and says which ones led to either until now.
pub(crate) fn relink(conn: &mut Conn, one: i32, other: i32) -> Result<Vec<i32>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let was: Vec<(i32, i32)> = work.exec(
        "SELECT teleport_one_id, teleport_two_id FROM items_teleports \
         WHERE teleport_one_id IN (?, ?) OR teleport_two_id IN (?, ?)",
        (one, other, one, other),
    )?;
    work.exec_drop(
        "DELETE FROM items_teleports \
         WHERE teleport_one_id IN (?, ?) OR teleport_two_id IN (?, ?)",
        (one, other, one, other),
    )?;
    work.exec_drop(
        "INSERT INTO items_teleports (teleport_one_id, teleport_two_id) VALUES (?, ?)",
        (one, other),
    )?;
    work.commit()?;
    let all = was.into_iter().flat_map(|(from, to)| [from, to]);
    Ok(all.filter(|&id| id != one && id != other).collect())
}

/// Writes down where in a room a copy is, and its state.
pub(crate) fn put<C: Queryable>(
    conn: &mut Prepared<C>,
    room: i32,
    record: &Record,
) -> Result<(), StoreError> {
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
pub(crate) fn put_away<C: Queryable>(
    conn: &mut Prepared<C>,
    item: &Item,
) -> Result<(), StoreError> {
    let nature = item.definition.kind.nature;
    if nature == Nature::Link {
        link::forget(conn, item.id)?;
    }
    let is_wired = matches!(nature, Nature::Wired(_));
    Ok(conn.exec_drop(
        "UPDATE items SET user_id = ?, room_id = 0, extra_data = ?, \
             wired_data = IF(?, '', wired_data) \
         WHERE id = ?",
        (
            item.owner.id,
            item.saved_state().into_owned(),
            is_wired,
            item.id.get(),
        ),
    )?)
}

/// Has somebody rent a copy of theirs for longer, or have it for good, and pay for it. Nothing comes of it when
/// it has run out or they cannot pay.
pub(crate) fn extend_rent(
    conn: &mut Conn,
    extension: &Extension,
) -> Result<Option<Extended>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let before: Option<i64> = work.exec_first(
        "SELECT expires FROM items WHERE id = ? AND user_id = ? FOR UPDATE",
        (extension.item.get(), extension.user),
    )?;
    let Some(before) = before.filter(|&before| before > extension.now) else {
        work.rollback()?;
        return Ok(None);
    };
    let Verdict::Done(lines) = book_within(&mut work, &extension.bookings)? else {
        work.rollback()?;
        return Ok(None);
    };
    let until = extension.until(before);
    work.exec_drop(
        "UPDATE items SET expires = ? WHERE id = ?",
        (until.unwrap_or(-1), extension.item.get()),
    )?;
    work.commit()?;
    Ok(Some(Extended { until, lines }))
}

/// Has somebody rent a space in a room, and pay for it. Nothing comes of it when somebody rents it by now, when they rent
/// another, or when they cannot pay.
pub(crate) fn let_space(conn: &mut Conn, tenancy: &Tenancy) -> Result<Let, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let (item, lease) = (tenancy.item, tenancy.lease);
    let state: Option<String> = work.exec_first(
        "SELECT extra_data FROM items WHERE id = ? FOR UPDATE",
        (item,),
    )?;
    let other: Option<i32> = work.exec_first(
        "SELECT rent_space_id FROM users_settings \
         WHERE user_id = ? AND rent_space_endtime >= ? AND rent_space_id <> ? FOR UPDATE",
        (lease.tenant, tenancy.now, item),
    )?;
    let hindrance = if state.is_none_or(|state| Lease::read(&state).holds(tenancy.now)) {
        Some(Hindrance::Taken)
    } else {
        other.map(|_| Hindrance::HasAnother)
    };
    if let Some(hindrance) = hindrance {
        work.rollback()?;
        return Ok(Err(hindrance));
    }
    let mut line = None;
    if let Some(booking) = &tenancy.booking {
        let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(booking))? else {
            work.rollback()?;
            return Ok(Err(Hindrance::TooDear));
        };
        line = lines.first().copied();
    }
    work.exec_drop(
        "UPDATE items SET extra_data = ? WHERE id = ?",
        (lease.state(), item),
    )?;
    work.exec_drop(
        "UPDATE users_settings SET rent_space_id = ?, rent_space_endtime = ? WHERE user_id = ?",
        (item, lease.until, lease.tenant),
    )?;
    work.commit()?;
    Ok(Ok(line))
}

/// Somebody does not rent a space any more.
pub(crate) fn vacate(conn: &mut Conn, item: i32, tenant: i32) -> Result<(), StoreError> {
    conn.exec_drop(
        "UPDATE items SET extra_data = '0:0' WHERE id = ? AND extra_data LIKE ?",
        (item, format!("{tenant}:%")),
    )?;
    Ok(conn.exec_drop(
        "UPDATE users_settings SET rent_space_id = 0, rent_space_endtime = 0 \
         WHERE user_id = ? AND rent_space_id = ?",
        (tenant, item),
    )?)
}

/// Deletes a copy whose rent has run out, unless it has been rented for longer meanwhile. If it was a Link it is on no
/// network any more, and if it was a chest somebody has what was in it.
pub(crate) fn discard_run_out(
    conn: &mut Conn,
    item: i32,
    now: i64,
) -> Result<Option<(i32, Emptied)>, StoreError> {
    let last = now.saturating_add(rental::SLACK);
    let runs_until: Option<i64> =
        conn.exec_first("SELECT expires FROM items WHERE id = ?", (item,))?;
    let released = if runs_until.is_some_and(|until| until > 0 && until <= last) {
        chest::release(conn, item)?
    } else {
        None
    };
    let gone = conn.exec_iter(
        "DELETE FROM items WHERE id = ? AND expires > 0 AND expires <= ?",
        (item, last),
    )?;
    let is_gone = gone.affected_rows() > 0;
    drop(gone);
    if is_gone {
        link::forget(conn, ItemId::new(item))?;
    }
    Ok(released)
}

/// Deletes a copy.
pub(crate) fn discard(conn: &mut Conn, item: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop("DELETE FROM items WHERE id = ?", (item,))?)
}

/// Writes down what a box is set to.
pub(crate) fn wire(conn: &mut Conn, item: ItemId, setup: &str) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE items SET wired_data = ? WHERE id = ?",
        (setup, item.get()),
    )?)
}

/// How many milliseconds fireworks are going off, if it does not say.
const BURNS_FOR: u32 = 5000;

/// Whether the parameters of a piece say that it is there to be out of sight.
fn is_out_of_sight(details: &str) -> bool {
    let details = details.to_lowercase();
    let is_of_word = |sign: char| sign.is_ascii_lowercase() || sign.is_ascii_digit() || sign == '_';
    details
        .split(|sign| !is_of_word(sign))
        .any(|word| word == "is_invisible")
}

fn article(
    row: &mut Columns,
    cracks: &mut HashMap<i32, Cracks>,
    plants: &HashMap<String, (i32, i32)>,
) -> Result<Article, StoreError> {
    let id = row.get("id")?;
    let name: String = row.get("item_name")?;
    let public_name: String = row.get("public_name")?;
    let behaviour: String = row.get_or("interaction_type", String::new())?;
    let mount: String = row.get("type")?;
    let height: f64 = row.get("stack_height")?;
    let heights: String = row.get_or("multiheight", String::new())?;
    let details: String = row.get_or("customparams", String::new())?;
    let clothes: String = row.get_or("clothing_on_walk", String::new())?;
    let hands_out: String = row.get_or("vending_ids", String::new())?;
    // It never changes hands, whatever is said of it.
    let stays_put = boxes::is_one(&behaviour, &name);
    let (effect_on_men, effect_on_women) =
        (row.get("effect_id_male")?, row.get("effect_id_female")?);

    Ok(Article {
        title: public_name.clone(),
        category: Category::of(&behaviour, &name),
        is_tradable: row.flag("allow_trade")? && !stays_put,
        is_recyclable: row.flag("allow_recycle")? && !stays_put,
        is_sellable: row.flag("allow_marketplace_sell")? && !stays_put,
        is_stackable: row.flag("allow_inventory_stack")? && !stays_put,
        is_giftable: row.flag("allow_gift")? && !stays_put,
        is_storable: crate::chest::keeps(&behaviour, &name),
        is_of_a_guild: matches!(behaviour.as_str(), "guild_furni" | "guild_gate"),
        is_for_pets: is_for_pets(&Kind::behaviour(&behaviour, &public_name, &name)),
        sort: Sort::of(&mount),
        effect: effect_on_men,
        effect_on_women,
        behaviour: behaviour.clone(),
        make: Make::of(&behaviour, &name),
        definition: Arc::new(Definition {
            id,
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
            is_invisible: is_out_of_sight(&details),
            states: row.get("interaction_modes_count")?,
            kind: Kind::of(&behaviour, &public_name, &name),
            service: Service {
                hands_out: Service::hands_out(&hands_out),
                // Older databases have a 0 for none.
                clothes: Some(clothes)
                    .filter(|clothes| clothes.contains('-'))
                    .unwrap_or_default(),
                effect_on_men,
                effect_on_women,
                shuffle: Shuffle::parse(&details),
                costumes: Service::costumes(&details)
                    .filter(|_| behaviour.eq_ignore_ascii_case("effect_gate")),
                cracks: cracks.remove(&id),
                colours: if Make::of(&behaviour, &name) == Make::Coloured {
                    palette(&name)
                } else {
                    Vec::new()
                },
                attire: attire(id, &name, &details),
                grows: plants.get(&name.to_lowercase()).copied(),
                parcel: Parcel::of(&name, &details),
                times: if behaviour.eq_ignore_ascii_case("game_timer") {
                    Dial::times(&details)
                } else {
                    Vec::new()
                },
                worth: behaviour
                    .eq_ignore_ascii_case("wf_blob")
                    .then(|| Worth::read(&details)),
                burns_for: if behaviour.eq_ignore_ascii_case("fireworks") {
                    details.parse().unwrap_or(BURNS_FOR)
                } else {
                    0
                },
            },
            drawing: Drawing::default(),
            name,
            title: public_name,
        }),
        details,
    })
}

/// The group a copy belongs to. One without an owner or a room is none.
fn crest(row: &mut Columns) -> Result<Option<Arc<Crest>>, StoreError> {
    let guild = row.get_or("guild_id", 0)?;
    let badge: Option<String> = row.get("guild_badge")?;
    let colours = (
        row.get_or("guild_colour", String::new())?,
        row.get_or("guild_ground", String::new())?,
    );
    let look = badge.map(|badge| CrestLook { badge, colours });
    Ok((guild > 0).then(|| Arc::new(Crest { guild, look })))
}

fn stored(
    rows: Vec<mysql::Row>,
    pairs: Vec<(i32, i32)>,
    mut chests: HashMap<i32, StoredChest>,
    mut boards: HashMap<i32, Marks>,
) -> Result<Vec<StoredItem>, StoreError> {
    let mut leads: HashMap<i32, i32> = HashMap::new();
    for (from, to) in pairs {
        // Where one is in more than one pair, the first counts.
        leads.entry(from).or_insert(to);
    }
    rows.into_iter()
        .map(|row| {
            let mut row = Columns(row);
            let limited: String = row.get("limited_data")?;
            let expires: i64 = row.get("expires")?;
            let id = row.get("id")?;
            Ok(StoredItem {
                id,
                leads_to: leads.get(&id).copied(),
                crest: crest(&mut row)?,
                chest: chests.remove(&id),
                scores: boards.remove(&id).map(Box::new),
                article: row.get_or("item_id", 0)?,
                owner: row.get("user_id")?,
                owner_name: row.get_or("owner_name", String::new())?,
                borrower: row.get("borrower")?,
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
pub(crate) fn limited_of(text: &str) -> Option<Limited> {
    let (of, number) = text.split_once(':')?;
    let (of, number) = (of.parse().ok()?, number.parse().ok()?);
    (of > 0).then_some(Limited { number, of })
}

/// How a room is lit.
pub(crate) fn lights(conn: &mut Conn, room: i32) -> Result<Lights, StoreError> {
    let text: Option<String> =
        conn.exec_first("SELECT moodlight_data FROM rooms WHERE id = ?", (room,))?;
    Ok(Lights::read(&text.unwrap_or_default()))
}

/// Has a room be lit otherwise.
pub(crate) fn light(conn: &mut Conn, room: i32, lights: &Lights) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET moodlight_data = ? WHERE id = ?",
        (lights.to_string(), room),
    )?)
}

#[cfg(test)]
mod tests {
    use octane_game::furniture::Limited;

    use super::{heights_of, is_out_of_sight, limited_of};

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

    #[test]
    fn what_is_out_of_sight_says_so_as_a_word_of_its_own() {
        for says_so in [
            "is_invisible",
            "a=1;IS_INVISIBLE;b",
            "x-is_invisible!",
            "éis_invisible",
        ] {
            assert!(is_out_of_sight(says_so), "{says_so}");
        }
        for does_not in ["", "is_invisible2", "xis_invisible", "is_invisible_"] {
            assert!(!is_out_of_sight(does_not), "{does_not}");
        }
    }
}
