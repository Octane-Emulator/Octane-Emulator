//! What is in the chests of wired, out of the text of each of them into tables of its own.
//!
//! Before, all of a chest was one text beside its furniture, and what was in it was no furniture as long as it was there. Now
//! each piece in it is one, and coins are a number. What a chest cannot hold any more goes back to whose it is: every other
//! currency, coins from among furniture, and furniture from among coins. How large it is becomes the least that holds all
//! that was in it and all it was made larger for, or the most there is. Nothing is taken out for being too much.
//!
//! Each of them is done by itself, and one that is done is left alone, so this can be run again.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use mysql::prelude::Queryable;
use mysql::{Conn, Transaction, TxOpts};
use polaris_game::furniture::chest::{Inside, Keeps, Size};
use serde_json::{Map, Value};

use crate::chest::settings;
use crate::purse::Currency;
use crate::upgrade::UpgradeError;

/// How much there was room for in one that nobody had made larger.
const USUAL_ROOM: i32 = 5_000;

/// The numbers of what was in one.
const A_CURRENCY: i32 = 0;
const A_PIECE: i32 = 1;

const TABLES: [&str; 2] = [
    "CREATE TABLE IF NOT EXISTS `wired_chests` (
        `item_id` INT(11) NOT NULL,
        `kind` TINYINT(4) NOT NULL DEFAULT 0,
        `coins` INT(11) NOT NULL DEFAULT 0,
        `capacity_level` INT(11) NOT NULL DEFAULT 0,
        `settings` TEXT NOT NULL,
        PRIMARY KEY (`item_id`)
    ) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_general_ci",
    "CREATE TABLE IF NOT EXISTS `wired_chest_items` (
        `id` INT(11) NOT NULL,
        `chest_id` INT(11) NOT NULL,
        `sequence` BIGINT(20) NOT NULL DEFAULT 0,
        `item_id` INT(11) NOT NULL DEFAULT 0,
        `extra_data` VARCHAR(1024) CHARACTER SET latin1 COLLATE latin1_swedish_ci NOT NULL DEFAULT '',
        `wired_data` VARCHAR(10000) CHARACTER SET latin1 COLLATE latin1_swedish_ci NOT NULL DEFAULT '',
        `limited_data` VARCHAR(10) CHARACTER SET latin1 COLLATE latin1_swedish_ci NOT NULL DEFAULT '0:0',
        `guild_id` INT(11) NOT NULL DEFAULT 0,
        `expires` INT(11) NOT NULL DEFAULT 0,
        `allow_underpass` TINYINT(1) NOT NULL DEFAULT 0,
        PRIMARY KEY (`id`),
        KEY `idx_wired_chest_items_chest` (`chest_id`, `sequence`)
    ) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_general_ci",
];

/// A piece that was in a chest.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    /// Which furniture it is.
    of: i32,
    state: String,
    limited: String,
}

/// What becomes of a chest.
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    coins: i32,
    level: i32,
    settings: String,
    /// What stays in it, the oldest first.
    kept: Vec<Piece>,
    /// What its owner gets back.
    returned: Vec<Piece>,
    paid: BTreeMap<Currency, i32>,
    /// Whether its text says anything that could not be read, and which is kept for somebody to look at.
    is_broken: bool,
}

/// What was in one, as its text says.
#[derive(Debug, Default)]
struct Contents {
    amounts: Vec<(i32, i32, i32)>,
    pieces: Vec<Piece>,
    room: i32,
    says_wired: bool,
}

pub(super) fn move_in(conn: &mut Conn) -> Result<(), UpgradeError> {
    for table in TABLES {
        conn.query_drop(table)?;
    }
    // Somebody who is not there any more is nobody, and gets nothing back.
    let chests: Vec<(i32, i32, Option<String>, String)> = conn.query(
        "SELECT i.id, COALESCE(u.id, 0), i.wired_data, b.interaction_type \
         FROM items i JOIN items_base b ON b.id = i.item_id LEFT JOIN users u ON u.id = i.user_id \
         LEFT JOIN wired_chests c ON c.item_id = i.id WHERE c.item_id IS NULL AND b.interaction_type IN \
         ('wf_storage_coins1', 'wf_storage_coins2', 'wf_storage_furni1', 'wf_storage_furni2', 'wf_storage_furni_starter') \
         ORDER BY i.id",
    )?;
    let count = chests.len();
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| i64::try_from(now.as_micros()).unwrap_or(0));
    let mut sequence = now;
    for (chest, owner, text, kind) in chests {
        let is_of_coins = kind.starts_with("wf_storage_coins");
        let size = Size {
            keeps: if is_of_coins {
                Keeps::Coins
            } else {
                Keeps::Furniture
            },
            is_starter: kind.ends_with("_starter"),
        };
        let plan = plan(size, text.as_deref().unwrap_or_default());
        if plan.is_broken {
            tracing::warn!(
                chest,
                "what is in this chest cannot be read, and its text is left as it is"
            );
        }
        let mut work = conn.start_transaction(TxOpts::default())?;
        carry_out(&mut work, (chest, owner), size, &plan, &mut sequence)?;
        work.commit()?;
    }
    if count > 0 {
        tracing::info!(
            count,
            "chests of wired have been moved to where they are kept now"
        );
    }
    Ok(())
}

fn plan(size: Size, text: &str) -> Plan {
    let (contents, is_broken) = if text.starts_with('{') {
        read(text).map_or((None, true), |contents| (Some(contents), false))
    } else {
        (None, false)
    };
    let (mut care, history) = settings::read(if contents.is_some() { text } else { "" });
    let contents = contents.unwrap_or(Contents {
        room: USUAL_ROOM,
        ..Contents::default()
    });
    care.answers_wired = contents.says_wired;

    let is_of_coins = size.keeps == Keeps::Coins;
    let (mut coins, mut paid) = (0_i32, BTreeMap::new());
    for (kind, currency, amount) in contents.amounts {
        if kind != A_CURRENCY || amount <= 0 {
            continue;
        }
        let total: &mut i32 = if currency >= 0 {
            paid.entry(Currency::new(currency)).or_default()
        } else if is_of_coins {
            &mut coins
        } else {
            paid.entry(Currency::CREDITS).or_default()
        };
        *total = total.saturating_add(amount);
    }
    let pieces = contents.pieces.into_iter().filter(|piece| piece.of > 0);
    let pieces: Vec<Piece> = pieces.collect();
    let (kept, returned) = if is_of_coins {
        (Vec::new(), pieces)
    } else {
        (pieces, Vec::new())
    };

    let held = if is_of_coins {
        coins
    } else {
        i32::try_from(kept.len()).unwrap_or(i32::MAX)
    };
    let needed = held.max(contents.room);
    let mut levels = 0..size.most_levels();
    let level = levels.find(|&level| size.room(level) >= needed);
    let level = level.unwrap_or(size.most_levels());
    let inside = Inside {
        level,
        care,
        history,
        ..Inside::default()
    };
    Plan {
        coins,
        level,
        settings: settings::write(size, &inside),
        kept,
        returned,
        paid,
        is_broken,
    }
}

/// Reads what was in one. `None` for a text that says something else than it should.
fn read(text: &str) -> Option<Contents> {
    let Value::Object(said) = serde_json::from_str(text).ok()? else {
        return None;
    };
    let mut amounts: Vec<(i32, i32, i32)> = Vec::new();
    for entry in list(&said, "entries")? {
        let [kind, of, amount] = ["kind", "type", "quantity"].map(|name| number(entry, name, 0));
        let (kind, of, amount) = (kind?, of?, amount?);
        if amount > 0 {
            match amounts.iter_mut().find(|it| (it.0, it.1) == (kind, of)) {
                Some(there) => there.2 = there.2.saturating_add(amount),
                None => amounts.push((kind, of, amount)),
            }
        }
    }
    let mut pieces = Vec::new();
    for piece in list(&said, "furniItems")? {
        let [stack, sells] = ["limitedStack", "limitedSells"].map(|name| number(piece, name, 0));
        pieces.push(Piece {
            of: number(piece, "baseItemId", 0)?,
            state: match piece.get("extradata") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(state)) => state.clone(),
                Some(Value::Number(state)) => state.to_string(),
                Some(Value::Bool(state)) => state.to_string(),
                Some(_) => return None,
            },
            limited: format!("{}:{}", stack?, sells?),
        });
    }
    if pieces.is_empty() {
        // Before that it was only counted how many there were of each.
        for &(_, of, amount) in amounts.iter().filter(|it| it.0 == A_PIECE) {
            let piece = Piece {
                of,
                state: "0".to_owned(),
                limited: "0:0".to_owned(),
            };
            pieces.extend(std::iter::repeat_n(piece, usize::try_from(amount).ok()?));
        }
    }
    let room = number(&said, "capacityMax", USUAL_ROOM)?;
    Some(Contents {
        amounts,
        pieces,
        room: if room > 0 { room } else { USUAL_ROOM },
        // One that says nothing of it is from before there was a choice, and wired had a use for all of those.
        says_wired: match said.get("wiredEnabled") {
            None | Some(Value::Null) => true,
            Some(Value::Bool(answers)) => *answers,
            Some(_) => return None,
        },
    })
}

/// The things in a list, or none if there is no such list.
fn list<'a>(said: &'a Map<String, Value>, name: &str) -> Option<Vec<&'a Map<String, Value>>> {
    let list = match said.get(name) {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::Array(list)) => list,
        Some(_) => return None,
    };
    let list = list.iter().filter(|it| !it.is_null());
    list.map(Value::as_object).collect()
}

fn number(said: &Map<String, Value>, name: &str, otherwise: i32) -> Option<i32> {
    match said.get(name) {
        None | Some(Value::Null) => Some(otherwise),
        Some(Value::Number(number)) => i32::try_from(number.as_i64()?).ok(),
        Some(Value::String(number)) => number.parse().ok(),
        Some(_) => None,
    }
}

/// Writes all of it down.
fn carry_out(
    work: &mut Transaction<'_>,
    (chest, owner): (i32, i32),
    size: Size,
    plan: &Plan,
    sequence: &mut i64,
) -> Result<(), UpgradeError> {
    work.exec_drop(
        "INSERT INTO wired_chests (item_id, kind, coins, capacity_level, settings) VALUES (?, ?, ?, ?, ?)",
        (chest, size.keeps.number(), plan.coins, plan.level, &plan.settings),
    )?;
    for piece in &plan.kept {
        // It has a number like any other piece, so that it can be somebody's again.
        let id = make(work, owner, piece)?;
        work.exec_drop(
            "INSERT INTO wired_chest_items (id, chest_id, sequence, item_id, extra_data, wired_data, limited_data, \
             guild_id, expires, allow_underpass) SELECT id, ?, ?, item_id, COALESCE(extra_data, ''), \
             COALESCE(wired_data, ''), COALESCE(limited_data, '0:0'), COALESCE(guild_id, 0), COALESCE(expires, 0), \
             COALESCE(allow_underpass, 0) FROM items WHERE id = ?",
            (chest, *sequence, id),
        )?;
        work.exec_drop("DELETE FROM items WHERE id = ?", (id,))?;
        *sequence = sequence.saturating_add(1);
    }
    *sequence = sequence.saturating_add(1);
    let is_owed = !plan.returned.is_empty() || !plan.paid.is_empty();
    if owner > 0 {
        for piece in &plan.returned {
            make(work, owner, piece)?;
        }
        for (&currency, &amount) in &plan.paid {
            pay(work, (chest, owner), currency, amount)?;
        }
    }
    if !plan.is_broken && (owner > 0 || !is_owed) {
        work.exec_drop("UPDATE items SET wired_data = '' WHERE id = ?", (chest,))?;
    }
    Ok(())
}

/// Makes a piece that somebody has in no room.
fn make(work: &mut Transaction<'_>, owner: i32, piece: &Piece) -> Result<u64, UpgradeError> {
    work.exec_drop(
        "INSERT INTO items (user_id, room_id, item_id, extra_data, wired_data, limited_data) VALUES (?, 0, ?, ?, '', ?)",
        (owner, piece.of, &piece.state, &piece.limited),
    )?;
    work.last_insert_id()
        .ok_or_else(|| UpgradeError::Refused("a piece of furniture has no number".to_owned()))
}

/// Gives somebody back what was in a chest, once.
fn pay(
    work: &mut Transaction<'_>,
    (chest, owner): (i32, i32),
    currency: Currency,
    amount: i32,
) -> Result<(), UpgradeError> {
    let name = format!("wired-chest-air:{chest}:{}", currency.get());
    let credits: Option<i32> = work.exec_first(
        "SELECT credits FROM users WHERE id = ? FOR UPDATE",
        (owner,),
    )?;
    let before = if currency == Currency::CREDITS {
        credits.unwrap_or(0)
    } else {
        let points: Option<i32> = work.exec_first(
            "SELECT amount FROM users_currency WHERE user_id = ? AND type = ? FOR UPDATE",
            (owner, currency.get()),
        )?;
        points.unwrap_or(0)
    };
    let is_paid: Option<i32> = work.exec_first(
        "SELECT 1 FROM logs_economy WHERE operation_id = ?",
        (&name,),
    )?;
    if is_paid.is_some() {
        return Ok(());
    }
    let after = before.checked_add(amount).filter(|_| before >= 0);
    let after = after.ok_or_else(|| {
        UpgradeError::Refused(format!(
            "user {owner} has no room for what is in chest {chest}"
        ))
    })?;
    if currency == Currency::CREDITS {
        work.exec_drop("UPDATE users SET credits = ? WHERE id = ?", (after, owner))?;
    } else {
        work.exec_drop(
            "INSERT INTO users_currency (user_id, type, amount) VALUES (?, ?, ?) \
             ON DUPLICATE KEY UPDATE amount = VALUES(amount)",
            (owner, currency.get(), after),
        )?;
    }
    work.exec_drop(
        "INSERT INTO logs_economy (operation_id, user_id, actor_id, operation, reason, currency_type, amount, \
         balance_before, balance_after, item_id, context) VALUES (?, ?, NULL, 'wired_chest_migration', \
         'wired.chest.air_storage_refund', ?, ?, ?, ?, ?, 'Wired chest moved to the AIR storage')",
        (name, owner, currency.get(), amount, before, after, chest),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const COINS: Size = Size {
        keeps: Keeps::Coins,
        is_starter: false,
    };
    const FURNITURE: Size = Size {
        keeps: Keeps::Furniture,
        is_starter: false,
    };

    fn piece(of: i32, state: &str, limited: &str) -> Piece {
        Piece {
            of,
            state: state.to_owned(),
            limited: limited.to_owned(),
        }
    }

    /// What the emulator's own tests of the same say.
    #[test]
    fn what_a_chest_cannot_hold_goes_back() {
        let text = r#"{"name":"Bank","entries":[{"kind":0,"type":-1,"quantity":1200},{"kind":0,"type":5,"quantity":30},
            {"kind":0,"type":0,"quantity":45}],"furniItems":[{"baseItemId":55,"extradata":"0"}]}"#;
        let found = plan(COINS, text);
        assert_eq!((found.coins, found.level), (1_200, 0));
        let paid = [(Currency::new(0), 45), (Currency::new(5), 30)];
        assert_eq!(found.paid, BTreeMap::from(paid));
        assert_eq!(found.returned, [piece(55, "0", "0:0")]);
        assert!(found.settings.contains(r#""name":"Bank""#));

        let found = plan(FURNITURE, text);
        assert_eq!(found.paid.get(&Currency::CREDITS), Some(&1_200));
        assert_eq!((found.coins, found.kept.len()), (0, 1));
    }

    #[test]
    fn every_piece_keeps_its_state_and_its_number() {
        let text = r#"{"furniItems":[{"baseItemId":301,"extradata":"2"},null,{"baseItemId":0},
            {"baseItemId":999,"extradata":"1","limitedStack":50,"limitedSells":7}]}"#;
        let found = plan(FURNITURE, text);
        assert_eq!(
            found.kept,
            [piece(301, "2", "0:0"), piece(999, "1", "50:7")]
        );
        let counted = plan(
            FURNITURE,
            r#"{"entries":[{"kind":1,"type":42,"quantity":3}]}"#,
        );
        assert_eq!(counted.kept, vec![piece(42, "0", "0:0"); 3]);
    }

    #[test]
    fn it_is_as_large_as_it_was_or_as_large_as_can_be() {
        assert_eq!(plan(FURNITURE, "{}").level, 4);
        assert_eq!(plan(COINS, "{}").level, 0);
        let rich = r#"{"capacityMax":505000,"capacity":505000,"entries":[{"kind":0,"type":-1,"quantity":300000}]}"#;
        let rich = plan(COINS, rich);
        assert_eq!((rich.level, rich.coins), (19, 300_000));
        let starter = Size {
            is_starter: true,
            ..FURNITURE
        };
        let full = plan(
            starter,
            r#"{"entries":[{"kind":1,"type":9,"quantity":150}]}"#,
        );
        assert_eq!((full.level, full.kept.len()), (0, 150));
        let lowered = plan(FURNITURE, r#"{"capacityMax":5000,"capacity":300}"#);
        assert_eq!(settings::read(&lowered.settings).0.keeps_at_most, Some(300));
    }

    #[test]
    fn one_from_before_there_was_a_choice_still_does_what_wired_says() {
        for (text, answers) in [
            (r#"{"entries":[]}"#, true),
            (r#"{"wiredEnabled":false}"#, false),
            ("", false),
        ] {
            let found = plan(COINS, text);
            assert_eq!(
                settings::read(&found.settings).0.answers_wired,
                answers,
                "{text}"
            );
        }
    }

    #[test]
    fn a_text_that_cannot_be_read_is_an_empty_chest_and_is_kept() {
        for (text, is_broken) in [
            ("", false),
            ("not json", false),
            (r#"{"entries":"x"}"#, true),
            ("{cut", true),
        ] {
            let found = plan(FURNITURE, text);
            assert_eq!((found.coins, found.kept.len()), (0, 0));
            assert_eq!(found.is_broken, is_broken, "{text}");
        }
    }
}
