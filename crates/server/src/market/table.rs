//! The marketplace, in the database.

use std::fmt::Write as _;

use mysql::{Params, Row, Transaction, TxOpts, Value};
use octane_game::furniture::Limited;
use octane_persistence::{PooledConn, Prepared};

use super::{
    CollectibleErrand, CollectibleUpshot, DEAREST, Day, Errand, HISTORY, Lot, MarketCare, Offer,
    Order, Posting, PrivateOffer, RECENT, Recall, Sale, Search, Source, State, Stats, Upshot,
    WINDOW, Ware, is_price, minutes_left, with_commission,
};
use crate::furniture;
use crate::promise::table::hand_on;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Currency, Name, Verdict};
use crate::store::{Columns, StoreError, escaped};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// How many different things somebody is shown at most.
const MOST_SHOWN: i32 = 250;
/// How many private offers.
const MOST_PRIVATE: i32 = 100;

const A_DAY: i64 = 86_400;

/// What is up for sale belongs to nobody, whom the database knows by this number.
const NOBODY: i32 = -1;

/// Which poster a copy is. It is nothing for all other furniture.
fn poster(base: &str, item: &str) -> String {
    format!("(CASE WHEN {base}.item_name = 'poster' THEN {item}.extra_data ELSE '' END)")
}

/// What the buyer pays for an offer.
const FOR_BUYER: &str =
    "(CASE WHEN l.nft = 1 THEN l.price ELSE CEIL(l.price + (l.price / 100)) END)";

fn ware(row: &mut Columns) -> Result<Ware, StoreError> {
    let mount: String = row.get("type")?;
    let limited: String = row.get("ltd_data")?;
    Ok(Ware {
        sprite: row.get("sprite_id")?,
        is_on_wall: mount.eq_ignore_ascii_case("i"),
        name: row.get("item_name")?,
        limited: edition(&limited),
        poster: row.get_or("poster", String::new())?,
        is_collectible: row.flag("nft")?,
    })
}

/// `50:3` is the third of fifty, and what has no number is a copy like any other.
fn edition(text: &str) -> Option<Limited> {
    let (of, number) = text.split_once(':')?;
    let (of, number) = (of.parse().ok()?, number.parse().ok()?);
    (number != 0).then_some(Limited { number, of })
}

/// What somebody has put up for sale and has not been paid for. What they have sold is among it even if whoever bought
/// it has used it up since, for they are owed for it all the same.
pub(crate) fn offers_of(conn: &mut Conn, user: i32) -> Result<Vec<Offer>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!(
            "SELECT b.type, b.sprite_id, b.item_name, i.limited_data AS ltd_data, {} AS poster, m.id, \
             m.price, m.timestamp, m.sold_timestamp, m.state, m.nft, b.id IS NOT NULL AS is_there \
             FROM marketplace_items m \
             LEFT JOIN items i ON m.item_id = i.id LEFT JOIN items_base b ON i.item_id = b.id \
             WHERE m.user_id = ? AND m.seller_claimed = 0 \
                 AND (b.id IS NOT NULL OR (m.state = 2 AND m.nft = 0))",
            poster("b", "i")
        ),
        (user,),
    )?;
    let offers = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Offer {
            id: row.get("id")?,
            ware: if row.flag("is_there")? {
                ware(&mut row)?
            } else {
                Ware::gone()
            },
            price: row.get("price")?,
            state: State::of(row.get("state")?),
            posted: row.get("timestamp")?,
            sold: row.get("sold_timestamp")?,
        })
    });
    offers.collect()
}

/// Everything that is for sale and is looked for: a line for each sort of furniture, by the cheapest of it. Each poster
/// is a sort of its own, and so is each copy of a limited edition unless they are shown as one.
pub(crate) fn search(
    conn: &mut Conn,
    search: &Search,
    care: &MarketCare,
    now: i64,
) -> Result<Vec<Lot>, StoreError> {
    let (sql, with) = search_for(search, care, now);
    let rows: Vec<Row> = conn.exec(sql, with)?;
    let listings = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Lot {
            offer: row.get("id")?,
            ware: ware(&mut row)?,
            price: row.get("price")?,
            average: row.get("average")?,
            count: row.get("number")?,
        })
    });
    listings.collect()
}

fn search_for(search: &Search, care: &MarketCare, now: i64) -> (String, Vec<Value>) {
    let mut with: Vec<Value> = vec![
        now.saturating_sub(WINDOW).into(),
        now.saturating_sub(care.collectibles.window()).into(),
        1.into(),
        DEAREST.into(),
    ];
    let has_furniture = search.source != Source::Collectibles;
    let has_collectibles = care.has_collectibles() && search.source != Source::Furniture;
    let mut only = String::new();
    only.push_str(match (has_furniture, has_collectibles) {
        (false, false) => " AND 0 = 1",
        (false, true) => " AND l.nft = 1",
        (true, false) => " AND l.nft = 0",
        (true, true) => "",
    });
    let mut bound = |sign: &str, price: i32| {
        // What is written into a string is always taken.
        let _ = write!(only, " AND {FOR_BUYER} {sign} ?");
        with.push(price.into());
    };
    if search.least > 0 {
        bound(">=", search.least);
    }
    if search.most > 0 && search.most > search.least {
        bound("<=", search.most);
    }
    let apart = if search.combines {
        ""
    } else {
        ", li.limited_data"
    };
    let (join, filter) = if search.text.is_empty() {
        ("", "")
    } else {
        let pattern = format!("%{}%", escaped(&search.text));
        with.extend([pattern.clone().into(), pattern.into()]);
        (
            "LEFT JOIN (SELECT (ci.item_ids + 0) AS base, MAX(ci.catalog_name LIKE ?) AS name_match \
             FROM catalog_items ci GROUP BY (ci.item_ids + 0)) cat ON cat.base = g.base ",
            "WHERE (bi.public_name LIKE ? OR cat.name_match = 1) ",
        )
    };
    let order = match search.order {
        Order::Dearest => "g.price DESC",
        Order::Cheapest => "g.price ASC",
        Order::MostSold => "sold_today DESC",
        Order::LeastSold => "sold_today ASC",
        Order::MostOffered => "g.number DESC",
        Order::FewestOffered => "g.number ASC",
    };
    let sql = format!(
        "SELECT m.id, m.nft, bi.type, bi.sprite_id, bi.item_name, mi.limited_data AS ltd_data, g.poster, \
             CAST(COALESCE(s.average, 0) AS SIGNED) AS average, g.price, g.number, \
             COALESCE(s.today, 0) AS sold_today \
         FROM (SELECT li.item_id AS base, l.nft AS nft, {poster} AS poster, MIN(l.price) AS price, \
                 COUNT(*) AS number, \
                 CAST(SUBSTRING_INDEX(GROUP_CONCAT(l.id ORDER BY l.price ASC, l.id ASC SEPARATOR ','), ',', 1) \
                     AS UNSIGNED) AS cheapest \
             FROM marketplace_items l INNER JOIN items li ON li.id = l.item_id \
             INNER JOIN items_base lb ON lb.id = li.item_id \
             WHERE l.state = 1 AND l.recipient_id = 0 \
             AND ((l.nft = 0 AND l.timestamp > ?) OR (l.nft = 1 AND l.timestamp > ?)) \
             AND l.price BETWEEN ? AND ?{only} \
             GROUP BY li.item_id, l.nft, poster{apart}) g \
         INNER JOIN items_base bi ON bi.id = g.base {join}\
         INNER JOIN marketplace_items m ON m.id = g.cheapest INNER JOIN items mi ON mi.id = m.item_id \
         LEFT JOIN (SELECT si.item_id AS base, sl.nft AS nft, {sold_poster} AS poster, \
                 FLOOR(AVG(sl.price)) AS average, \
                 SUM(sl.sold_timestamp >= UNIX_TIMESTAMP(CURDATE())) AS today \
             FROM marketplace_items sl INNER JOIN items si ON si.id = sl.item_id \
             INNER JOIN items_base sb ON sb.id = si.item_id \
             WHERE sl.state = 2 AND sl.recipient_id = 0 \
             AND sl.sold_timestamp >= UNIX_TIMESTAMP(CURDATE() - INTERVAL {RECENT} DAY) \
             AND sl.sold_timestamp < UNIX_TIMESTAMP(CURDATE() + INTERVAL 1 DAY) \
             GROUP BY si.item_id, sl.nft, poster) s \
             ON s.base = g.base AND s.nft = g.nft AND s.poster = g.poster \
         {filter}ORDER BY {order}, g.base ASC, m.id ASC LIMIT {MOST_SHOWN}",
        poster = poster("lb", "li"),
        sold_poster = poster("sb", "si"),
    );
    (sql, with)
}

/// Offers with what they are of.
const JOINED: &str = "FROM marketplace_items m INNER JOIN items i ON i.id = m.item_id \
     INNER JOIN items_base b ON b.id = i.item_id";

/// How furniture that looks like this sells, and if it is a poster, how this one does.
pub(crate) fn stats(
    conn: &mut Conn,
    sprite: i32,
    poster: &str,
    now: i64,
) -> Result<Stats, StoreError> {
    let which =
        "m.nft = 0 AND m.recipient_id = 0 AND b.sprite_id = ? AND (? = '' OR i.extra_data = ?)";
    let average: Option<Option<i32>> = conn.exec_first(
        format!(
            "SELECT CAST(FLOOR(AVG(m.price)) AS SIGNED) {JOINED} WHERE m.state = 2 \
             AND m.sold_timestamp >= UNIX_TIMESTAMP(CURDATE() - INTERVAL {RECENT} DAY) AND {which}"
        ),
        (sprite, poster, poster),
    )?;
    let open: Option<(i32, Option<i32>)> = conn.exec_first(
        format!(
            "SELECT COUNT(*), MIN(m.price) {JOINED} WHERE m.state = 1 AND m.timestamp >= ? AND {which}"
        ),
        (now.saturating_sub(WINDOW), sprite, poster, poster),
    )?;
    let days: Vec<(i32, i32, i32)> = conn.exec(
        format!(
            "SELECT DATEDIFF(NOW(), DATE(FROM_UNIXTIME(m.sold_timestamp))) AS day, \
                 CAST(FLOOR(AVG(m.price)) AS SIGNED), COUNT(*) {JOINED} WHERE m.state = 2 \
             AND m.sold_timestamp >= UNIX_TIMESTAMP(CURDATE() - INTERVAL {HISTORY} DAY) AND {which} \
             GROUP BY day ORDER BY day DESC"
        ),
        (sprite, poster, poster),
    )?;
    Ok(summed_up(average.flatten(), open, days))
}

/// How a collectible sells, which can be bought for so many seconds.
pub(crate) fn collectible_stats(
    conn: &mut Conn,
    name: &str,
    window: i64,
    now: i64,
) -> Result<Stats, StoreError> {
    let since = |days: i32| now.saturating_sub(A_DAY.saturating_mul(days.into()));
    let sold = "m.nft = 1 AND m.state = 2 AND m.sold_timestamp >= ? AND b.item_name = ?";
    let average: Option<Option<i32>> = conn.exec_first(
        format!("SELECT CAST(FLOOR(AVG(m.price)) AS SIGNED) {JOINED} WHERE {sold}"),
        (since(RECENT), name),
    )?;
    let open: Option<(i32, Option<i32>)> = conn.exec_first(
        format!(
            "SELECT COUNT(*), MIN(m.price) {JOINED} \
             WHERE m.nft = 1 AND m.state = 1 AND m.timestamp > ? AND b.item_name = ?"
        ),
        (now.saturating_sub(window), name),
    )?;
    let days: Vec<(i32, i32, i32)> = conn.exec(
        format!(
            "SELECT DATEDIFF(CURDATE(), DATE(FROM_UNIXTIME(m.sold_timestamp))) AS day, \
                 CAST(FLOOR(AVG(m.price)) AS SIGNED), COUNT(*) {JOINED} WHERE {sold} \
             GROUP BY day ORDER BY day DESC"
        ),
        (since(HISTORY), name),
    )?;
    Ok(summed_up(average.flatten(), open, days))
}

fn summed_up(
    average: Option<i32>,
    open: Option<(i32, Option<i32>)>,
    days: Vec<(i32, i32, i32)>,
) -> Stats {
    let (count, lowest) = open.unwrap_or_default();
    let day = |(ago, average, sold)| Day { ago, average, sold };
    Stats {
        average: average.unwrap_or_default(),
        count,
        lowest: lowest.unwrap_or_default(),
        days: days.into_iter().map(day).collect(),
    }
}

/// Somebody buys something: it is theirs, the seller has it as sold, and the buyer has paid, or nothing of it.
pub(crate) fn buy(conn: &mut Conn, errand: &Errand) -> Result<Upshot, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let row: Option<Row> = work.exec_first(
        "SELECT m.item_id, m.user_id, m.price, m.state, m.timestamp, m.nft, m.recipient_id, i.item_id AS base \
         FROM marketplace_items m INNER JOIN items i ON i.id = m.item_id WHERE m.id = ? LIMIT 1",
        (errand.offer,),
    )?;
    let Some(row) = row else {
        return Ok(Upshot::SoldOut);
    };
    let mut row = Columns(row);
    let (item, seller): (i32, i32) = (row.get("item_id")?, row.get("user_id")?);
    let (asked, base): (i32, i32) = (row.get("price")?, row.get("base")?);
    let (state, posted): (i32, i64) = (row.get("state")?, row.get("timestamp")?);
    let recipient: i32 = row.get("recipient_id")?;
    let is_for_them = is_price(asked)
        && State::of(state) == State::Open
        && posted >= errand.now.saturating_sub(WINDOW)
        && seller != errand.buyer
        && !row.flag("nft")?
        && (recipient <= 0 || recipient == errand.buyer);
    if !is_for_them {
        return instead(&mut work, errand, base);
    }
    let price = with_commission(asked);
    if price > errand.has {
        return Ok(Upshot::TooDear(price));
    }
    let is_theirs = sell(&mut work, errand.offer, errand.now, false)?
        && hand_over(&mut work, item, errand.buyer)?;
    if !is_theirs {
        work.rollback()?;
        return instead(conn, errand, base);
    }
    let booking = Booking {
        name: Name::Only(format!("marketplace:offer:{}:buyer", errand.offer)),
        what: "marketplace_purchase",
        item: Some(item),
        note: format!("offerId={}", errand.offer),
        ..Booking::grant(
            errand.buyer,
            errand.currency,
            price.saturating_neg(),
            "catalog.marketplace.buy",
        )
    };
    let paid = book_within(&mut work, &[booking])?.first();
    let bought = furniture::table::one(&mut work, item)?;
    let (Some(paid), Some(bought)) = (paid, bought) else {
        work.rollback()?;
        return instead(conn, errand, base);
    };
    work.commit()?;
    Ok(Upshot::Sold(Box::new(Sale {
        offer: errand.offer,
        seller,
        item: bought,
        price,
        paid,
        earned: None,
    })))
}

/// Changes something, and says how many lines that has changed.
fn changed(work: &mut Work<'_>, sql: &str, with: impl Into<Params>) -> Result<u64, StoreError> {
    Ok(work.exec_iter(sql, with)?.affected_rows())
}

/// Notes that an offer is sold. Says whether it still could be.
fn sell(
    work: &mut Work<'_>,
    offer: i32,
    at: i64,
    is_collectible: bool,
) -> Result<bool, StoreError> {
    let sql = if is_collectible {
        "UPDATE marketplace_items SET state = 2, sold_timestamp = ?, seller_claimed = 1 \
         WHERE id = ? AND state = 1 AND nft = 1"
    } else {
        "UPDATE marketplace_items SET state = 2, sold_timestamp = ? WHERE id = ? AND state = 1"
    };
    Ok(changed(work, sql, (at, offer))? == 1)
}

/// Gives somebody something that was up for sale. Says whether it was.
fn hand_over(work: &mut Work<'_>, item: i32, to: i32) -> Result<bool, StoreError> {
    let moved = changed(
        work,
        "UPDATE items SET user_id = ? WHERE id = ? AND user_id = ?",
        (to, item, NOBODY),
    )?;
    Ok(moved == 1)
}

/// The cheapest other offer of the same, for somebody who cannot have the one they wanted.
fn instead<C: mysql::prelude::Queryable>(
    conn: &mut Prepared<C>,
    errand: &Errand,
    base: i32,
) -> Result<Upshot, StoreError> {
    let other: Option<(i32, i32)> = conn.exec_first(
        format!(
            "SELECT m.id, m.price {JOINED} \
             WHERE m.state = 1 AND m.nft = 0 AND m.recipient_id = 0 AND m.timestamp >= ? AND m.id <> ? \
             AND m.user_id <> ? AND b.sprite_id = (SELECT sprite_id FROM items_base WHERE id = ? LIMIT 1) \
             AND (b.item_name <> 'poster' OR i.extra_data = (SELECT wanted.extra_data FROM items wanted \
                 INNER JOIN marketplace_items requested ON requested.item_id = wanted.id \
                 WHERE requested.id = ? LIMIT 1)) \
             ORDER BY m.price ASC LIMIT 1"
        ),
        (
            errand.now.saturating_sub(WINDOW),
            errand.offer,
            errand.buyer,
            base,
            errand.offer,
        ),
    )?;
    Ok(
        other.map_or(Upshot::SoldOut, |(offer, price)| Upshot::Instead {
            offer,
            price: with_commission(price),
        }),
    )
}

/// Somebody buys the cheapest collectible of a sort: it is theirs, they have paid and the seller has been, or nothing of it.
pub(crate) fn buy_collectible(
    conn: &mut Conn,
    errand: &CollectibleErrand,
) -> Result<CollectibleUpshot, StoreError> {
    let since = errand.now.saturating_sub(errand.care.window());
    let open = "m.nft = 1 AND m.state = 1 AND m.timestamp > ? AND b.item_name = ?";
    let mut work = conn.transaction(TxOpts::default())?;
    let cheapest: Option<(i32, i32, i32, i32)> = work.exec_first(
        format!(
            "SELECT m.id, m.item_id, m.user_id, m.price {JOINED} WHERE {open} AND m.user_id <> ? \
             ORDER BY m.price ASC, m.id ASC LIMIT 1"
        ),
        (since, &errand.name, errand.buyer),
    )?;
    let Some((offer, item, seller, price)) = cheapest else {
        let own: Option<i32> = work.exec_first(
            format!("SELECT m.id {JOINED} WHERE {open} AND m.user_id = ? LIMIT 1"),
            (since, &errand.name, errand.buyer),
        )?;
        return Ok(own.map_or(CollectibleUpshot::SoldOut, |_| CollectibleUpshot::Own));
    };
    if !errand.care.is_price(price) {
        return Ok(CollectibleUpshot::Failed);
    }
    if price > errand.price {
        return Ok(CollectibleUpshot::Dearer(offer, price));
    }
    if errand.has < price {
        return Ok(CollectibleUpshot::TooPoor(offer, price));
    }
    let is_theirs = seller > 0
        && sell(&mut work, offer, errand.now, true)?
        && hand_over(&mut work, item, errand.buyer)?;
    let earned = errand.care.payout(price);
    let lines = if is_theirs {
        let bookings = sides(errand, (offer, item, seller), (price, earned));
        match book_within(&mut work, &bookings)? {
            Verdict::Done(lines) => lines,
            Verdict::Refused(_) => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let bought = furniture::table::one(&mut work, item)?;
    let (Some(&paid), Some(bought)) = (lines.first(), bought) else {
        work.rollback()?;
        return Ok(CollectibleUpshot::Failed);
    };
    work.commit()?;
    Ok(CollectibleUpshot::Sold(Box::new(Sale {
        offer,
        seller,
        item: bought,
        price,
        paid,
        earned: lines.get(1).map(|&line| (earned, line)),
    })))
}

/// What the buyer of a collectible pays, and what its seller gets of that.
fn sides(
    errand: &CollectibleErrand,
    (offer, item, seller): (i32, i32, i32),
    (price, earned): (i32, i32),
) -> Vec<Booking> {
    let side = |user, amount, end, what, reason, note| Booking {
        name: Name::Only(format!("marketplace:nft:{offer}:{end}")),
        by: Some(errand.buyer),
        what,
        item: Some(item),
        note,
        ..Booking::grant(user, errand.care.currency, amount, reason)
    };
    let mut sides = vec![side(
        errand.buyer,
        price.saturating_neg(),
        "buyer",
        "marketplace_purchase",
        "catalog.marketplace.nft.buy",
        format!("offerId={offer}"),
    )];
    if earned > 0 {
        sides.push(side(
            seller,
            earned,
            "seller",
            "marketplace_payout",
            "marketplace.nft.payout",
            format!("offerId={offer};fee={}", price.saturating_sub(earned)),
        ));
    }
    sides
}

/// Puts things up for sale: what cannot be stays whose it is, and the rest is done. Says which offer each of those is that are
/// for sale now.
///
/// It is all done at once. Each on its own had the database write to its disk for every one of up to 500, while everybody else
/// waited to put anything down in a room.
pub(crate) fn post(conn: &mut Conn, posting: &Posting) -> Result<Vec<(i32, i32)>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let most = most_posted(&mut work, posting)?;
    let mut posted = Vec::new();
    for &item in &posting.items {
        if posted.len() >= most {
            break;
        }
        if let Some(offer) = post_one(&mut work, posting, item)? {
            posted.push((item, offer));
        }
    }
    if posting.takes_token && !posted.is_empty() {
        work.exec_drop(
            "UPDATE users_marketplace_tokens SET tokens = tokens - ? WHERE user_id = ?",
            (posted.len(), posting.seller),
        )?;
    }
    work.commit()?;
    Ok(posted)
}

/// How many more somebody can put up for sale: as many as they have tokens for, or as there may be collectibles of theirs.
fn most_posted(work: &mut Work<'_>, posting: &Posting) -> Result<usize, StoreError> {
    let mut most = usize::MAX;
    if posting.takes_token {
        // Nobody else spends or buys any until this is done.
        let tokens: Option<i32> =
            work.exec_first(format!("{TOKENS} FOR UPDATE"), (posting.seller,))?;
        most = usize::try_from(tokens.unwrap_or_default()).unwrap_or_default();
    }
    if let Some((allowed, window)) = posting.collectible {
        let open: Option<i32> = work.exec_first(
            "SELECT COUNT(*) FROM marketplace_items \
             WHERE user_id = ? AND nft = 1 AND state = 1 AND timestamp > ?",
            (posting.seller, posting.now.saturating_sub(window)),
        )?;
        let left = allowed.saturating_sub(open.unwrap_or_default());
        most = most.min(usize::try_from(left).unwrap_or_default());
    }
    Ok(most)
}

/// Puts one up for sale, unless it is not theirs.
fn post_one(work: &mut Work<'_>, posting: &Posting, item: i32) -> Result<Option<i32>, StoreError> {
    let taken = changed(
        work,
        "UPDATE items SET user_id = ? WHERE id = ? AND user_id = ?",
        (NOBODY, item, posting.seller),
    )?;
    if taken != 1 {
        return Ok(None);
    }
    let statue = posting.statues.iter().find(|(statue, _)| *statue == item);
    if let Some((_, state)) = statue {
        hand_on(work, item, state.as_deref())?;
    }
    let offer = work
        .exec_iter(
            "INSERT INTO marketplace_items (item_id, user_id, price, timestamp, state, nft, recipient_id) \
             VALUES (?, ?, ?, ?, 1, ?, ?)",
            (
                item,
                posting.seller,
                posting.price,
                posting.now,
                i32::from(posting.collectible.is_some()),
                posting.recipient.max(0),
            ),
        )?
        .last_insert_id()
        .and_then(|id| i32::try_from(id).ok());
    offer.map(Some).ok_or_else(|| StoreError::Column {
        column: "id",
        problem: "an offer has a number nobody can be told".to_owned(),
    })
}

/// Gives somebody back what they had put up for sale, each on its own.
pub(crate) fn take_back(conn: &mut Conn, user: i32, offers: &[i32]) -> Vec<(i32, Recall)> {
    let mut recalled = Vec::new();
    for &offer in offers {
        let recall = take_one_back(conn, user, offer).unwrap_or_else(|error| {
            tracing::error!(user, offer, %error, "something for sale is not given back");
            Recall::Stays
        });
        recalled.push((offer, recall));
    }
    recalled
}

fn take_one_back(conn: &mut Conn, user: i32, offer: i32) -> Result<Recall, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let found: Option<(i32, i32)> = work.exec_first(
        "SELECT user_id, item_id FROM marketplace_items WHERE id = ?",
        (offer,),
    )?;
    let Some((_, item)) = found.filter(|&(seller, _)| seller == user) else {
        return Ok(Recall::NotTheirs);
    };
    let gone = changed(
        &mut work,
        "DELETE FROM marketplace_items WHERE id = ? AND state != 2",
        (offer,),
    )?;
    // Whoever the database has it as, it is the seller's again.
    work.exec_drop("UPDATE items SET user_id = ? WHERE id = ?", (user, item))?;
    let item = furniture::table::one(&mut work, item)?;
    let (Some(item), true) = (item, gone == 1) else {
        work.rollback()?;
        return Ok(Recall::Stays);
    };
    work.commit()?;
    Ok(Recall::Back(Box::new(item)))
}

/// Pays somebody for what they have sold, all of it or nothing. `None` when one of these has been paid for, or when they
/// would have more than can be counted.
pub(crate) fn collect(
    conn: &mut Conn,
    user: i32,
    offers: &[i32],
    earned: (Currency, i32),
) -> Result<Option<Booked>, StoreError> {
    let Some(first) = offers.first() else {
        return Ok(None);
    };
    let mut work = conn.transaction(TxOpts::default())?;
    for offer in offers {
        let claimed = changed(
            &mut work,
            "UPDATE marketplace_items SET seller_claimed = 1 \
             WHERE id = ? AND user_id = ? AND state = 2 AND seller_claimed = 0",
            (offer, user),
        )?;
        if claimed != 1 {
            work.rollback()?;
            return Ok(None);
        }
    }
    let booking = Booking {
        name: Name::Only(format!(
            "marketplace:payout:{user}:{first}:{}",
            offers.len()
        )),
        what: "marketplace_payout",
        note: format!("offers={offers:?}"),
        ..Booking::grant(user, earned.0, earned.1, "marketplace.payout")
    };
    let line = book_within(&mut work, &[booking])?.first();
    if line.is_some() {
        work.commit()?;
    } else {
        work.rollback()?;
    }
    Ok(line)
}

const TOKENS: &str = "SELECT tokens FROM users_marketplace_tokens WHERE user_id = ?";

/// How many tokens somebody has.
pub(crate) fn tokens(conn: &mut Conn, user: i32) -> Result<i32, StoreError> {
    let tokens: Option<i32> = conn.exec_first(TOKENS, (user,))?;
    Ok(tokens.unwrap_or_default().max(0))
}

/// Somebody buys this many tokens for so many credits. Says how many they have now, and what is left of their credits if
/// that is not nothing. `None` when they cannot pay for it.
pub(crate) fn buy_tokens(
    conn: &mut Conn,
    user: i32,
    price: i32,
    batch: i32,
) -> Result<Option<(i32, Option<Booked>)>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut line = None;
    if price > 0 {
        let booking = Booking {
            name: Name::New(format!("marketplace-tokens:{user}"), String::new()),
            what: "marketplace_tokens_purchase",
            note: format!("tokens={batch}"),
            ..Booking::grant(
                user,
                Currency::CREDITS,
                price.saturating_neg(),
                "catalog.marketplace.tokens",
            )
        };
        line = book_within(&mut work, &[booking])?.first();
        if line.is_none() {
            work.rollback()?;
            return Ok(None);
        }
    }
    work.exec_drop(
        "INSERT INTO users_marketplace_tokens (user_id, tokens) VALUES (?, ?) \
         ON DUPLICATE KEY UPDATE tokens = LEAST(2147483647, tokens + VALUES(tokens))",
        (user, batch),
    )?;
    let tokens: Option<i32> = work.exec_first(TOKENS, (user,))?;
    work.commit()?;
    Ok(Some((tokens.unwrap_or_default(), line)))
}

/// What is offered to somebody alone, the latest first.
pub(crate) fn private_offers(
    conn: &mut Conn,
    user: i32,
    now: i64,
) -> Result<Vec<PrivateOffer>, StoreError> {
    let rows: Vec<(i32, i32, i64, String, i32, String)> = conn.exec(
        format!(
            "SELECT m.id, m.price, m.timestamp, b.type, b.sprite_id, u.username {JOINED} \
             INNER JOIN users u ON u.id = m.user_id \
             WHERE m.recipient_id = ? AND m.state = 1 AND m.nft = 0 AND m.timestamp >= ? \
             ORDER BY m.timestamp DESC LIMIT {MOST_PRIVATE}"
        ),
        (user, now.saturating_sub(WINDOW)),
    )?;
    let offer =
        |(id, price, posted, mount, sprite, seller): (_, _, _, String, _, _)| PrivateOffer {
            id,
            price: with_commission(price),
            is_on_wall: mount.eq_ignore_ascii_case("i"),
            sprite,
            seller,
            minutes: minutes_left(posted, now),
        };
    Ok(rows.into_iter().map(offer).collect())
}
