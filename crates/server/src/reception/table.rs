//! The reception's questions, asked of the emulator's tables.

use mysql::{Transaction, TxOpts, params};
use polaris_persistence::Prepared;

use super::care::{Secret, Welcome};
use super::records::{
    Admission, Bar, Barred, Family, Holder, Newcomer, Objection, ReceptionRecords, Story, Template,
    Trait,
};
use crate::store::MySqlStore;
use crate::store::StoreError;

const HOLDER: &str = "SELECT id, username, password, `rank`, access_token_version FROM users";
/// What a database says of a table it does not have.
const NO_SUCH_TABLE: u16 = 1146;

type HolderRow = (i32, String, Option<String>, i32, i64);
type StoryRow = (i32, String, String, Option<String>, String, String);
type Work<'a> = Prepared<Transaction<'a>>;

fn holder((user, name, password, rank, version): HolderRow) -> Holder {
    Holder {
        user,
        name,
        password: Secret(password.unwrap_or_default()),
        rank,
        version,
    }
}

impl ReceptionRecords for MySqlStore {
    fn holder_named(&self, name: &str) -> Result<Option<Holder>, StoreError> {
        let mut conn = self.conn()?;
        let exact: Option<HolderRow> =
            conn.exec_first(format!("{HOLDER} WHERE username = ? LIMIT 1"), (name,))?;
        if let Some(exact) = exact {
            return Ok(Some(holder(exact)));
        }
        let mut others: Vec<HolderRow> = conn.exec(
            format!("{HOLDER} WHERE LOWER(username) = LOWER(?) LIMIT 2"),
            (name,),
        )?;
        let other = others.pop();
        Ok(other.filter(|_| others.is_empty()).map(holder))
    }

    fn holder(&self, user: i32) -> Result<Option<Holder>, StoreError> {
        let row: Option<HolderRow> = self
            .conn()?
            .exec_first(format!("{HOLDER} WHERE id = ? LIMIT 1"), (user,))?;
        Ok(row.map(holder))
    }

    fn ticket_holder(&self, ticket: &str) -> Result<Option<i32>, StoreError> {
        let holders: Vec<(i32, String)> = self.conn()?.exec(
            "SELECT id, auth_ticket FROM users WHERE auth_ticket = ? \
             AND (auth_ticket_expires_at IS NULL OR auth_ticket_expires_at >= NOW())",
            (ticket,),
        )?;
        // The column may compare without regard to case, and a ticket is a secret.
        let holder = holders.into_iter().find(|(_, held)| held == ticket);
        Ok(holder.map(|(user, _)| user))
    }

    fn bar(&self, who: Barred<'_>, now: i64) -> Result<Option<Bar>, StoreError> {
        let mut conn = self.conn()?;
        let bar: Option<(String, String, i64)> = match who {
            Barred::User(user) => conn.exec_first(
                "SELECT type, ban_reason, ban_expire FROM bans \
                 WHERE user_id = ? AND ban_expire >= ? AND type IN ('account', 'super') \
                 ORDER BY ban_expire DESC LIMIT 1",
                (user, now),
            )?,
            Barred::Address(address) => conn.exec_first(
                "SELECT type, ban_reason, ban_expire FROM bans \
                 WHERE ip = ? AND ban_expire >= ? AND type IN ('ip', 'super') \
                 ORDER BY ban_expire DESC LIMIT 1",
                (address, now),
            )?,
        };
        Ok(bar.map(|(kind, reason, until)| Bar {
            kind,
            reason,
            until,
        }))
    }

    fn admit(&self, admission: &Admission) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET auth_ticket = ?, auth_ticket_expires_at = FROM_UNIXTIME(?), \
             ip_current = ? WHERE id = ?",
            (
                &admission.ticket.0,
                admission.until,
                &admission.address,
                admission.user,
            ),
        )?)
    }

    fn leave(&self, user: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET auth_ticket = '', auth_ticket_expires_at = NULL, online = '0' \
             WHERE id = ?",
            (user,),
        )?)
    }

    fn call_in(&self, user: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET access_token_version = access_token_version + 1 WHERE id = ?",
            (user,),
        )?)
    }

    fn begin_family(
        &self,
        family: &str,
        user: i32,
        address: &str,
        (begins, until): (i64, i64),
    ) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO users_remember_families \
             (family_id, user_id, current_version, created_at, expires_at, revoked, last_ip) \
             VALUES (?, ?, 1, ?, ?, 0, ?)",
            (family, user, begins, until, address),
        )?)
    }

    fn family(&self, family: &str, user: i32) -> Result<Option<Family>, StoreError> {
        let row: Option<(i32, bool, i64)> = self.conn()?.exec_first(
            "SELECT current_version, revoked, expires_at FROM users_remember_families \
             WHERE family_id = ? AND user_id = ? LIMIT 1",
            (family, user),
        )?;
        Ok(row.map(|(version, is_over, until)| Family {
            version,
            is_over,
            until,
        }))
    }

    fn extend_family(
        &self,
        family: &str,
        version: i32,
        address: &str,
        until: i64,
    ) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let extended = conn.exec_iter(
            "UPDATE users_remember_families \
             SET current_version = current_version + 1, expires_at = ?, last_ip = ? \
             WHERE family_id = ? AND current_version = ? AND revoked = 0",
            (until, address, family, version),
        )?;
        Ok(extended.affected_rows() > 0)
    }

    fn end_family(&self, family: &str) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_remember_families SET revoked = 1 WHERE family_id = ?",
            (family,),
        )?)
    }

    fn is_taken(&self, what: Trait, value: &str) -> Result<bool, StoreError> {
        let question = match what {
            Trait::Name => "SELECT 1 FROM users WHERE username = ? LIMIT 1",
            Trait::Mail => "SELECT 1 FROM users WHERE mail = ? LIMIT 1",
        };
        let found: Option<i32> = self.conn()?.exec_first(question, (value,))?;
        Ok(found.is_some())
    }

    fn objection(
        &self,
        newcomer: &Newcomer,
        most: i64,
        is_full: bool,
    ) -> Result<Option<Objection>, StoreError> {
        let mut conn = self.conn()?;
        // A website may keep a list of what nobody can be called, and there need not be one.
        let forbidden: Result<Option<i32>, _> = conn.exec_first(
            "SELECT 1 FROM banned_usernames WHERE LOWER(username) = LOWER(?) LIMIT 1",
            (&newcomer.name,),
        );
        match forbidden {
            Ok(Some(_)) => return Ok(Some(Objection::Forbidden)),
            Err(mysql::Error::MySqlError(error)) if error.code == NO_SUCH_TABLE => {}
            forbidden => {
                forbidden?;
            }
        }
        if is_full {
            return Ok(Some(Objection::TooMany));
        }
        if most > 0 {
            let joined: Option<i64> = conn.exec_first(
                "SELECT COUNT(*) FROM users WHERE ip_register = ?",
                (&newcomer.address,),
            )?;
            if joined.unwrap_or(0) >= most {
                return Ok(Some(Objection::TooMany));
            }
        }
        let other: Option<(String, Option<String>)> = conn.exec_first(
            "SELECT username, mail FROM users \
             WHERE username = :name OR mail = :mail OR LOWER(username) = LOWER(:name) LIMIT 1",
            params! { "name" => &newcomer.name, "mail" => &newcomer.mail },
        )?;
        Ok(other.map(|(name, mail)| {
            let is_same = |one: &str, other: &str| one.to_lowercase() == other.to_lowercase();
            Objection::Taken {
                name: is_same(&name, &newcomer.name),
                mail: mail.is_some_and(|mail| is_same(&mail, &newcomer.mail)),
            }
        }))
    }

    fn join(&self, newcomer: &Newcomer, welcome: &Welcome) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let user = insert(&mut work, newcomer, welcome)?;
        for (kind, amount) in [(0, welcome.duckets), (5, welcome.diamonds)] {
            if amount > 0 {
                work.exec_drop(
                    "INSERT INTO users_currency (user_id, type, amount) VALUES (?, ?, ?) \
                     ON DUPLICATE KEY UPDATE amount = VALUES(amount)",
                    (user, kind, amount),
                )?;
            }
        }
        // They have chosen how they look and where they live, so nobody has to ask them.
        work.exec_drop(
            "INSERT IGNORE INTO users_first_login_setup (user_id, completed) VALUES (?, 1)",
            (user,),
        )?;
        if newcomer.template > 0 {
            furnish(&mut work, newcomer, user)?;
        }
        work.commit()?;
        Ok(user)
    }

    fn templates(&self) -> Result<Vec<Template>, StoreError> {
        let rows: Vec<(i32, String, String, String)> = self.conn()?.exec(
            "SELECT template_id, title, description, thumbnail FROM room_templates \
             WHERE enabled = '1' ORDER BY sort_order, template_id",
            (),
        )?;
        let template = |(id, title, description, thumbnail)| Template {
            id,
            title,
            description,
            thumbnail,
        };
        Ok(rows.into_iter().map(template).collect())
    }

    fn news(&self, most: i64) -> Result<Vec<Story>, StoreError> {
        let rows: Vec<StoryRow> = self.conn()?.exec(
            "SELECT id, title, body, image, link_text, link_url FROM ui_news \
             WHERE enabled = 1 ORDER BY sort_order, id DESC LIMIT ?",
            (most,),
        )?;
        let story = |(id, title, body, image, link_text, link_url)| Story {
            id,
            title,
            body,
            image,
            link_text,
            link_url,
        };
        Ok(rows.into_iter().map(story).collect())
    }
}

/// The number of what was put in.
fn number(id: Option<u64>) -> Result<i32, StoreError> {
    let number = id.and_then(|id| i32::try_from(id).ok());
    number.ok_or_else(|| StoreError::Column {
        column: "id",
        problem: "nothing was put in, or it has a number that is too large".to_owned(),
    })
}

fn insert(work: &mut Work<'_>, newcomer: &Newcomer, welcome: &Welcome) -> Result<i32, StoreError> {
    let inserted = work.exec_iter(
        "INSERT INTO users (username, password, mail, account_created, ip_register, ip_current, \
             last_online, last_login, motto, look, gender, credits, `rank`, home_room, machine_id, \
             auth_ticket, online) \
         VALUES (:name, :password, :mail, :at, :address, :address, :at, :at, :motto, :look, :gender, \
             :credits, 1, 0, '', '', '0')",
        params! {
            "name" => &newcomer.name,
            "password" => &newcomer.password.0,
            "mail" => &newcomer.mail,
            "at" => newcomer.at,
            "address" => &newcomer.address,
            "motto" => &welcome.motto,
            "look" => &newcomer.look,
            "gender" => &newcomer.gender,
            "credits" => welcome.credits,
        },
    )?;
    number(inserted.last_insert_id())
}

/// Gives somebody a room like the one they chose, and has them live there. When there is no such room
/// they have none.
fn furnish(work: &mut Work<'_>, newcomer: &Newcomer, user: i32) -> Result<(), StoreError> {
    let template = newcomer.template;
    let shape: Option<(String, String, i32, i32, i32)> = work.exec_first(
        "SELECT override_model, heightmap, door_x, door_y, door_dir FROM room_templates \
         WHERE template_id = ? AND enabled = '1' LIMIT 1",
        (template,),
    )?;
    let Some((has_own_shape, heightmap, x, y, direction)) = shape else {
        tracing::warn!(
            template,
            user,
            "somebody wants to begin with a room that is not there"
        );
        return Ok(());
    };
    let inserted = work.exec_iter(
        "INSERT INTO rooms (owner_id, owner_name, name, description, model, password, state, \
             users_max, category, paper_floor, paper_wall, paper_landscape, thickness_wall, \
             thickness_floor, moodlight_data, override_model, trade_mode) \
         SELECT ?, ?, name, room_description, model, password, state, users_max, category, \
             paper_floor, paper_wall, paper_landscape, thickness_wall, thickness_floor, \
             moodlight_data, override_model, trade_mode \
         FROM room_templates WHERE template_id = ?",
        (user, &newcomer.name, template),
    )?;
    let room = number(inserted.last_insert_id())?;
    drop(inserted);
    if has_own_shape == "1" && !heightmap.is_empty() {
        let shape = format!("custom_{room}");
        work.exec_drop(
            "INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) \
             VALUES (?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE name = VALUES(name), \
             door_x = VALUES(door_x), door_y = VALUES(door_y), door_dir = VALUES(door_dir), \
             heightmap = VALUES(heightmap)",
            (room, &shape, x, y, direction, heightmap),
        )?;
        work.exec_drop("UPDATE rooms SET model = ? WHERE id = ?", (shape, room))?;
    }
    // Not the box that lets others in from outside: whoever made the room would have its key.
    work.exec_drop(
        "INSERT INTO items (user_id, room_id, item_id, wall_pos, x, y, z, rot, extra_data, \
             wired_data, limited_data, guild_id) \
         SELECT ?, ?, item_id, COALESCE(wall_pos, ''), x, y, z, rot, COALESCE(extra_data, ''), \
             COALESCE(wired_data, ''), '0:0', 0 \
         FROM room_templates_items WHERE template_id = ? AND item_id NOT IN \
             (SELECT id FROM items_base WHERE interaction_type = 'wf_xtra_var_web_api' \
              OR item_name = 'wf_xtra_var_web_api')",
        (user, room, template),
    )?;
    Ok(work.exec_drop("UPDATE users SET home_room = ? WHERE id = ?", (room, user))?)
}
