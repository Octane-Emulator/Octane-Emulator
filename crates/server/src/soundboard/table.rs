//! Pads in the table `soundboard_sounds`, and what is done to them in `logs_soundboard`.

use mysql::{Row, Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};
use serde::Serialize;

use super::{MOST, PadDraft, PadRefusal, PadVerdict, Pressers, SAME_PAUSE, Sound};
use crate::shop::till::id_of;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

const SOUNDS: &str = "SELECT id, name, classname, url, enabled, sort_order, min_rank, cooldown_seconds \
     FROM soundboard_sounds";
const SORTED: &str = "ORDER BY sort_order ASC, id ASC";
/// How far one pad is after another.
const APART: i32 = 10;

fn sound(row: Row) -> Result<Sound, StoreError> {
    let mut row = Columns(row);
    let is_on: i64 = row.get("enabled")?;
    Ok(Sound {
        id: row.get("id")?,
        name: row.get("name")?,
        classname: row.get_or("classname", String::new())?,
        url: row.get("url")?,
        is_on: is_on != 0,
        place: row.get("sort_order")?,
        rank: row.get::<i32>("min_rank")?.max(1),
        pause: row.get::<i32>("cooldown_seconds")?.max(0),
    })
}

fn read(rows: Vec<Row>) -> Result<Vec<Sound>, StoreError> {
    rows.into_iter().map(sound).collect()
}

/// Every pad in order. There are none for a hotel that has more than there may be, as in the emulator.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<Sound>, StoreError> {
    let sounds = read(conn.exec(format!("{SOUNDS} {SORTED}"), ())?)?;
    if sounds.len() > MOST {
        return Err(StoreError::Column {
            column: "id",
            problem: format!("there are more than {MOST} sounds"),
        });
    }
    Ok(sounds)
}

/// Changes a pad or makes one, and writes down who has.
pub(crate) fn put(conn: &mut Conn, staff: i32, draft: &PadDraft) -> Result<PadVerdict, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let classname = Some(&draft.classname).filter(|name| !name.is_empty());
    let after = |id, place, pause| Sound {
        id,
        name: draft.name.clone(),
        classname: draft.classname.clone(),
        url: draft.url.clone(),
        is_on: draft.is_on,
        place,
        rank: draft.rank,
        pause,
    };
    let (action, before, after) = if draft.id == 0 {
        let there = read(work.exec(format!("{SOUNDS} {SORTED} FOR UPDATE"), ())?)?;
        if there.len() >= MOST {
            work.rollback()?;
            return Ok(Err(PadRefusal::Full));
        }
        let last = there.iter().map(|sound| sound.place).max().unwrap_or(0);
        let (place, pause) = (last.wrapping_add(APART), draft.pause.max(0));
        let id = id_of(&work.exec_iter(
            "INSERT INTO soundboard_sounds \
             (name, classname, url, enabled, sort_order, min_rank, cooldown_seconds) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                &draft.name,
                classname,
                &draft.url,
                draft.is_on,
                place,
                draft.rank,
                pause,
            ),
        )?);
        ("create", None, after(id, place, pause))
    } else {
        let found: Option<Row> =
            work.exec_first(format!("{SOUNDS} WHERE id = ? FOR UPDATE"), (draft.id,))?;
        let Some(before) = found.map(sound).transpose()? else {
            work.rollback()?;
            return Ok(Err(PadRefusal::Unknown));
        };
        let pause = if draft.pause == SAME_PAUSE {
            before.pause
        } else {
            draft.pause
        };
        work.exec_drop(
            "UPDATE soundboard_sounds SET name = ?, classname = ?, url = ?, enabled = ?, min_rank = ?, \
             cooldown_seconds = ? WHERE id = ?",
            (
                &draft.name,
                classname,
                &draft.url,
                draft.is_on,
                draft.rank,
                pause,
                draft.id,
            ),
        )?;
        let action = match (before.is_on, draft.is_on) {
            (false, true) => "enable",
            (true, false) => "disable",
            _ => "update",
        };
        let after = after(before.id, before.place, pause);
        (action, Some(before), after)
    };
    let about = (staff, action, Some(after.id));
    let before = before.as_ref().map(Snapshot::of).map(|one| written(&one));
    write_down(&mut work, about, before, &written(&Snapshot::of(&after)))?;
    work.commit()?;
    Ok(Ok(after.id))
}

/// Has the pads be in this order, and writes down who wanted that.
pub(crate) fn order(conn: &mut Conn, staff: i32, ids: &[i32]) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let before = read(work.exec(format!("{SOUNDS} {SORTED} FOR UPDATE"), ())?)?;
    let mut place = 0_i32;
    for id in ids {
        place = place.saturating_add(APART);
        work.exec_drop(
            "UPDATE soundboard_sounds SET sort_order = ? WHERE id = ?",
            (place, id),
        )?;
    }
    let before: Vec<Snapshot<'_>> = before.iter().map(Snapshot::of).collect();
    let about = (staff, "reorder", None);
    write_down(&mut work, about, Some(written(&before)), &written(&ids))?;
    Ok(work.commit()?)
}

fn write_down(
    work: &mut Prepared<Transaction<'_>>,
    (staff, action, pad): (i32, &str, Option<i32>),
    before: Option<String>,
    after: &str,
) -> Result<(), StoreError> {
    Ok(work.exec_drop(
        "INSERT INTO logs_soundboard (staff_user_id, action, sound_id, before_snapshot, after_snapshot) \
         VALUES (?, ?, ?, ?, ?)",
        (staff, action, pad, before, after),
    )?)
}

/// A pad, as it is written down in the log.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot<'a> {
    id: i32,
    name: &'a str,
    classname: &'a str,
    url: &'a str,
    enabled: bool,
    sort_order: i32,
    min_rank: i32,
    cooldown_seconds: i32,
}

impl<'a> Snapshot<'a> {
    fn of(sound: &'a Sound) -> Self {
        Self {
            id: sound.id,
            name: &sound.name,
            classname: &sound.classname,
            url: &sound.url,
            enabled: sound.is_on,
            sort_order: sound.place,
            min_rank: sound.rank,
            cooldown_seconds: sound.pause,
        }
    }
}

/// Something as JSON, in which signs that mean something in a page are written by their numbers.
fn written(what: &impl Serialize) -> String {
    let signs = [
        ('<', "\\u003c"),
        ('>', "\\u003e"),
        ('&', "\\u0026"),
        ('=', "\\u003d"),
        ('\'', "\\u0027"),
        ('\u{2028}', "\\u2028"),
        ('\u{2029}', "\\u2029"),
    ];
    let text = serde_json::to_string(what).unwrap_or_default();
    signs
        .into_iter()
        .fold(text, |text, (sign, number)| text.replace(sign, number))
}

/// Writes down who may press pads in a room.
pub(crate) fn open(conn: &mut Conn, room: i32, openness: Pressers) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET soundboard_enabled = ? WHERE id = ?",
        (openness.number(), room),
    )?)
}

/// Writes down how loud somebody wants to hear pads.
pub(crate) fn set_volume(conn: &mut Conn, user: i32, volume: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET volume_soundboard = ? WHERE user_id = ?",
        (volume, user),
    )?)
}
