//! Everybody's bots, and what barkeepers have.

use mysql::prelude::Queryable;
use mysql::{PooledConn, Row, params};
use polaris_game::floor::{Direction, Position};
use polaris_game::furniture::Owner;
use polaris_game::room::bot::{Bot, BotId, Lodger, Patter, Serve, Trade};
use polaris_game::room::profile::Gender;
use polaris_persistence::Prepared;

use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// What follows each line a bot has to say.
const END_OF_LINE: char = '\r';

/// The bubble of a bot that has none of its own.
const BUBBLE: i32 = 31;

/// The room of a bot that is in none.
const NO_ROOM: i32 = 0;

/// Where a bot is that is nowhere on a floor.
const NOWHERE: Position = Position::new(u16::MAX, u16::MAX);

/// Bots, with the names of their owners. What they are to be of follows.
const BOTS: &str =
    "SELECT b.*, u.username AS owner_name FROM bots b JOIN users u ON u.id = b.user_id ";

/// The bots in a room.
pub(crate) fn in_room(conn: &mut Conn, room: i32) -> Result<Vec<Lodger>, StoreError> {
    let rows: Vec<Row> = conn.exec(format!("{BOTS} WHERE b.room_id = ? ORDER BY b.id"), (room,))?;
    lodgers(rows)
}

/// The bots somebody has that are in no room.
pub(crate) fn of_user(conn: &mut Conn, user: i32) -> Result<Vec<Bot>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        format!("{BOTS} WHERE b.user_id = ? AND b.room_id = 0 ORDER BY b.id"),
        (user,),
    )?;
    let lodgers = lodgers(rows)?;
    Ok(lodgers.into_iter().map(|lodger| lodger.bot).collect())
}

/// One bot, if there is such a one and the hotel knows what it does.
pub(crate) fn one<C: Queryable>(
    conn: &mut Prepared<C>,
    bot: i32,
) -> Result<Option<Bot>, StoreError> {
    let bots = lodgers(conn.exec(format!("{BOTS} WHERE b.id = ?"), (bot,))?)?;
    Ok(bots.into_iter().next().map(|lodger| lodger.bot))
}

/// Writes down that a bot is in no room, and what has been made of it.
pub(crate) fn put_away(conn: &mut Conn, bot: &Bot) -> Result<(), StoreError> {
    let nowhere = Lodger {
        bot: bot.clone(),
        position: Position::new(0, 0),
        height: 0.0,
        facing: Direction::North,
    };
    put(conn, NO_ROOM, &nowhere)
}

/// Writes down where in a room a bot is, and what has been made of it.
pub(crate) fn put(conn: &mut Conn, room: i32, lodger: &Lodger) -> Result<(), StoreError> {
    let bot = &lodger.bot;
    let switch = |is_on| if is_on { "1" } else { "0" };
    let lines: String = bot
        .patter
        .lines
        .iter()
        .flat_map(|line| line.chars().chain([END_OF_LINE]))
        .collect();
    Ok(conn.exec_drop(
        "UPDATE bots SET user_id = :owner, room_id = :room, name = :name, motto = :motto, \
             figure = :figure, gender = :gender, x = :x, y = :y, z = :z, rot = :facing, \
             dance = :dance, effect = :effect, bubble_id = :bubble, freeroam = :roams, \
             chat_lines = :lines, chat_auto = :is_spoken, chat_random = :is_shuffled, \
             chat_delay = :every \
         WHERE id = :id",
        params! {
            "id" => bot.id.get(),
            "owner" => bot.owner.id,
            "room" => room,
            "x" => lodger.position.x,
            "y" => lodger.position.y,
            "z" => lodger.height,
            "facing" => lodger.facing.rotation(),
            "name" => &bot.name,
            "motto" => &bot.motto,
            "figure" => &bot.figure,
            "gender" => match bot.gender {
                Gender::Male => "M",
                Gender::Female => "F",
            },
            "dance" => bot.dance,
            "effect" => bot.effect,
            "bubble" => bot.bubble,
            "roams" => switch(bot.roams),
            "lines" => lines,
            "is_spoken" => switch(bot.patter.is_spoken),
            "is_shuffled" => switch(bot.patter.is_shuffled),
            "every" => bot.patter.every,
        },
    )?)
}

/// Does away with bots, unless one is in a room.
pub(crate) fn delete(conn: &mut Conn, bots: &[BotId]) -> Result<(), StoreError> {
    for bot in bots {
        conn.exec_drop(
            "DELETE FROM bots WHERE id = ? AND room_id = 0",
            (bot.get(),),
        )?;
    }
    Ok(())
}

/// Everything barkeepers have, by each word there is for it.
pub(crate) fn serves(conn: &mut Conn) -> Result<Vec<Serve>, StoreError> {
    let rows: Vec<(String, i32)> =
        conn.exec("SELECT `keys`, item FROM bot_serves ORDER BY id", ())?;
    Ok(rows
        .iter()
        .flat_map(|(words, item)| words_of(words).map(|word| Serve { word, item: *item }))
        .collect())
}

/// What Frank says, as it is written down: to what, and what.
pub(crate) fn answers(conn: &mut Conn) -> Result<Vec<(String, String)>, StoreError> {
    Ok(conn.exec(
        "SELECT `keys`, responses FROM bot_chat_responses WHERE bot_type = 'frank' ORDER BY id",
        (),
    )?)
}

fn words_of(words: &str) -> impl Iterator<Item = String> {
    words
        .split(';')
        .map(|word| word.trim().to_lowercase())
        .filter(|word| !word.is_empty())
}

/// The bots of these rows. Those are left out that do what this hotel does not know.
fn lodgers(rows: Vec<Row>) -> Result<Vec<Lodger>, StoreError> {
    let lodgers = rows.into_iter().map(|row| lodger(&mut Columns(row)));
    lodgers.filter_map(Result::transpose).collect()
}

fn lodger(row: &mut Columns) -> Result<Option<Lodger>, StoreError> {
    let id = BotId::new(row.get("id")?);
    let kind: String = row.get("type")?;
    let Some(trade) = trade_of(&kind) else {
        tracing::warn!(%id, kind, "a bot is left out: nobody knows what it does");
        return Ok(None);
    };
    let (x, y): (i32, i32) = (row.get("x")?, row.get("y")?);
    let position = u16::try_from(x).ok().zip(u16::try_from(y).ok());
    Ok(Some(Lodger {
        bot: Bot {
            id,
            name: row.get("name")?,
            motto: row.get("motto")?,
            figure: row.get("figure")?,
            gender: if row.get::<String>("gender")? == "F" {
                Gender::Female
            } else {
                Gender::Male
            },
            owner: Owner {
                id: row.get("user_id")?,
                name: row.get::<String>("owner_name")?.into(),
            },
            trade,
            dance: row.get("dance")?,
            effect: row.get("effect")?,
            bubble: row.get_or("bubble_id", BUBBLE)?,
            roams: row.flag("freeroam")?,
            patter: Patter {
                lines: row
                    .get::<String>("chat_lines")?
                    .split(END_OF_LINE)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect(),
                is_spoken: row.flag("chat_auto")?,
                is_shuffled: row.flag("chat_random")?,
                every: u32::try_from(row.get::<i32>("chat_delay")?).unwrap_or(0),
            },
        },
        position: position.map_or(NOWHERE, |(x, y)| Position::new(x, y)),
        height: row.get("z")?,
        facing: Direction::from_rotation(row.get("rot")?),
    }))
}

/// What a bot of a kind does.
fn trade_of(kind: &str) -> Option<Trade> {
    match kind {
        "generic" => Some(Trade::None),
        "bartender" => Some(Trade::Barkeeper),
        "visitor_log" => Some(Trade::Doorman),
        "frank" => Some(Trade::Escort),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::words_of;

    #[test]
    fn a_thing_goes_by_each_of_its_words() {
        let words: Vec<String> = words_of("Cola; habbo cola;;").collect();
        assert_eq!(words, ["cola", "habbo cola"]);
        assert_eq!(words_of("").count(), 0);
    }
}
