//! Collectibles in the tables whose names begin with `collectible_`, `users_collectible` and `users_collector`.

use std::collections::HashMap;

use mysql::prelude::Queryable;
use mysql::{Transaction, TxOpts};
use octane_game::room::profile::Gender;
use octane_persistence::{PooledConn, Prepared};

use super::{
    Collection, Collector, Due, Gains, Handover, LevelReward, Lot, Outfit, Product, Relic,
    StampOffer, Token, Way, WornOutfit, draw, gender, is_code, kind, numbers, parts_in,
};
use crate::pet::Fauna;
use crate::prize::luck;
use crate::purse::{Booked, Booking, Verdict, table::book_within};
use crate::shop::till::grant_within;
use crate::shop::{Effect, Good};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// The longest look that is kept of what somebody looked like before.
const LONGEST_LOOK: usize = 255;

/// Every product there is.
pub(crate) fn products<C: Queryable>(conn: &mut Prepared<C>) -> Result<Vec<Product>, StoreError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT product_code, product_type, item_type_id, score, rarity, pet_figure, figure_set_ids, \
             collection_id, emerald_price, shop_enabled, mint_limit, minted_count \
         FROM collectible_products ORDER BY sort_order, product_code",
        (),
    )?;
    let mut products = Vec::new();
    for row in rows {
        products.push(product(&mut Columns(row))?);
    }
    fill_in_parts(conn, &mut products)?;
    Ok(products)
}

fn product(row: &mut Columns) -> Result<Product, StoreError> {
    let parts: String = row.get("figure_set_ids")?;
    Ok(Product {
        code: row.get("product_code")?,
        kind: row.get("product_type")?,
        thing: row.get("item_type_id")?,
        score: row.get("score")?,
        rarity: row.get("rarity")?,
        pet: row.get("pet_figure")?,
        parts: numbers(&parts),
        collection: row.get("collection_id")?,
        price: row.get("emerald_price")?,
        is_sold: row.flag("shop_enabled")?,
        limit: row.get("mint_limit")?,
        minted: row.get("minted_count")?,
    })
}

/// Clothing that does not say which parts of a figure it is has those of its furniture.
fn fill_in_parts<C: Queryable>(
    conn: &mut Prepared<C>,
    products: &mut [Product],
) -> Result<(), StoreError> {
    let mut bare: Vec<(&mut Product, i32)> = products
        .iter_mut()
        .filter(|product| product.kind == kind::CLOTHING && product.parts.is_empty())
        .filter_map(|product| {
            let article = product.thing.trim().parse().ok()?;
            Some((product, article))
        })
        .collect();
    if bare.is_empty() {
        return Ok(());
    }
    let articles: Vec<String> = bare
        .iter()
        .map(|(_, article)| article.to_string())
        .collect();
    let furniture: Vec<(i32, Option<String>)> = conn.exec(
        format!(
            "SELECT id, customparams FROM items_base WHERE id IN ({})",
            articles.join(",")
        ),
        (),
    )?;
    let furniture: HashMap<i32, String> = furniture
        .into_iter()
        .filter_map(|(id, details)| Some((id, details?)))
        .collect();
    for (product, article) in &mut bare {
        if let Some(details) = furniture.get(article) {
            product.parts = parts_in(details);
        }
    }
    Ok(())
}

/// Everything there is to know to see what somebody has.
pub(crate) fn collector<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
) -> Result<Collector, StoreError> {
    let had: Vec<(String, i32)> = conn.exec(
        "SELECT claim_key, claimed_amount FROM users_collectible_claims WHERE user_id = ?",
        (user,),
    )?;
    let spent: Vec<(String, i64)> = conn.exec(
        "SELECT a.claim_key, a.asset_id FROM collectible_claim_assets a \
         JOIN users_collectibles t ON t.asset_id = a.asset_id WHERE t.user_id = ? AND a.user_id <> ?",
        (user, user),
    )?;
    let stats: Option<(i32, i32)> = conn.exec_first(
        "SELECT mint_tokens, highest_score FROM users_collector_stats WHERE user_id = ?",
        (user,),
    )?;
    let (stamps, highest) = stats.unwrap_or_default();
    Ok(Collector {
        products: products(conn)?,
        collections: collections(conn)?,
        rewards: rewards(conn)?,
        tokens: tokens(conn, user)?,
        had: had.into_iter().collect(),
        spent: spent.into_iter().collect(),
        stamps,
        highest,
    })
}

fn tokens<C: Queryable>(conn: &mut Prepared<C>, user: i32) -> Result<Vec<Token>, StoreError> {
    let rows: Vec<(i64, String, i32)> = conn.exec(
        "SELECT asset_id, product_code, serial FROM users_collectibles WHERE user_id = ? ORDER BY asset_id",
        (user,),
    )?;
    let token = |(id, product, serial)| Token {
        id,
        product,
        serial,
    };
    Ok(rows.into_iter().map(token).collect())
}

fn collections<C: Queryable>(conn: &mut Prepared<C>) -> Result<Vec<Collection>, StoreError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT collection_id, name, completion_xp, reward_product_code, bonus_product_code, bonus_start, \
             bonus_end FROM collectible_collections WHERE enabled = 1 ORDER BY sort_order, collection_id",
        (),
    )?;
    rows.into_iter()
        .map(|row| {
            let mut row = Columns(row);
            Ok(Collection {
                id: row.get("collection_id")?,
                name: row.get("name")?,
                score: row.get("completion_xp")?,
                reward: row.get("reward_product_code")?,
                bonus: row.get("bonus_product_code")?,
                bonus_time: (row.get("bonus_start")?, row.get("bonus_end")?),
            })
        })
        .collect()
}

fn rewards<C: Queryable>(conn: &mut Prepared<C>) -> Result<Vec<LevelReward>, StoreError> {
    let rows: Vec<(i32, i32, String, i32, i64, i64)> = conn.exec(
        "SELECT id, min_level, product_code, claim_limit, valid_from, valid_to \
         FROM collectible_level_rewards WHERE enabled = 1 ORDER BY min_level, id",
        (),
    )?;
    let reward =
        |(id, level, product, times, from, to): (i32, i32, String, i32, i64, i64)| LevelReward {
            id,
            level,
            product,
            times: times.max(1),
            time: (from, to),
        };
    Ok(rows.into_iter().map(reward).collect())
}

/// Somebody has this score now. Says which is the highest they ever had.
pub(crate) fn raise(conn: &mut Conn, user: i32, score: i32) -> Result<i32, StoreError> {
    ensure_stats(conn, user)?;
    conn.exec_drop(
        "UPDATE users_collector_stats SET highest_score = GREATEST(highest_score, ?) WHERE user_id = ?",
        (score, user),
    )?;
    let highest: Option<i32> = conn.exec_first(
        "SELECT highest_score FROM users_collector_stats WHERE user_id = ?",
        (user,),
    )?;
    Ok(highest.unwrap_or(score).max(score))
}

fn ensure_stats<C: Queryable>(conn: &mut Prepared<C>, user: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT IGNORE INTO users_collector_stats (user_id, highest_score, mint_tokens) VALUES (?, 0, 0)",
        (user,),
    )?)
}

/// Adds stamps to what somebody has, or, below zero, takes them. Whether they had as many.
fn add_stamps(work: &mut Work<'_>, user: i32, by: i32) -> Result<bool, StoreError> {
    ensure_stats(work, user)?;
    let changed = work.exec_iter(
        "UPDATE users_collector_stats SET mint_tokens = mint_tokens + ? \
         WHERE user_id = ? AND mint_tokens + ? >= 0",
        (by, user, by),
    )?;
    Ok(by == 0 || changed.affected_rows() == 1)
}

/// Makes the next of a product for somebody. `None` when there is no such product, or there can be no more of it.
fn mint(
    work: &mut Work<'_>,
    user: i32,
    product: &str,
    (source, now): (&str, i64),
) -> Result<Option<Token>, StoreError> {
    if !is_code(product) {
        return Ok(None);
    }
    let found: Option<(String, i32, i32)> = work.exec_first(
        "SELECT product_code, mint_limit, minted_count FROM collectible_products \
         WHERE product_code = ? FOR UPDATE",
        (product,),
    )?;
    let Some((product, limit, minted)) = found else {
        return Ok(None);
    };
    if limit >= 0 && minted >= limit {
        return Ok(None);
    }
    let serial = minted.saturating_add(1);
    work.exec_drop(
        "UPDATE collectible_products SET minted_count = ? WHERE product_code = ?",
        (serial, &product),
    )?;
    let id = work
        .exec_iter(
            "INSERT INTO users_collectibles (user_id, product_code, serial, source, created_at) \
             VALUES (?, ?, ?, ?, ?)",
            (user, &product, serial, source, now),
        )?
        .last_insert_id();
    Ok(Some(Token {
        id: i64::try_from(id.unwrap_or_default()).unwrap_or_default(),
        product,
        serial,
    }))
}

/// Gives somebody what is due to them, as often as there is any left of it. What it was for is not good for the same
/// again for anybody else. `None` when they have had it meanwhile.
fn settle(
    work: &mut Work<'_>,
    user: i32,
    due: &Due,
    (source, now): (&str, i64),
) -> Result<Option<Vec<Token>>, StoreError> {
    let (limit, times) = due.times;
    let mut tokens = Vec::new();
    for _ in 0..times {
        let Some(token) = mint(work, user, &due.product, (source, now))? else {
            break;
        };
        // Whoever asks for the same at once waits here, and finds that it has been had.
        let counted = work.exec_iter(
            "INSERT INTO users_collectible_claims (user_id, claim_key, claimed_amount, claimed_at) \
             VALUES (?, ?, 1, ?) ON DUPLICATE KEY UPDATE \
                 claimed_at = IF(claimed_amount < ?, VALUES(claimed_at), claimed_at), \
                 claimed_amount = IF(claimed_amount < ?, claimed_amount + 1, claimed_amount)",
            (user, &due.key, now, limit, limit),
        )?;
        if counted.affected_rows() == 0 {
            return Ok(None);
        }
        drop(counted);
        tokens.push(token);
    }
    if !tokens.is_empty() {
        work.exec_batch(
            "INSERT IGNORE INTO collectible_claim_assets (claim_key, asset_id, user_id, claimed_at) \
             VALUES (?, ?, ?, ?)",
            due.tokens.iter().map(|token| (&due.key, token, user, now)),
        )?;
    }
    Ok(Some(tokens))
}

/// Takes something from somebody, which has to be in this room, or in none.
fn use_up(work: &mut Work<'_>, user: i32, item: i32, is_in_room: bool) -> Result<bool, StoreError> {
    let gone = work.exec_iter(
        "DELETE FROM items WHERE id = ? AND user_id = ? AND (room_id > 0) = ? \
         AND NOT EXISTS (SELECT 1 FROM builders_club_items b WHERE b.item_id = items.id)",
        (item, user, is_in_room),
    )?;
    Ok(gone.affected_rows() == 1)
}

/// Pays for something, if it costs anything. What the books say of it, or `None` when they do not have it.
fn pay(work: &mut Work<'_>, booking: Option<&Booking>) -> Result<Option<Vec<Booked>>, StoreError> {
    let Some(booking) = booking else {
        return Ok(Some(Vec::new()));
    };
    Ok(match book_within(work, std::slice::from_ref(booking))? {
        Verdict::Done(lines) => Some(lines),
        Verdict::Refused(_) => None,
    })
}

/// Somebody comes by collectibles, and, if this is so, by what they stand for as well. `None` when they do not, and
/// then nothing has changed.
pub(crate) fn acquire(
    conn: &mut Conn,
    user: i32,
    way: &Way,
    delivers: bool,
    now: i64,
) -> Result<Option<Gains>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut gains = Gains::default();
    gains.tokens = come_by(&mut work, user, way, now, &mut gains)?;
    if gains.tokens.is_empty() {
        work.rollback()?;
        return Ok(None);
    }
    if delivers {
        for token in &gains.tokens {
            deliver(&mut work, user, token, (&mut gains.receipt, now))?;
        }
    }
    work.commit()?;
    Ok(Some(gains))
}

fn come_by(
    work: &mut Work<'_>,
    user: i32,
    way: &Way,
    now: i64,
    gains: &mut Gains,
) -> Result<Vec<Token>, StoreError> {
    let one = |token: Option<Token>| token.into_iter().collect();
    Ok(match way {
        Way::Given(product) => one(mint(work, user, product, ("staff", now))?),
        Way::Sent(product) => one(mint(work, user, product, ("rcon", now))?),
        Way::Bought(product, booking) => {
            let Some(paid) = pay(work, Some(booking))? else {
                return Ok(Vec::new());
            };
            let line = |line| (booking.currency, booking.amount, line);
            gains.receipt.paid.extend(paid.into_iter().map(line));
            one(mint(work, user, product, ("shop", now))?)
        }
        Way::Set(set, is_bonus) => {
            let source = if *is_bonus { "bonus" } else { "reward" };
            let due = collector(work, user)?.due_for_set(set, *is_bonus, now);
            match due {
                Some(due) => settle(work, user, &due, (source, now))?.unwrap_or_default(),
                None => Vec::new(),
            }
        }
        Way::Levels(step) => {
            let mut tokens = Vec::new();
            for due in collector(work, user)?.due_for_levels(*step, now) {
                let Some(given) = settle(work, user, &due, ("level", now))? else {
                    return Ok(Vec::new());
                };
                tokens.extend(given);
            }
            tokens
        }
        Way::Relic(item, article) => {
            let relic = relics(work)?
                .into_iter()
                .find(|relic| relic.article == *article);
            let Some(relic) = relic.filter(|relic| relic.is_open(now)) else {
                return Ok(Vec::new());
            };
            let is_paid = relic.price == 0 || add_stamps(work, user, relic.price.saturating_neg())?;
            if !is_paid || !use_up(work, user, *item, false)? {
                return Ok(Vec::new());
            }
            one(mint(work, user, &relic.product, ("mint", now))?)
        }
        Way::Box(item, article) => {
            if !use_up(work, user, *item, true)? {
                return Ok(Vec::new());
            }
            one(draw_from(work, user, *article, now)?)
        }
    })
}

/// Makes one of what may be in a box, and another when there is no more of what is drawn.
fn draw_from(
    work: &mut Work<'_>,
    user: i32,
    article: i32,
    now: i64,
) -> Result<Option<Token>, StoreError> {
    let mut lots: Vec<Lot> = work.exec(
        "SELECT product_code, weight FROM collectible_reward_boxes WHERE item_id = ? ORDER BY product_code",
        (article,),
    )?;
    let mut below = luck();
    while let Some(lot) = draw(&lots, &mut below).cloned() {
        if let Some(token) = mint(work, user, &lot.0, ("box", now))? {
            return Ok(Some(token));
        }
        lots.retain(|other| *other != lot);
    }
    Ok(None)
}

/// Gives somebody what a token stands for, if that is anything the hotel has.
fn deliver(
    work: &mut Work<'_>,
    user: i32,
    token: &Token,
    receipt: (&mut crate::shop::Receipt, i64),
) -> Result<(), StoreError> {
    let what: Option<(i32, String)> = work.exec_first(
        "SELECT product_type, item_type_id FROM collectible_products WHERE product_code = ?",
        (&token.product,),
    )?;
    let Some((kind, thing)) = what else {
        return Ok(());
    };
    let number: Option<i32> = thing.parse().ok();
    let good = match (kind, number) {
        (kind::BADGE, _) if !thing.is_empty() => Good::Badge(thing),
        (kind::EFFECT, Some(number)) => {
            let lasts: Option<i32> = work.exec_first(
                "SELECT duration FROM users_effects WHERE user_id = ? AND effect = ?",
                (user, number),
            )?;
            if lasts.is_some_and(|lasts| lasts <= 0) {
                return Ok(());
            }
            Good::Effect(Effect { number, lasts: 0 })
        }
        (kind::WALL | kind::FLOOR | kind::CLOTHING, Some(article)) => {
            let known: Option<i32> =
                work.exec_first("SELECT id FROM items_base WHERE id = ?", (article,))?;
            if known.is_none() {
                return Ok(());
            }
            Good::piece(article, String::new())
        }
        (kind::EFFECT | kind::WALL | kind::FLOOR | kind::CLOTHING, None) => {
            tracing::warn!(product = token.product, thing, "a collectible is no number");
            return Ok(());
        }
        // Bubbles and pets are only for having.
        _ => return Ok(()),
    };
    grant_within(work, user, &[good], &Fauna::default(), receipt)?;
    Ok(())
}

/// Which furniture can be made into collectibles.
pub(crate) fn relics<C: Queryable>(conn: &mut Prepared<C>) -> Result<Vec<Relic>, StoreError> {
    let rows: Vec<(i32, String, i32, i64, i64)> = conn.exec(
        "SELECT item_id, product_code, price, start_time, end_time \
         FROM collectible_mintables WHERE enabled = 1 ORDER BY item_id",
        (),
    )?;
    let relic = |(article, product, price, from, to): (i32, String, i32, i64, i64)| Relic {
        article,
        product,
        price: price.max(0),
        time: (from, to),
    };
    Ok(rows.into_iter().map(relic).collect())
}

/// Which stamps can be bought.
pub(crate) fn stamp_offers(conn: &mut Conn) -> Result<Vec<StampOffer>, StoreError> {
    let rows: Vec<(i32, String, i32, i32)> = conn.exec(
        "SELECT offer_id, product_code, silver_price, amount \
         FROM collectible_mint_token_offers WHERE enabled = 1 ORDER BY offer_id",
        (),
    )?;
    let offer = |(id, product, price, amount): (i32, String, i32, i32)| StampOffer {
        id,
        product,
        price: price.max(0),
        amount: amount.max(0),
    };
    Ok(rows.into_iter().map(offer).collect())
}

/// Somebody buys stamps. `None` when they do not have what they cost. Otherwise what the books say, and how many they have.
pub(crate) fn buy_stamps(
    conn: &mut Conn,
    user: i32,
    amount: i32,
    booking: Option<&Booking>,
) -> Result<Option<(Option<Booked>, i32)>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let paid = pay(&mut work, booking)?;
    let Some(paid) = paid else {
        work.rollback()?;
        return Ok(None);
    };
    if !add_stamps(&mut work, user, amount)? {
        work.rollback()?;
        return Ok(None);
    }
    let stamps: Option<i32> = work.exec_first(
        "SELECT mint_tokens FROM users_collector_stats WHERE user_id = ?",
        (user,),
    )?;
    work.commit()?;
    Ok(Some((paid.into_iter().next(), stamps.unwrap_or(0))))
}

/// Somebody passes everything on to somebody else. `None` when they do not have what that costs.
pub(crate) fn pass_on(
    conn: &mut Conn,
    (from, to): (i32, i32),
    booking: Option<&Booking>,
) -> Result<Option<Handover>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let Some(paid) = pay(&mut work, booking)? else {
        work.rollback()?;
        return Ok(None);
    };
    let rows: Vec<(i64, String, i32)> = work.exec(
        "SELECT asset_id, product_code, serial FROM users_collectibles WHERE user_id = ? \
         ORDER BY asset_id FOR UPDATE",
        (from,),
    )?;
    work.exec_drop(
        "UPDATE users_collectibles SET user_id = ? WHERE user_id = ?",
        (to, from),
    )?;
    work.commit()?;
    let token = |(id, product, serial)| Token {
        id,
        product,
        serial,
    };
    Ok(Some(Handover {
        tokens: rows.into_iter().map(token).collect(),
        paid: paid.into_iter().next(),
    }))
}

/// Which looks somebody has, the oldest first.
pub(crate) fn outfits<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
) -> Result<Vec<Outfit>, StoreError> {
    let rows: Vec<(i64, String, String, String)> = conn.exec(
        "SELECT t.asset_id, o.figure, o.gender, o.contract_key FROM users_collectibles t \
         JOIN collectible_avatar_outfits o \
             ON o.product_code = CONVERT(t.product_code USING utf8mb4) COLLATE utf8mb4_unicode_ci \
         WHERE t.user_id = ? ORDER BY t.asset_id",
        (user,),
    )?;
    let outfit = |(token, figure, of, sort): (i64, String, String, String)| Outfit {
        token,
        figure,
        gender: gender(&of),
        sort: if sort.trim().is_empty() {
            super::AVATAR.to_owned()
        } else {
            sort
        },
    };
    Ok(rows.into_iter().map(outfit).collect())
}

/// The look somebody has put on last, if it is still theirs. They may look like something else by now.
pub(crate) fn outfit<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
) -> Result<Option<WornOutfit>, StoreError> {
    let row: Option<(i64, String, String, String)> = conn.exec_first(
        "SELECT w.asset_id, o.figure, w.fallback_figure, w.fallback_gender FROM users_collectible_outfits w \
         JOIN users_collectibles t ON t.asset_id = w.asset_id AND t.user_id = w.user_id \
         JOIN collectible_avatar_outfits o \
             ON o.product_code = CONVERT(t.product_code USING utf8mb4) COLLATE utf8mb4_unicode_ci \
         WHERE w.user_id = ?",
        (user,),
    )?;
    Ok(row.map(|(token, figure, before, of)| WornOutfit {
        token,
        figure,
        before: (before, gender(&of)),
    }))
}

/// Somebody who looks like this puts on a look of theirs. `None` when it is not theirs, or is none.
pub(crate) fn wear(
    conn: &mut Conn,
    user: i32,
    token: i64,
    (look, of): (&str, Gender),
    now: i64,
) -> Result<Option<Outfit>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut theirs = outfits(&mut work, user)?.into_iter();
    let is_it = |outfit: &Outfit| outfit.token == token && !outfit.figure.trim().is_empty();
    let Some(new) = theirs.find(is_it) else {
        work.rollback()?;
        return Ok(None);
    };
    // From one such look to the next, they go back to what they looked like before the first.
    let now_on = outfit(&mut work, user)?.filter(|worn| worn.is_worn(look));
    let (before, before_of) = now_on.map_or_else(|| (look.to_owned(), of), |worn| worn.before);
    let before: String = before.chars().take(LONGEST_LOOK).collect();
    work.exec_drop(
        "INSERT INTO users_collectible_outfits (user_id, asset_id, fallback_figure, fallback_gender, worn_at) \
         VALUES (?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE asset_id = VALUES(asset_id), \
             fallback_figure = VALUES(fallback_figure), fallback_gender = VALUES(fallback_gender), \
             worn_at = VALUES(worn_at)",
        (user, token, before, before_of.letter(), now),
    )?;
    work.exec_drop(
        "UPDATE users SET look = ?, gender = ? WHERE id = ?",
        (&new.figure, new.gender.letter(), user),
    )?;
    work.commit()?;
    Ok(Some(new))
}

/// The parts of a figure somebody may wear for the clothing they have.
pub(crate) fn parts(conn: &mut Conn, user: i32) -> Result<Vec<i32>, StoreError> {
    let tokens = tokens(conn, user)?;
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    let collector = Collector {
        products: products(conn)?,
        tokens,
        ..Collector::default()
    };
    Ok(collector.parts())
}
