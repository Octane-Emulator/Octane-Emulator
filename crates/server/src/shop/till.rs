//! What is bought, in the database.

use std::collections::{BTreeMap, HashMap};

use mysql::{Transaction, TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use octane_game::furniture::Gift;

use super::deal::{Bargain, Struck};
use super::parcel::{Addressee, Parcel, Unwrapped};
use super::purchase::{
    Effect, ForumWay, Good, GuildMark, NewBadge, Order, Outcome, Receipt, Refusal, Way,
};
use crate::chat::shorten;
use crate::furniture::StoredItem;
use crate::pet::Fauna;
use crate::purse::table::{book_within, hold};
use crate::purse::{Booked, Booking, Currency, Verdict};
use crate::store::StoreError;
use crate::wired::api::{Enough, boxes};
use crate::{bot, furniture, habbicon, pet};

type Work<'a> = Prepared<Transaction<'a>>;

/// What anybody has bought before this long ago does not count for a day, in seconds.
const A_DAY: i64 = 86_400;

/// Whose it is what nobody has yet.
const NOBODY: i32 = 0;
/// How long the state of a box may be.
const LONGEST_STATE: usize = 1000;

/// What is being made for somebody, which is looked up when all of it is there.
#[derive(Default)]
struct Making {
    /// The numbers of the furniture.
    items: Vec<i32>,
    /// What furniture begins as of which nothing is said.
    begun: HashMap<i32, String>,
}

impl Making {
    /// Puts the furniture with what somebody has got. None of it is a chest that has anything in it yet.
    fn done(self, work: &mut Work<'_>, receipt: &mut Receipt) -> Result<(), StoreError> {
        if !self.items.is_empty() {
            let made = furniture::table::several(work, &self.items)?;
            receipt.furniture.extend(made);
        }
        Ok(())
    }
}

/// Gives somebody all of what they buy and takes what it costs, or neither.
pub(crate) fn buy(
    conn: &mut Prepared<PooledConn>,
    order: &Order,
    fauna: &Fauna,
) -> Result<Outcome, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let outcome = buy_within(&mut work, order, fauna)?;
    match outcome {
        Outcome::Done(_) => work.commit()?,
        Outcome::Refused(_) => work.rollback()?,
    }
    Ok(outcome)
}

/// Gives somebody all of this for nothing, and puts it with what they have got. Says whether that can be done. Whoever
/// calls this undoes it all when it cannot.
pub(crate) fn grant_within(
    work: &mut Work<'_>,
    user: i32,
    goods: &[Good],
    fauna: &Fauna,
    (receipt, now): (&mut Receipt, i64),
) -> Result<bool, StoreError> {
    let order = Order {
        user,
        offer: 0,
        name: String::new(),
        amount: 1,
        way: Way::Mixed,
        goods: Vec::new(),
        is_single: false,
        credits: 0,
        points: 0,
        currency: Currency::CREDITS,
        is_spared: (false, false),
        is_free: true,
        edition: None,
        daily: None,
        rented_until: None,
        bubble: 0,
        unlocks: Vec::new(),
        now,
    };
    let mut making = Making::default();
    for good in goods {
        if !hand_over(work, (&order, user), good, fauna, (receipt, &mut making))? {
            return Ok(false);
        }
    }
    making.done(work, receipt)?;
    Ok(true)
}

/// The same with whatever else is to be done together. Whoever calls this undoes it all when it is refused.
pub(crate) fn buy_within(
    work: &mut Work<'_>,
    order: &Order,
    fauna: &Fauna,
) -> Result<Outcome, StoreError> {
    // Whatever else is done with their money waits for this.
    if !hold(work, order.user)? {
        return Ok(Outcome::Refused(Refusal::Impossible));
    }
    if let Some(refusal) = refusal(work, order)? {
        return Ok(Outcome::Refused(refusal));
    }

    let mut receipt = Receipt::default();
    let mut making = Making::default();
    for good in &order.goods {
        let to = (&mut receipt, &mut making);
        if !hand_over(work, (order, order.user), good, fauna, to)? {
            return Ok(Outcome::Refused(Refusal::Impossible));
        }
    }
    making.done(work, &mut receipt)?;
    if order.bubble <= 0 {
        // Nobody pays for what they have already, or for nothing.
        let is_badge = |good: &Good| matches!(good, Good::Badge(_));
        if order.goods.is_empty() {
            return Ok(Outcome::Refused(Refusal::Impossible));
        }
        if receipt.badges.is_empty() && order.goods.iter().all(is_badge) {
            return Ok(Outcome::Refused(Refusal::HasBadge));
        }
    }
    if !take_number(work, order, &receipt)? {
        return Ok(Outcome::Refused(Refusal::Taken));
    }
    if order.bubble > 0 {
        let given = work.exec_iter(
            "INSERT IGNORE INTO users_chat_styles (user_id, style_id, timestamp) VALUES (?, ?, ?)",
            (order.user, order.bubble, order.now),
        )?;
        receipt.has_new_bubble = given.affected_rows() > 0;
    }
    if !pay(work, order, &mut receipt)? {
        return Ok(Outcome::Refused(Refusal::TooPoor));
    }
    if !order.is_free {
        write_down(work, order, &receipt)?;
    }
    unlock(work, order, &mut receipt)?;
    Ok(Outcome::Done(Box::new(receipt)))
}

/// Puts clothing somebody has just bought into their wardrobe, once of each, and takes away what it came as.
fn unlock(work: &mut Work<'_>, order: &Order, receipt: &mut Receipt) -> Result<(), StoreError> {
    for &(article, cloth) in &order.unlocks {
        let place = receipt
            .furniture
            .iter()
            .position(|item| item.article == article);
        let Some(place) = place else { continue };
        let has_it: Option<i32> = work.exec_first(
            "SELECT 1 FROM users_clothing WHERE user_id = ? AND clothing_id = ? LIMIT 1",
            (order.user, cloth),
        )?;
        if has_it.is_some() {
            continue;
        }
        work.exec_drop(
            "INSERT INTO users_clothing (user_id, clothing_id) VALUES (?, ?)",
            (order.user, cloth),
        )?;
        let item = receipt.furniture.remove(place);
        work.exec_drop("DELETE FROM items WHERE id = ?", (item.id,))?;
        receipt.unlocked.push(cloth);
    }
    Ok(())
}

/// Gives somebody a deal so many times and takes what that costs. The order is for one of them. When
/// they cannot have another one they have those before it, and pay for no more.
pub(crate) fn strike(
    conn: &mut Prepared<PooledConn>,
    order: &Order,
    bargain: &Bargain,
    fauna: &Fauna,
) -> Result<Struck, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let struck = strike_within(&mut work, order, bargain, fauna)?;
    if struck.receipts.is_empty() {
        work.rollback()?;
    } else {
        work.commit()?;
    }
    Ok(struck)
}

fn strike_within(
    work: &mut Work<'_>,
    order: &Order,
    bargain: &Bargain,
    fauna: &Fauna,
) -> Result<Struck, StoreError> {
    let refused = |refusal| {
        Ok(Struck {
            refusal: Some(refusal),
            ..Struck::default()
        })
    };
    let mut struck = Struck::default();
    let mut times: i32 = 0;
    while times < bargain.times {
        match buy_within(work, order, fauna)? {
            Outcome::Done(receipt) => struck.receipts.push(*receipt),
            // Something of this one may have been made already, so all of it is undone.
            Outcome::Refused(refusal @ (Refusal::Impossible | Refusal::Taken)) => {
                return refused(refusal);
            }
            Outcome::Refused(refusal) => {
                struck.refusal = Some(refusal);
                break;
            }
        }
        times = times.saturating_add(1);
    }
    if times == 0 {
        return Ok(struck);
    }
    let counted = work
        .exec_iter(
            "UPDATE users_target_offer_purchases SET amount = amount + ?, last_purchase = ? \
         WHERE user_id = ? AND offer_id = ? AND amount + ? <= ?",
            (
                times,
                order.now,
                order.user,
                bargain.deal,
                times,
                bargain.most,
            ),
        )?
        .affected_rows();
    if counted == 0 {
        return refused(Refusal::Impossible);
    }
    let price = bargain.credits.max(0).checked_mul(times);
    let Some((credits, points)) = price.zip(bargain.points.max(0).checked_mul(times)) else {
        return refused(Refusal::Impossible);
    };
    let price = Price {
        credits,
        points,
        currency: bargain.currency,
    };
    let name = format!("targetoffer:{}:{}", order.user, bargain.deal);
    let Some(paid) = take(work, order.user, price, &name, false)? else {
        return refused(Refusal::TooPoor);
    };
    struck.paid = paid;
    Ok(struck)
}

/// Writes down that the copy of an edition is had that an order is for. Says whether it was free.
fn take_number(work: &mut Work<'_>, order: &Order, receipt: &Receipt) -> Result<bool, StoreError> {
    let (Some(edition), Some(first)) = (order.edition, receipt.furniture.first()) else {
        return Ok(true);
    };
    let sold = work.exec_iter(
        "UPDATE catalog_items_limited SET user_id = ?, timestamp = ?, item_id = ? \
         WHERE catalog_item_id = ? AND number = ? AND user_id = 0 LIMIT 1",
        (order.user, order.now, first.id, order.offer, edition.number),
    )?;
    Ok(sold.affected_rows() == 1)
}

/// Has somebody pay for something that somebody else gets in a box, or neither. What is in the box is
/// nobody's until it is opened. The receipt is for the box.
pub(crate) fn give(
    conn: &mut Prepared<PooledConn>,
    order: &Order,
    parcel: &Parcel,
    fauna: &Fauna,
) -> Result<Outcome, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let outcome = give_within(&mut work, order, parcel, fauna)?;
    match outcome {
        Outcome::Done(_) => work.commit()?,
        Outcome::Refused(_) => work.rollback()?,
    }
    Ok(outcome)
}

fn give_within(
    work: &mut Work<'_>,
    order: &Order,
    parcel: &Parcel,
    fauna: &Fauna,
) -> Result<Outcome, StoreError> {
    let impossible = Ok(Outcome::Refused(Refusal::Impossible));
    if !hold(work, order.user)? {
        return impossible;
    }
    if let Some(refusal) = refusal(work, order)? {
        return Ok(Outcome::Refused(refusal));
    }
    let mut receipt = Receipt::default();
    if !pay(work, order, &mut receipt)? {
        return Ok(Outcome::Refused(Refusal::TooPoor));
    }
    let mut making = Making::default();
    for good in &order.goods {
        let to = (&mut receipt, &mut making);
        if !hand_over(work, (order, NOBODY), good, fauna, to)? {
            return impossible;
        }
    }
    making.done(work, &mut receipt)?;
    if receipt.furniture.is_empty() {
        return impossible;
    }
    if !take_number(work, order, &receipt)? {
        return Ok(Outcome::Refused(Refusal::Taken));
    }
    let contents = receipt.furniture.iter().map(|item| item.id).collect();
    receipt.furniture = wrap(work, parcel, contents)?;
    Ok(Outcome::Done(Box::new(receipt)))
}

/// Gives somebody a box with a copy of this in it, or with nothing but what the card says. Whose what is in it is
/// comes out when it is opened.
pub(crate) fn present(
    conn: &mut Prepared<PooledConn>,
    article: Option<i32>,
    parcel: &Parcel,
) -> Result<Vec<StoredItem>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let within = article.map(|article| {
        let state = begun(&mut work, article, "")?;
        write_item(&mut work, (NOBODY, article), &state, "0:0")
    });
    let within = within.transpose()?;
    let given = wrap(&mut work, parcel, within.into_iter().collect())?;
    work.commit()?;
    Ok(given)
}

/// Puts these into a box for somebody.
fn wrap(
    work: &mut Work<'_>,
    parcel: &Parcel,
    contents: Vec<i32>,
) -> Result<Vec<StoredItem>, StoreError> {
    let card = Gift {
        contents: Some(contents),
        ..parcel.card.clone()
    };
    let parcel = id_of(&work.exec_iter(
        "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, ?, '0:0')",
        (
            parcel.to,
            parcel.wrapping,
            shorten(&card.write(), LONGEST_STATE),
        ),
    )?);
    Ok(furniture::table::one(work, parcel)?.into_iter().collect())
}

/// Who somebody is that is to get a gift: they themselves, whether they want nothing of `sender`, and
/// whether they have one of these badges.
pub(crate) fn addressee(
    conn: &mut Prepared<PooledConn>,
    name: &str,
    sender: i32,
    badges: &[String],
) -> Result<Option<Addressee>, StoreError> {
    let found: Option<(i32, bool)> = conn.exec_first(
        "SELECT id, EXISTS(SELECT 1 FROM users_blocked b \
             WHERE b.user_id = users.id AND b.target_id = ?) \
         FROM users WHERE username = ? LIMIT 1",
        (sender, name),
    )?;
    let Some((id, blocks_sender)) = found else {
        return Ok(None);
    };
    let mut has_badge = false;
    for badge in badges {
        let known: Option<i32> = conn.exec_first(
            "SELECT id FROM users_badges WHERE user_id = ? AND badge_code = ? LIMIT 1",
            (id, badge),
        )?;
        has_badge |= known.is_some();
    }
    Ok(Some(Addressee {
        id,
        blocks_sender,
        has_badge,
    }))
}

/// Gives somebody what is in a gift of theirs, and is rid of the box. `None` when there is no such box.
pub(crate) fn unwrap(
    conn: &mut Prepared<PooledConn>,
    gift: i32,
    owner: i32,
    contents: &[i32],
    money: Option<&Booking>,
) -> Result<Option<Unwrapped>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let gone = work
        .exec_iter(
            "DELETE FROM items WHERE id = ? AND user_id = ?",
            (gift, owner),
        )?
        .affected_rows();
    if gone != 1 {
        work.rollback()?;
        return Ok(None);
    }
    let mut unwrapped = Unwrapped::default();
    for &item in contents.iter().filter(|&&item| item != 0) {
        // What has been given to somebody since is not in it any more.
        let is_in_it: Option<i32> = work.exec_first(
            "SELECT id FROM items WHERE id = ? AND room_id = 0 AND user_id IN (?, ?) FOR UPDATE",
            (item, NOBODY, owner),
        )?;
        if is_in_it.is_none() {
            continue;
        }
        work.exec_drop("UPDATE items SET user_id = ? WHERE id = ?", (owner, item))?;
        unwrapped
            .furniture
            .extend(furniture::table::one(&mut work, item)?);
    }
    if let Some(booking) = money
        && let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(booking))?
    {
        unwrapped.money = lines.into_iter().next();
    }
    work.commit()?;
    Ok(Some(unwrapped))
}

/// Why somebody may not have it, if there is anything.
fn refusal(work: &mut Work<'_>, order: &Order) -> Result<Option<Refusal>, StoreError> {
    if order.bubble > 0 && order.goods.is_empty() {
        let has: Option<i32> = work.exec_first(
            "SELECT style_id FROM users_chat_styles WHERE user_id = ? AND style_id = ?",
            (order.user, order.bubble),
        )?;
        if has.is_some() {
            return Ok(Some(Refusal::HasBubble));
        }
    }
    if let Some((in_all, of_it)) = order.daily {
        let bought: Option<(i64, i64)> = work.exec_first(
            "SELECT COUNT(*), COUNT(IF(catalog_item_id = ?, 1, NULL)) \
             FROM catalog_items_limited WHERE user_id = ? AND timestamp > ?",
            (order.offer, order.user, order.now.saturating_sub(A_DAY)),
        )?;
        let (all, same) = bought.unwrap_or_default();
        if all >= in_all.into() {
            return Ok(Some(Refusal::EnoughToday(in_all)));
        }
        if same >= of_it.into() {
            return Ok(Some(Refusal::EnoughOfItToday(of_it)));
        }
    }
    if let Some(enough) = has_enough(work, order)? {
        return Ok(Some(Refusal::EnoughBoxes(enough)));
    }
    for good in &order.goods {
        match good {
            Good::Badge(code) if order.is_single && has_badge(work, order.user, code)? => {
                return Ok(Some(Refusal::HasBadge));
            }
            Good::Effect(effect) if order.way == Way::Mixed || order.is_single => {
                let lasts: Option<i32> = work.exec_first(
                    "SELECT duration FROM users_effects WHERE user_id = ? AND effect = ?",
                    (order.user, effect.number),
                )?;
                if lasts.is_some_and(|lasts| lasts <= 0) {
                    return Ok(Some(Refusal::HasEffect));
                }
            }
            Good::Habbicon { id, is_sold: true } => {
                match habbicon::table::unsaleable(work, order.user, *id)? {
                    Some(habbicon::Refusal::Already) => return Ok(Some(Refusal::HasHabbicon)),
                    Some(_) => return Ok(Some(Refusal::Impossible)),
                    None => {}
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// Whether somebody is about to have more boxes that let programs at a room than they can.
fn has_enough(work: &mut Work<'_>, order: &Order) -> Result<Option<Enough>, StoreError> {
    let mut articles: BTreeMap<i32, i64> = BTreeMap::new();
    for good in &order.goods {
        if let Good::Furniture { article, .. } = good {
            *articles.entry(*article).or_default() += 1;
        }
    }
    for (article, count) in articles {
        if let Some(enough) = boxes::refuses(work, order.user, article, count)? {
            return Ok(Some(enough));
        }
    }
    Ok(None)
}

fn has_badge(work: &mut Work<'_>, user: i32, code: &str) -> Result<bool, StoreError> {
    let has: Option<i32> = work.exec_first(
        "SELECT id FROM users_badges WHERE user_id = ? AND badge_code = ? LIMIT 1",
        (user, code),
    )?;
    Ok(has.is_some())
}

/// Gives somebody a badge, unless they have it.
pub(crate) fn award(
    work: &mut Work<'_>,
    user: i32,
    code: &str,
) -> Result<Option<NewBadge>, StoreError> {
    if has_badge(work, user, code)? {
        return Ok(None);
    }
    give_badge(work, user, code).map(Some)
}

/// Makes one of the things that are in it for somebody, who need not be who pays. Says whether that can be done.
fn hand_over(
    work: &mut Work<'_>,
    (order, owner): (&Order, i32),
    good: &Good,
    fauna: &Fauna,
    (receipt, making): (&mut Receipt, &mut Making),
) -> Result<bool, StoreError> {
    match good {
        Good::Furniture {
            article,
            state,
            badge,
            is_pair,
            is_hopper,
            guild,
        } => {
            let state = match badge {
                Some((code, otherwise)) if !has_badge(work, order.user, code)? => {
                    receipt.is_mocked_for = Some(code.clone());
                    otherwise
                }
                _ => state,
            };
            if let Some(mark) = guild
                && !may_have(work, order.user, *mark)?
            {
                return Ok(false);
            }
            let first = furnish(work, (order, owner), *article, state, making)?;
            if let Some(mark) = guild {
                receipt.forums.extend(mark_as_of(work, first, *mark)?);
            }
            if *is_pair {
                let second = furnish(work, (order, owner), *article, state, making)?;
                work.exec_drop(
                    "INSERT INTO items_teleports (teleport_one_id, teleport_two_id) VALUES (?, ?)",
                    (first, second),
                )?;
            }
            if *is_hopper {
                work.exec_drop(
                    "INSERT INTO items_hoppers (item_id, base_item) VALUES (?, ?)",
                    (first, article),
                )?;
            }
        }
        Good::Badge(code) => {
            receipt.badges.extend(award(work, order.user, code)?);
        }
        Good::Habbicon { id, is_sold } => {
            match habbicon::table::give_within(work, order.user, *id, *is_sold)? {
                Ok(change) => receipt.icons = Some(Box::new(change)),
                Err(_) if *is_sold => return Ok(false),
                Err(refusal) => tracing::warn!(
                    user = order.user,
                    icon = id,
                    ?refusal,
                    "a habbicon is not given"
                ),
            }
        }
        Good::Effect(effect) => receipt
            .effects
            .push(give_effect(work, order.user, *effect)?),
        Good::Bot {
            name,
            motto,
            figure,
            gender,
            kind,
        } => {
            let bot = id_of(&work.exec_iter(
                "INSERT INTO bots (user_id, room_id, name, motto, figure, gender, type) \
                 VALUES (?, 0, ?, ?, ?, ?, ?)",
                (order.user, name, motto, figure, gender, kind),
            )?);
            let Some(bot) = bot::table::one(work, bot)? else {
                return Ok(false);
            };
            receipt.bots.push(bot);
        }
        Good::Pet {
            name,
            species,
            breed,
            colour,
        } => {
            let pet = id_of(&work.exec_iter(
                "INSERT INTO users_pets (user_id, room_id, name, race, type, color, experience, \
                     energy, respect, created) VALUES (?, 0, ?, ?, ?, ?, 0, 100, 0, ?)",
                (order.user, name, breed, species, colour, order.now),
            )?);
            let Some(pet) = pet::table::one(work, pet, fauna)? else {
                return Ok(false);
            };
            receipt.pets.push(pet);
        }
    }
    Ok(true)
}

/// The number of what was just written down.
pub(crate) fn id_of<P: mysql::prelude::Protocol>(
    written: &mysql::QueryResult<'_, '_, '_, P>,
) -> i32 {
    let id = written.last_insert_id().unwrap_or_default();
    i32::try_from(id).unwrap_or_default()
}

/// Whether somebody may have furniture of a group they are in, which may be gone by now.
fn may_have(work: &mut Work<'_>, user: i32, mark: GuildMark) -> Result<bool, StoreError> {
    let guild: Option<(i32, bool)> = work.exec_first(
        "SELECT user_id, forum = '1' FROM guilds WHERE id = ?",
        (mark.guild,),
    )?;
    Ok(guild.is_some_and(|(owner, has_forum)| {
        mark.forum != ForumWay::ForOwner || has_forum || owner == user
    }))
}

/// Makes a copy one of a group, which may get a forum with it. Gives back which group that is, and what it is called.
fn mark_as_of(
    work: &mut Work<'_>,
    item: i32,
    mark: GuildMark,
) -> Result<Option<(i32, String)>, StoreError> {
    work.exec_drop(
        "UPDATE items SET guild_id = ? WHERE id = ?",
        (mark.guild, item),
    )?;
    if mark.forum == ForumWay::None {
        return Ok(None);
    }
    let without = work.exec_first(
        "SELECT id, name FROM guilds WHERE id = ? AND forum <> '1' FOR UPDATE",
        (mark.guild,),
    )?;
    if without.is_some() {
        work.exec_drop("UPDATE guilds SET forum = '1' WHERE id = ?", (mark.guild,))?;
    }
    Ok(without)
}

/// The state a new copy begins in: in the first colour it comes in, if it comes in any and nothing is said of it.
pub(crate) fn begun(work: &mut Work<'_>, article: i32, state: &str) -> Result<String, StoreError> {
    if !state.is_empty() {
        return Ok(state.to_owned());
    }
    let coloured: Option<String> = work.exec_first(
        "SELECT item_name FROM items_base WHERE id = ? AND interaction_type = 'recolorable'",
        (article,),
    )?;
    Ok(coloured.map_or_else(String::new, |name| furniture::coloured(&name, "")))
}

/// Writes down a new copy of a piece, and says its number.
fn write_item(
    work: &mut Work<'_>,
    (owner, article): (i32, i32),
    state: &str,
    limited: &str,
) -> Result<i32, StoreError> {
    Ok(id_of(&work.exec_iter(
        "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, ?, ?)",
        (owner, article, shorten(state, LONGEST_STATE), limited),
    )?))
}

/// Makes a copy of a piece for somebody, and says its number.
fn furnish(
    work: &mut Work<'_>,
    (order, owner): (&Order, i32),
    article: i32,
    state: &str,
    making: &mut Making,
) -> Result<i32, StoreError> {
    let limited = order.edition.map_or_else(
        || "0:0".to_owned(),
        |edition| format!("{}:{}", edition.of, edition.number),
    );
    let known = making.begun.get(&article).filter(|_| state.is_empty());
    let state = if let Some(known) = known {
        known.clone()
    } else {
        let begins = begun(work, article, state)?;
        if state.is_empty() {
            making.begun.insert(article, begins.clone());
        }
        begins
    };
    let item = write_item(work, (owner, article), &state, &limited)?;
    making.items.push(item);
    if let Some(until) = order.rented_until {
        work.exec_drop("UPDATE items SET expires = ? WHERE id = ?", (until, item))?;
    }
    Ok(item)
}

fn give_badge(work: &mut Work<'_>, user: i32, code: &str) -> Result<NewBadge, StoreError> {
    let id = id_of(&work.exec_iter(
        "INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES (?, 0, ?)",
        (user, code),
    )?);
    let owners: Option<i32> = work.exec_first(
        "SELECT COUNT(DISTINCT user_id) FROM users_badges WHERE badge_code = ?",
        (code,),
    )?;
    Ok(NewBadge {
        id,
        code: code.to_owned(),
        owners: owners.unwrap_or(1),
    })
}

fn give_effect(work: &mut Work<'_>, user: i32, effect: Effect) -> Result<Effect, StoreError> {
    // What somebody has for good they do not lose by having it for a while once more.
    work.exec_drop(
        "INSERT INTO users_effects (user_id, effect, total, duration) VALUES (?, ?, 1, ?) \
         ON DUPLICATE KEY UPDATE total = LEAST(total + 1, 100), \
             duration = IF(duration = 0, 0, VALUES(duration))",
        (user, effect.number, effect.lasts),
    )?;
    let lasts: Option<i32> = work.exec_first(
        "SELECT duration FROM users_effects WHERE user_id = ? AND effect = ?",
        (user, effect.number),
    )?;
    Ok(Effect {
        lasts: lasts.unwrap_or(effect.lasts),
        ..effect
    })
}

/// Takes what it costs. Says whether they have it.
fn pay(work: &mut Work<'_>, order: &Order, receipt: &mut Receipt) -> Result<bool, StoreError> {
    let is_mixed = order.way == Way::Mixed;
    let name = if is_mixed {
        format!("catalog-payment:{}", order.user)
    } else {
        format!("catalog:{}:{}", order.user, order.offer)
    };
    let (credits, points) = order.charge();
    let price = Price {
        credits,
        points,
        currency: order.currency,
    };
    let Some(paid) = take(work, order.user, price, &name, is_mixed)? else {
        return Ok(false);
    };
    receipt.paid = paid;
    Ok(true)
}

/// What something costs somebody.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Price {
    pub(crate) credits: i32,
    pub(crate) points: i32,
    /// What the points are of.
    pub(crate) currency: Currency,
}

/// What somebody has paid of each currency, and what the books say of it.
type Paid = Vec<(Currency, i32, Booked)>;

/// Takes a price from somebody, under a name nobody has had that begins like this. `None` when they
/// do not have it.
pub(crate) fn take(
    work: &mut Work<'_>,
    user: i32,
    price: Price,
    name: &str,
    is_mixed: bool,
) -> Result<Option<Paid>, StoreError> {
    let unique: Option<String> = work.exec_first("SELECT UUID()", ())?;
    let name = format!("{name}:{}", unique.unwrap_or_default());
    let bookings: Vec<Booking> = [
        (Currency::CREDITS, price.credits, "credits"),
        (price.currency, price.points, "points"),
    ]
    .into_iter()
    .filter(|&(_, amount, _)| amount > 0)
    .map(|(currency, amount, what)| {
        Booking::purchase(user, currency, amount, (&name, what), is_mixed)
    })
    .collect();
    if bookings.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let Verdict::Done(lines) = book_within(work, &bookings)? else {
        return Ok(None);
    };
    let paid = bookings
        .iter()
        .map(|booking| (booking.currency, booking.amount.saturating_neg()));
    Ok(Some(
        paid.zip(lines)
            .map(|((currency, amount), line)| (currency, amount, line))
            .collect(),
    ))
}

fn write_down(work: &mut Work<'_>, order: &Order, receipt: &Receipt) -> Result<(), StoreError> {
    let items: Vec<String> = receipt
        .furniture
        .iter()
        .map(|item| item.id.to_string())
        .collect();
    let (credits, points) = if order.way == Way::Mixed {
        (order.credits, order.points)
    } else {
        order.charge()
    };
    Ok(work.exec_drop(
        "INSERT INTO logs_shop_purchases (timestamp, user_id, catalog_item_id, item_ids, \
             catalog_name, cost_credits, cost_points, points_type, amount) \
         VALUES (:now, :user, :offer, :items, :name, :credits, :points, :currency, :amount)",
        params! {
            "now" => order.now,
            "user" => order.user,
            "offer" => order.offer,
            "items" => items.join(";"),
            "name" => &order.name,
            "credits" => credits,
            "points" => points,
            "currency" => order.currency.get(),
            "amount" => order.amount,
        },
    )?)
}
