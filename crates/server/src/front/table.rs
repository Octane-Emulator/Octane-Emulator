//! The front of the hotel, in the database.

use std::collections::HashMap;

use mysql::prelude::Queryable;
use mysql::{Row, TxOpts, params};
use octane_persistence::Prepared;

use super::config::{Featured, counted, kept, timed};
use super::records::{Ballot, FrontRecords};
use super::{Choices, Countdown, Face, Fame, News, PLACES, Scene, Slot, View, Winner, ranked};
use crate::pet::Fauna;
use crate::purse::Verdict;
use crate::purse::table::book_within;
use crate::shop::{Receipt, till};
use crate::store::{Columns, MySqlStore, StoreError};

/// The people who are to be seen, for each way to choose them.
const fn people_asked(fame: Fame) -> &'static str {
    match fame {
        Fame::Newest => {
            "SELECT id, username, look, gender FROM users \
             WHERE :kind IS NOT NULL ORDER BY account_created DESC, id DESC LIMIT 10"
        }
        Fame::Present => {
            "SELECT u.id, u.username, u.look, u.gender FROM users u \
             INNER JOIN users_settings s ON s.user_id = u.id \
             WHERE :kind IS NOT NULL ORDER BY s.online_time DESC, u.id DESC LIMIT 10"
        }
        Fame::Achieving => {
            "SELECT u.id, u.username, u.look, u.gender FROM users u \
             INNER JOIN users_settings s ON s.user_id = u.id \
             WHERE :kind IS NOT NULL ORDER BY s.achievement_score DESC, u.id DESC LIMIT 10"
        }
        Fame::Rich => {
            "SELECT u.id, u.username, u.look, u.gender FROM users u \
             INNER JOIN users_currency c ON c.user_id = u.id \
             WHERE c.type = :kind ORDER BY c.amount DESC, u.id DESC LIMIT 10"
        }
    }
}

fn face(row: Row) -> Result<Face, StoreError> {
    let mut row = Columns(row);
    Ok(Face {
        id: row.get("id")?,
        name: row.get_or("username", String::new())?,
        figure: row.get_or("look", String::new())?,
        gender: row.get_or("gender", String::new())?,
    })
}

fn scene<C: Queryable>(conn: &mut Prepared<C>) -> Result<Scene, StoreError> {
    let row: Option<Row> = conn.exec_first("SELECT background_url, left_url, right_url, drape_url, left_x, left_y, right_x, right_y, \
             drape_x, drape_y, hall_of_fame_x, hall_of_fame_y, hall_of_fame_enabled, hall_of_fame_mode, \
             hall_of_fame_currency_type, background_under_toolbar, christmas_enabled \
         FROM hotelview_landing_settings WHERE id = 1", ())?;
    let Some(row) = row else {
        return Ok(Scene::default());
    };
    let mut row = Columns(row);
    let mut picture = |column| row.get_or(column, String::new());
    let pictures = [
        picture("background_url")?,
        picture("left_url")?,
        picture("right_url")?,
        picture("drape_url")?,
    ];
    let mut scene = Scene {
        pictures,
        places: [
            row.get("left_x")?,
            row.get("left_y")?,
            row.get("right_x")?,
            row.get("right_y")?,
            row.get("drape_x")?,
            row.get("drape_y")?,
            row.get("hall_of_fame_x")?,
            row.get("hall_of_fame_y")?,
        ],
        shows_people: row.flag("hall_of_fame_enabled")?,
        fame: Fame::called(&row.get_or("hall_of_fame_mode", String::new())?),
        currency: row.get::<i32>("hall_of_fame_currency_type")?.max(0),
        people: Vec::new(),
        is_under_bar: row.flag("background_under_toolbar")?,
        is_festive: row.flag("christmas_enabled")?,
    };
    if scene.shows_people {
        let kind = scene.currency;
        let rows: Vec<Row> = conn.exec(people_asked(scene.fame), params! { kind })?;
        scene.people = rows.into_iter().map(face).collect::<Result<_, _>>()?;
    }
    Ok(scene)
}

fn slot(row: Row) -> Result<Slot, StoreError> {
    let mut row = Columns(row);
    Ok(Slot {
        id: row.get("id")?,
        is_on: row.flag("enabled")?,
        kind: row.get_or("type", String::new())?,
        title: row.get_or("title", String::new())?,
        text: row.get_or("body", String::new())?,
        picture: row.get_or("image_url", String::new())?,
        button: row.get_or("button_text", String::new())?,
        link: row.get_or("link", String::new())?,
        progress: row.get("progress")?,
        progress_text: row.get_or("progress_label", String::new())?,
        config: row.get_or("config_json", String::new())?,
    })
}

impl FrontRecords for MySqlStore {
    fn front_view(&self, countdown: &Countdown) -> Result<View, StoreError> {
        let mut conn = self.conn()?;
        let scene = scene(&mut conn)?;
        let counts: Vec<(i32, i32, i32)> = conn.exec(
            "SELECT slot_id, option_id, COUNT(*) FROM hotelview_landing_votes GROUP BY slot_id, option_id", ())?;
        let featured: Vec<(i32, i32, Option<String>, i32)> = conn.exec(
            "SELECT slot_id, expire_timestamp, page_name, page_id FROM catalog_featured_pages",
            (),
        )?;
        let featured: HashMap<i32, Featured> = featured
            .into_iter()
            .map(|(slot, until, name, page)| {
                let name = name.unwrap_or_default();
                (slot, Featured { until, name, page })
            })
            .collect();
        let rows: Vec<Row> = conn.exec(
            "SELECT id, enabled, type, title, body, image_url, button_text, link, progress, progress_label, \
                 config_json \
             FROM hotelview_landing_slots ORDER BY id", ())?;
        let mut slots = Vec::with_capacity(rows.len());
        for row in rows {
            let mut slot = slot(row)?;
            if slot.id > *PLACES.end() {
                continue;
            }
            let chosen = counts.iter().filter(|(of, ..)| *of == slot.id);
            let chosen = chosen.map(|&(_, option, count)| (option, count)).collect();
            slot.config = timed(
                &slot.kind,
                counted(&slot.config, chosen),
                countdown,
                &featured,
            );
            slots.push(slot);
        }
        Ok(View { scene, slots })
    }

    fn winners(&self, question: &str) -> Result<Vec<Winner>, StoreError> {
        // A new hotel asks nothing, and then nobody has.
        if question.trim().is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<Row> = self.conn()?.exec(question, ())?;
        let winners = rows.into_iter().map(|row| {
            let mut row = Columns(row);
            Ok(Winner {
                id: row.get("id")?,
                name: row.get_or("username", String::new())?,
                figure: row.get_or("look", String::new())?,
                rank: 0,
                points: row.get("hof_points")?,
            })
        });
        Ok(ranked(winners.collect::<Result<_, StoreError>>()?))
    }

    fn front_news(&self) -> Result<Vec<News>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT id, title, text, button_text, button_type, button_link, image FROM hotelview_news \
             ORDER BY id DESC LIMIT 10", ())?;
        rows.into_iter()
            .map(|row| {
                let mut row = Columns(row);
                Ok(News {
                    id: row.get("id")?,
                    title: row.get("title")?,
                    text: row.get("text")?,
                    button: row.get("button_text")?,
                    is_inside: row.get::<String>("button_type")? == "client",
                    link: row.get("button_link")?,
                    picture: row.get("image")?,
                })
            })
            .collect()
    }

    fn front_choices(&self, user: Option<i32>) -> Result<HashMap<i32, Choices>, StoreError> {
        let rows: Vec<(i32, i32, i32)> = self.conn()?.exec(
            "SELECT user_id, slot_id, option_id FROM hotelview_landing_votes \
             WHERE :user IS NULL OR user_id = :user",
            params! { user },
        )?;
        let mut choices: HashMap<i32, Choices> = HashMap::new();
        for (user, slot, option) in rows {
            choices.entry(user).or_default().insert(slot, option);
        }
        Ok(choices)
    }

    fn arrange_slot(&self, slot: &Slot) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE hotelview_landing_slots SET enabled = :is_on, type = :kind, title = :title, body = :text, \
                 image_url = :picture, button_text = :button, link = :link, progress = :progress, \
                 progress_label = :progress_text, config_json = :config WHERE id = :id",
            params! {
                "is_on" => slot.is_on,
                "kind" => &slot.kind,
                "title" => &slot.title,
                "text" => &slot.text,
                "picture" => &slot.picture,
                "button" => &slot.button,
                "link" => &slot.link,
                "progress" => slot.progress.clamp(0, 100),
                "progress_text" => &slot.progress_text,
                "config" => kept(&slot.config),
                "id" => slot.id,
            },
        )?;
        let there: Option<i32> = conn.exec_first(
            "SELECT id FROM hotelview_landing_slots WHERE id = ?",
            (slot.id,),
        )?;
        Ok(there.is_some())
    }

    fn arrange_scene(&self, scene: &Scene) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let [background, left, right, drape] = &scene.pictures;
        let [
            left_x,
            left_y,
            right_x,
            right_y,
            drape_x,
            drape_y,
            fame_x,
            fame_y,
        ] = scene.places;
        conn.exec_drop(
            "UPDATE hotelview_landing_settings SET background_url = :background, left_url = :left, \
                 right_url = :right, drape_url = :drape, left_x = :left_x, left_y = :left_y, \
                 right_x = :right_x, right_y = :right_y, drape_x = :drape_x, drape_y = :drape_y, \
                 hall_of_fame_x = :fame_x, hall_of_fame_y = :fame_y, hall_of_fame_enabled = :shows, \
                 hall_of_fame_mode = :fame, hall_of_fame_currency_type = :currency, \
                 background_under_toolbar = :under, christmas_enabled = :festive WHERE id = 1",
            params! {
                background, left, right, drape,
                left_x, left_y, right_x, right_y, drape_x, drape_y, fame_x, fame_y,
                "shows" => scene.shows_people,
                "fame" => scene.fame.name(),
                "currency" => scene.currency.max(0),
                "under" => scene.is_under_bar,
                "festive" => scene.is_festive,
            },
        )?;
        let there: Option<i32> =
            conn.exec_first("SELECT id FROM hotelview_landing_settings WHERE id = 1", ())?;
        Ok(there.is_some())
    }

    fn choose_in_front(
        &self,
        ballot: &Ballot,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let chosen = work.exec_iter(
            "INSERT IGNORE INTO hotelview_landing_votes (slot_id, user_id, option_id) VALUES (?, ?, ?)",
            (ballot.slot, ballot.user, ballot.option),
        )?;
        if chosen.affected_rows() != 1 {
            return Ok(None);
        }
        drop(chosen);
        let mut receipt = Receipt::default();
        for good in &ballot.goods {
            // What cannot be made is no reason to keep the rest from them.
            till::grant_within(
                &mut work,
                ballot.user,
                std::slice::from_ref(good),
                fauna,
                (&mut receipt, now),
            )?;
        }
        if let Some(pay) = &ballot.pay
            && let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(pay))?
        {
            let paid = lines
                .into_iter()
                .map(|line| (pay.currency, pay.amount, line));
            receipt.paid.extend(paid);
        }
        work.commit()?;
        Ok(Some(receipt))
    }

    fn forget_choices(&self, slot: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "DELETE FROM hotelview_landing_votes WHERE slot_id = ?",
            (slot,),
        )?)
    }
}
