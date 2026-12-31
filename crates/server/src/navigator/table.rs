//! Rooms as they are listed, how the hotel sorts them, and how people have their navigator.

use mysql::{Row, Value};
use octane_persistence::{PooledConn, Prepared};

use super::{
    Category, Directory, Event, Field, Lifted, ListMode, ListedGroup, Listing, Personal,
    PublicCategory, Saved, Search, Seeker, Shelf, Shown, Window,
};
use crate::room::Access;
use crate::room::estate::table as estate;
use crate::room::table::tags_of;
use crate::store::{Columns, StoreError, escaped};

type Conn = Prepared<PooledConn>;

/// For how long a visit to a room is remembered here: three days.
const VISITS_KEPT: i64 = 259_200;
/// The searches everybody has to begin with.
const FIRST: [&str; 3] = ["official-root", "my", "favorites"];

/// The rooms, with the group each belongs to and what is on in it. The one value is the time.
const LISTINGS: &str = "SELECT r.id, r.name, r.description, r.owner_id, r.owner_name, r.state, \
     r.users_max, r.score, r.category, r.tags, r.is_public, r.guild_id, \
     g.id AS group_id, g.name AS group_name, g.badge AS group_badge, \
     p.title AS event_title, p.description AS event_text, p.end_timestamp AS event_until \
     FROM rooms r \
     LEFT JOIN guilds g ON g.id = r.guild_id \
     LEFT JOIN room_promotions p ON p.room_id = r.id AND p.end_timestamp > ?";

/// Whether somebody has rights in a room, given their number twice.
const HAS_RIGHTS: &str = "(r.owner_id = ? OR EXISTS( \
     SELECT 1 FROM room_rights WHERE room_rights.room_id = r.id AND room_rights.user_id = ?))";

/// A statement that is not finished, and its values so far.
struct Statement {
    sql: String,
    values: Vec<Value>,
}

impl Statement {
    /// The rooms, as they are at this time.
    fn listings(now: i64) -> Self {
        Self {
            sql: LISTINGS.to_owned(),
            values: vec![now.into()],
        }
    }

    fn with(mut self, sql: &str, values: impl IntoIterator<Item = Value>) -> Self {
        self.sql.push(' ');
        self.sql.push_str(sql);
        self.values.extend(values);
        self
    }

    /// Goes on with a list of numbers between brackets.
    ///
    /// A connection keeps the statements it has prepared, and one with another number of values is
    /// another statement. So the last number is given a few times more, up to a power of two.
    fn with_list(mut self, numbers: &[i32]) -> Self {
        let Some(&last) = numbers.last() else {
            return self.with("(NULL)", []);
        };
        let length = numbers.len().next_power_of_two();
        let numbers = numbers.iter().copied().chain(std::iter::repeat(last));
        self.values.extend(numbers.take(length).map(Value::from));
        let marks = vec!["?"; length].join(", ");
        self.with(&format!("({marks})"), [])
    }

    fn fetch(self, conn: &mut Conn, seeker: &Seeker) -> Result<Vec<Listing>, StoreError> {
        let rows: Vec<Row> = conn.exec(self.sql, self.values)?;
        rows.into_iter()
            .map(|row| listing(&mut Columns(row), seeker))
            .collect()
    }
}

/// The rooms on a shelf, for somebody.
pub(crate) fn shelf(
    conn: &mut Conn,
    which: &Shelf,
    seeker: &Seeker,
) -> Result<Vec<Listing>, StoreError> {
    let rooms = Statement::listings(seeker.now);
    let user = || Value::from(seeker.user);
    let crowded = || -> Vec<i32> { seeker.crowds.keys().copied().collect() };
    let rooms = match which {
        Shelf::AtHand => rooms
            .with(
                "JOIN ( \
                     SELECT id FROM rooms WHERE is_public = '1' \
                     UNION SELECT room_id FROM room_promotions WHERE end_timestamp > ? \
                     UNION SELECT own.id FROM users u JOIN rooms own ON own.owner_id = u.id \
                         WHERE u.online = '1' \
                     UNION SELECT id FROM rooms WHERE id IN",
                [seeker.now.into()],
            )
            .with_list(&crowded())
            .with(") hand ON hand.id = r.id", []),
        Shelf::Crowded => rooms.with("WHERE r.id IN", []).with_list(&crowded()),
        Shelf::These(these) => rooms.with("WHERE r.id IN", []).with_list(these),
        Shelf::OfPeople(who) => rooms.with("WHERE r.owner_id IN", []).with_list(who),
        Shelf::NewestOf(owner) => rooms.with(
            "WHERE r.owner_name = ? ORDER BY r.id DESC LIMIT 25",
            [owner.into()],
        ),
        Shelf::Newest { text, of_groups } => rooms.with(
            "WHERE r.name LIKE ? AND (NOT ? OR r.guild_id <> 0) ORDER BY r.id DESC LIMIT 25",
            [anywhere(text).into(), (*of_groups).into()],
        ),
        Shelf::Called(name) => rooms.with(
            "WHERE r.name = ? AND r.state <> 'invisible' ORDER BY r.id LIMIT 1",
            [name.into()],
        ),
        Shelf::Public => rooms.with("WHERE r.is_public = '1'", []),
        Shelf::WithEvents => rooms.with("WHERE p.room_id IS NOT NULL", []),
        Shelf::Own => rooms.with("WHERE r.owner_id = ?", [user()]),
        Shelf::Favourites => rooms
            .with(
                "JOIN users_favorite_rooms f ON f.room_id = r.id AND f.user_id = ? \
                 WHERE (r.state <> 'invisible' OR ? OR r.id = ? OR",
                [
                    user(),
                    seeker.owns_any.into(),
                    seeker.at_home_in.unwrap_or(0).into(),
                ],
            )
            .with(HAS_RIGHTS, [user(), user()])
            .with(")", []),
        Shelf::Visited(most) => rooms.with(
            "JOIN (SELECT room_id, MAX(timestamp) AS last_came FROM room_enter_log \
                 WHERE user_id = ? AND timestamp >= ? GROUP BY room_id) v ON v.room_id = r.id \
             WHERE r.owner_id <> ? ORDER BY v.last_came DESC, r.id LIMIT ?",
            [
                user(),
                seeker.now.saturating_sub(VISITS_KEPT).into(),
                user(),
                most.into(),
            ],
        ),
        // Which are the busiest is not known here, so all of them are read and most left out.
        Shelf::OfGroups => {
            let rooms = rooms.with(
                "JOIN guilds_members m ON m.guild_id = r.guild_id \
                 WHERE m.user_id = ? AND m.level_id <> 3",
                [user()],
            );
            return Ok(super::top(rooms.fetch(conn, seeker)?, MOST_LISTED));
        }
        Shelf::WithRights => rooms.with(
            "JOIN room_rights own ON own.room_id = r.id WHERE own.user_id = ? \
             ORDER BY r.id DESC LIMIT 30",
            [user()],
        ),
        Shelf::WithFriends => {
            let there = rooms_of_friends(conn, seeker)?;
            let rooms = rooms
                .with("WHERE r.id IN", [])
                .with_list(&there)
                .with(
                    "AND (? OR r.id = ? OR",
                    [
                        seeker.owns_any.into(),
                        seeker.at_home_in.unwrap_or(0).into(),
                    ],
                )
                .with(HAS_RIGHTS, [user(), user()])
                .with(")", []);
            return Ok(super::top(rooms.fetch(conn, seeker)?, MOST_LISTED));
        }
        Shelf::BestLiked { with_hidden } => rooms.with(
            "WHERE (? OR r.state <> 'invisible') ORDER BY r.score DESC, r.id LIMIT 25",
            [(*with_hidden).into()],
        ),
        Shelf::Found {
            search,
            with_hidden,
            category,
            limit,
        } => found(rooms, search, *with_hidden, *category, *limit),
    };
    rooms.fetch(conn, seeker)
}

/// How many rooms of groups or with friends in them are listed.
const MOST_LISTED: usize = 25;

/// The rooms somebody's friends are in.
fn rooms_of_friends(conn: &mut Conn, seeker: &Seeker) -> Result<Vec<i32>, StoreError> {
    let friends: Vec<i32> = conn.exec(
        "SELECT user_two_id FROM messenger_friendships WHERE user_one_id = ? \
         UNION SELECT user_one_id FROM messenger_friendships WHERE user_two_id = ?",
        (seeker.user, seeker.user),
    )?;
    let mut rooms: Vec<i32> = friends
        .iter()
        .filter_map(|friend| seeker.whereabouts.get(friend).copied())
        .collect();
    rooms.sort_unstable();
    rooms.dedup();
    Ok(rooms)
}

const OWNER: &str = "r.owner_id = (SELECT users.id FROM users WHERE users.username = ? LIMIT 1)";
const NAME: &str = "r.name REGEXP ?";
const TAG: &str = "CONCAT(';', r.tags, ';') LIKE ?";

/// What a text finds. [`Search::finds`] has the same rules.
fn found(
    rooms: Statement,
    search: &Search,
    with_hidden: bool,
    category: Option<i32>,
    limit: usize,
) -> Statement {
    let text = search.text.as_str();
    let rooms = rooms.with("WHERE (", []);
    let rooms = match search.field {
        Field::Anything => rooms.with(
            &format!("{OWNER} OR {NAME} OR {TAG}"),
            [text.into(), word_start(text).into(), whole_tag(text).into()],
        ),
        Field::Owner => rooms.with(OWNER, [text.into()]),
        Field::Name => rooms.with(NAME, [word_start(text).into()]),
        Field::Tag => rooms.with(TAG, [whole_tag(text).into()]),
        Field::Group => rooms.with("g.name REGEXP ?", [word_start(text).into()]),
        Field::Description => rooms.with("r.description LIKE ?", [anywhere(text).into()]),
        Field::Event => rooms.with(
            "CONCAT(p.title, ' ', p.description) LIKE ?",
            [anywhere(text).into()],
        ),
    };
    let mut rooms = rooms.with(")", []);
    if !with_hidden {
        rooms = rooms.with("AND r.state <> 'invisible'", []);
    }
    if let Some(category) = category {
        rooms = rooms.with("AND r.category = ?", [category.into()]);
    }
    rooms = rooms.with("ORDER BY", []);
    if search.field == Field::Anything {
        rooms = rooms.with(&format!("({OWNER}) DESC,"), [text.into()]);
    }
    rooms.with("r.users DESC, r.id LIMIT ?", [limit.into()])
}

/// A pattern for a word that begins with this, in small letters or capitals. Whatever could mean
/// something in a pattern only stands for itself.
fn word_start(text: &str) -> String {
    let mut pattern = "(?i)(^|[^[:alnum:]])".to_owned();
    for char in text.chars() {
        if char.is_ascii() && !char.is_ascii_alphanumeric() {
            pattern.push('\\');
        }
        pattern.push(char);
    }
    pattern
}

/// A pattern for this as a whole tag in `;a;b;`.
fn whole_tag(text: &str) -> String {
    format!("%;{};%", escaped(text))
}

/// A pattern for this anywhere.
fn anywhere(text: &str) -> String {
    format!("%{}%", escaped(text))
}

fn listing(row: &mut Columns, seeker: &Seeker) -> Result<Listing, StoreError> {
    let id = row.get("id")?;
    let access: String = row.get("state")?;
    let tags: String = row.get("tags")?;
    let group = if row.get::<i32>("guild_id")? > 0 {
        Some(ListedGroup {
            id: row.get_or("group_id", 0)?,
            name: row.get_or("group_name", String::new())?,
            badge: row.get_or("group_badge", String::new())?,
        })
    } else {
        None
    };
    let event = match row.get::<Option<i64>>("event_until")? {
        Some(until) => Some(Event {
            title: row.get("event_title")?,
            description: row.get("event_text")?,
            until,
        }),
        None => None,
    };
    Ok(Listing {
        id,
        name: row.get("name")?,
        description: row.get("description")?,
        owner_id: row.get("owner_id")?,
        owner_name: row.get("owner_name")?,
        access: Access::from_name(&access).ok_or_else(|| StoreError::Column {
            column: "state",
            problem: format!("{access:?} is no state of a room"),
        })?,
        people: seeker.crowds.get(&id).copied().unwrap_or(0),
        max_users: row.get("users_max")?,
        score: row.get("score")?,
        category: row.get("category")?,
        tags: tags_of(&tags),
        is_public: row.flag("is_public")?,
        group,
        event,
    })
}

/// One of these rooms that somebody may just walk into, by chance: it is open, nothing keeps them out,
/// and it is the hotel's own or in one of these categories.
pub(crate) fn welcoming(
    conn: &mut Conn,
    rooms: &[i32],
    categories: &[i32],
    user: i32,
    now: i64,
) -> Result<Option<i32>, StoreError> {
    let statement = Statement {
        sql: "SELECT r.id FROM rooms r WHERE r.id IN".to_owned(),
        values: Vec::new(),
    }
    .with_list(rooms)
    .with(
        "AND r.state = 'open' AND r.builders_club_trial_locked = 0 \
         AND NOT EXISTS (SELECT 1 FROM room_bans \
             WHERE room_bans.room_id = r.id AND room_bans.user_id = ? AND room_bans.ends > ?) \
         AND (r.is_public = '1' OR r.category IN",
        [user.into(), now.into()],
    )
    .with_list(categories)
    .with(") ORDER BY RAND() LIMIT 1", []);
    Ok(conn.exec_first(statement.sql, statement.values)?)
}

/// How the hotel sorts its rooms.
pub(crate) fn directory(conn: &mut Conn) -> Result<Directory, StoreError> {
    let categories: Vec<Row> = conn.exec(
        "SELECT id, min_rank, caption, caption_save, max_user_count, order_num \
         FROM navigator_flatcats ORDER BY id",
        (),
    )?;
    let categories = categories.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Category {
            id: row.get("id")?,
            min_rank: row.get("min_rank")?,
            caption: row.get("caption")?,
            saved_as: row.get("caption_save")?,
            max_users: row.get("max_user_count")?,
            order: row.get("order_num")?,
        })
    });

    let on_show: Vec<(i32, i32)> = conn.exec(
        "SELECT public_cat_id, room_id FROM navigator_publics WHERE visible = '1'",
        (),
    )?;
    let publics: Vec<Row> = conn.exec(
        "SELECT id, name, image, order_num FROM navigator_publiccats \
         WHERE visible = '1' ORDER BY id",
        (),
    )?;
    let publics = publics.into_iter().map(|row| {
        let mut row = Columns(row);
        let id = row.get("id")?;
        Ok(PublicCategory {
            id,
            name: row.get("name")?,
            mode: if row.flag("image")? {
                ListMode::Thumbnails
            } else {
                ListMode::List
            },
            order: row.get("order_num")?,
            rooms: on_show
                .iter()
                .filter(|(category, _)| *category == id)
                .map(|&(_, room)| room)
                .collect(),
        })
    });

    let lifted: Vec<(i32, i32, String, String)> = conn.exec(
        "SELECT l.room_id, l.area_id, l.image, IF(l.caption = '', r.name, l.caption) \
         FROM navigator_lifted_rooms l JOIN rooms r ON r.id = l.room_id \
         WHERE l.visible = '1' ORDER BY l.order_num, l.id",
        (),
    )?;
    Ok(Directory {
        plans: estate::plans(conn)?,
        categories: categories.collect::<Result<_, StoreError>>()?,
        publics: publics.collect::<Result<_, StoreError>>()?,
        lifted: lifted
            .into_iter()
            .map(|(room, area, image, caption)| Lifted {
                room,
                area,
                image,
                caption,
            })
            .collect(),
        picks: conn.exec(
            "SELECT id FROM rooms WHERE is_staff_picked = '1' ORDER BY id",
            (),
        )?,
    })
}

/// How somebody has their navigator.
pub(crate) fn personal(conn: &mut Conn, user: i32) -> Result<Personal, StoreError> {
    let window: Option<Row> = conn.exec_first(
        "SELECT x, y, width, height, open_searches FROM user_window_settings \
         WHERE user_id = ? LIMIT 1",
        (user,),
    )?;
    let window = match window.map(Columns) {
        Some(mut row) => Window {
            x: row.get("x")?,
            y: row.get("y")?,
            width: row.get("width")?,
            height: row.get("height")?,
            shows_searches: row.flag("open_searches")?,
        },
        None => Window::default(),
    };
    let blocks: Vec<(String, String, String)> = conn.exec(
        "SELECT caption, list_type, display FROM users_navigator_settings WHERE user_id = ?",
        (user,),
    )?;
    let searches: Vec<(i32, String, Option<String>)> = conn.exec(
        "SELECT id, search_code, filter FROM users_saved_searches WHERE user_id = ? ORDER BY id",
        (user,),
    )?;
    let has_first: Option<Option<bool>> = conn.exec_first(
        "SELECT has_gotten_default_saved_searches FROM users_settings WHERE user_id = ? LIMIT 1",
        (user,),
    )?;
    Ok(Personal {
        lacks_first: has_first.is_some_and(|has| has != Some(true)),
        window,
        blocks: blocks
            .into_iter()
            .map(|(block, mode, display)| {
                let shown = Shown {
                    mode: if mode == "thumbnails" {
                        ListMode::Thumbnails
                    } else {
                        ListMode::List
                    },
                    is_closed: display == "collapsed",
                };
                (block, shown)
            })
            .collect(),
        searches: searches
            .into_iter()
            .map(|(id, view, text)| Saved {
                id,
                view,
                text: text.unwrap_or_default(),
            })
            .collect(),
    })
}

/// Writes down where somebody has the window.
pub(crate) fn keep_window(conn: &mut Conn, user: i32, window: &Window) -> Result<(), StoreError> {
    let &Window {
        x,
        y,
        width,
        height,
        shows_searches,
    } = window;
    let shows_searches = if shows_searches { "1" } else { "0" };
    conn.exec_drop(
        "UPDATE user_window_settings SET x = ?, y = ?, width = ?, height = ?, open_searches = ? \
         WHERE user_id = ?",
        (x, y, width, height, shows_searches, user),
    )?;
    // Nothing in the table keeps somebody from having two rows.
    Ok(conn.exec_drop(
        "INSERT INTO user_window_settings (user_id, x, y, width, height, open_searches) \
         SELECT ?, ?, ?, ?, ?, ? FROM DUAL \
         WHERE NOT EXISTS (SELECT 1 FROM user_window_settings WHERE user_id = ?)",
        (user, x, y, width, height, shows_searches, user),
    )?)
}

/// Writes down how somebody has a block.
pub(crate) fn keep_block(
    conn: &mut Conn,
    user: i32,
    block: &str,
    shown: Shown,
) -> Result<(), StoreError> {
    let mode = match shown.mode {
        ListMode::List => "list",
        ListMode::Thumbnails | ListMode::OnlyThumbnails => "thumbnails",
    };
    let display = if shown.is_closed {
        "collapsed"
    } else {
        "visible"
    };
    Ok(conn.exec_drop(
        "INSERT INTO users_navigator_settings (user_id, caption, list_type, display) \
         VALUES (?, ?, ?, ?) ON DUPLICATE KEY UPDATE list_type = ?, display = ?",
        (user, block, mode, display, mode, display),
    )?)
}

/// Writes down a search somebody keeps, and gives back its number.
pub(crate) fn keep_search(
    conn: &mut Conn,
    user: i32,
    view: &str,
    text: &str,
) -> Result<i32, StoreError> {
    let id = conn
        .exec_iter(
            "INSERT INTO users_saved_searches (search_code, filter, user_id) VALUES (?, ?, ?)",
            (view, text, user),
        )?
        .last_insert_id();
    id.and_then(|id| i32::try_from(id).ok())
        .ok_or_else(|| StoreError::Column {
            column: "id",
            problem: "a search has no number".to_owned(),
        })
}

/// Gives somebody the searches everybody has to begin with, and writes down that they have had them.
pub(crate) fn give_first_searches(conn: &mut Conn, user: i32) -> Result<Vec<Saved>, StoreError> {
    conn.exec_drop(
        "UPDATE users_settings SET has_gotten_default_saved_searches = 1 WHERE user_id = ?",
        (user,),
    )?;
    let given = FIRST.iter().map(|&view| {
        Ok(Saved {
            id: keep_search(conn, user, view, "")?,
            view: view.to_owned(),
            text: String::new(),
        })
    });
    given.collect()
}

/// Forgets a search of somebody's.
pub(crate) fn forget_search(conn: &mut Conn, user: i32, search: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM users_saved_searches WHERE id = ? AND user_id = ?",
        (search, user),
    )?)
}

#[cfg(test)]
mod tests {
    use super::{anywhere, whole_tag, word_start};

    #[test]
    fn whatever_somebody_types_only_stands_for_itself() {
        assert_eq!(word_start("a.b(é"), r"(?i)(^|[^[:alnum:]])a\.b\(é");
        assert_eq!(whole_tag("50%_\\"), r"%;50\%\_\\;%");
        assert_eq!(anywhere("a"), "%a%");
    }
}
