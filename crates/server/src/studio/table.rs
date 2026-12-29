//! The studio's side of the database.

use std::collections::{BTreeSet, HashMap, HashSet};

use mysql::prelude::Queryable;
use mysql::{Params, Row, TxOpts, Value};
use polaris_persistence::Prepared;

use super::books::{Books, Past, Reach, References, State};
use super::records::StudioRecords;
use super::{
    Actor, Change, Done, Edition, Group, Job, OfferDraft, OfferRecord, PageDraft, PageRecord,
    Problem, Side, Sort, Source, carry_out, json,
};
use crate::shop::StoredOffer;
use crate::shop::table as shop;
use crate::shop::till::id_of;
use crate::soundboard::trim;
use crate::store::{Columns, MySqlStore, StoreError};

const PAGES: &str = "SELECT id, parent_id, caption_save, caption, page_layout, icon_color, icon_image, \
     min_rank, order_num, visible, enabled, club_only, catalog_mode, vip_only, page_headline, page_teaser, \
     COALESCE(page_special, '') AS page_special, page_text1, page_text2, page_text_details, page_text_teaser, \
     COALESCE(room_id, 0) AS room_id, includes FROM catalog_pages ORDER BY id";
const BUILDERS_PAGES: &str = "SELECT id, parent_id, '' AS caption_save, caption, page_layout, icon_color, \
     icon_image, 1 AS min_rank, order_num, visible, enabled, 0 AS club_only, 'BUILDER' AS catalog_mode, \
     0 AS vip_only, page_headline, page_teaser, COALESCE(page_special, '') AS page_special, page_text1, \
     page_text2, page_text_details, page_text_teaser, 0 AS room_id, '' AS includes \
     FROM catalog_pages_bc ORDER BY id";
const OFFERS: &str = "SELECT id, item_ids, page_id, catalog_name, cost_credits, cost_points, points_type, amount, \
     limited_stack, order_number, offer_id, song_id, extradata, have_offer, club_only FROM catalog_items";
const BUILDERS_OFFERS: &str = "SELECT id, item_ids, page_id, catalog_name, 0 AS cost_credits, 0 AS cost_points, \
     0 AS points_type, 1 AS amount, 0 AS limited_stack, order_number, -1 AS offer_id, 0 AS song_id, extradata, \
     1 AS have_offer, 0 AS club_only FROM catalog_items_bc";
const KEEP_PAGE: &str = "INSERT INTO catalog_pages (id, parent_id, caption_save, caption, page_layout, icon_color, \
     icon_image, min_rank, order_num, visible, enabled, club_only, catalog_mode, vip_only, page_headline, \
     page_teaser, page_special, page_text1, page_text2, page_text_details, page_text_teaser, room_id, includes) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON DUPLICATE KEY UPDATE parent_id = VALUES(parent_id), caption_save = VALUES(caption_save), \
     caption = VALUES(caption), page_layout = VALUES(page_layout), icon_color = VALUES(icon_color), \
     icon_image = VALUES(icon_image), min_rank = VALUES(min_rank), order_num = VALUES(order_num), \
     visible = VALUES(visible), enabled = VALUES(enabled), club_only = VALUES(club_only), \
     catalog_mode = VALUES(catalog_mode), vip_only = VALUES(vip_only), page_headline = VALUES(page_headline), \
     page_teaser = VALUES(page_teaser), page_special = VALUES(page_special), page_text1 = VALUES(page_text1), \
     page_text2 = VALUES(page_text2), page_text_details = VALUES(page_text_details), \
     page_text_teaser = VALUES(page_text_teaser), room_id = VALUES(room_id), includes = VALUES(includes)";
const KEEP_BUILDERS_PAGE: &str = "INSERT INTO catalog_pages_bc (id, parent_id, caption, page_layout, icon_color, \
     icon_image, order_num, visible, enabled, page_headline, page_teaser, page_special, page_text1, page_text2, \
     page_text_details, page_text_teaser) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON DUPLICATE KEY UPDATE parent_id = VALUES(parent_id), caption = VALUES(caption), \
     page_layout = VALUES(page_layout), icon_color = VALUES(icon_color), icon_image = VALUES(icon_image), \
     order_num = VALUES(order_num), visible = VALUES(visible), enabled = VALUES(enabled), \
     page_headline = VALUES(page_headline), page_teaser = VALUES(page_teaser), \
     page_special = VALUES(page_special), page_text1 = VALUES(page_text1), page_text2 = VALUES(page_text2), \
     page_text_details = VALUES(page_text_details), page_text_teaser = VALUES(page_text_teaser)";
const KEEP_OFFER: &str = "INSERT INTO catalog_items (id, item_ids, page_id, catalog_name, cost_credits, \
     cost_points, points_type, amount, limited_stack, order_number, offer_id, song_id, extradata, have_offer, \
     club_only) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON DUPLICATE KEY UPDATE item_ids = VALUES(item_ids), page_id = VALUES(page_id), \
     catalog_name = VALUES(catalog_name), cost_credits = VALUES(cost_credits), \
     cost_points = VALUES(cost_points), points_type = VALUES(points_type), amount = VALUES(amount), \
     limited_stack = VALUES(limited_stack), order_number = VALUES(order_number), offer_id = VALUES(offer_id), \
     song_id = VALUES(song_id), extradata = VALUES(extradata), have_offer = VALUES(have_offer), \
     club_only = VALUES(club_only)";
const KEEP_BUILDERS_OFFER: &str = "INSERT INTO catalog_items_bc (id, item_ids, page_id, catalog_name, \
     order_number, extradata) VALUES (?, ?, ?, ?, ?, ?) \
     ON DUPLICATE KEY UPDATE item_ids = VALUES(item_ids), page_id = VALUES(page_id), \
     catalog_name = VALUES(catalog_name), order_number = VALUES(order_number), extradata = VALUES(extradata)";
/// A page of what was changed. Times are in milliseconds.
const GROUPS: &str = "SELECT history.id, history.revision, history.actor_id, users.username, history.summary, \
     history.source, history.changes_json, \
     CAST(ROUND(UNIX_TIMESTAMP(history.created_at) * 1000) AS SIGNED) AS made_at \
     FROM catalog_manager_history history LEFT JOIN users ON users.id = history.actor_id";

/// A connection that everything of a job is done over.
struct Desk<'a, C: Queryable>(&'a mut Prepared<C>);

/// Which table something is in.
const fn table(sort: Sort, side: Side) -> &'static str {
    match (sort, side) {
        (Sort::Page, Side::Normal) => "catalog_pages",
        (Sort::Page, Side::Builders) => "catalog_pages_bc",
        (Sort::Offer, Side::Normal) => "catalog_items",
        (Sort::Offer, Side::Builders) => "catalog_items_bc",
    }
}

const fn locked(holds: bool) -> &'static str {
    if holds { " FOR UPDATE" } else { "" }
}

fn page(row: Row, side: Side) -> Result<PageRecord, StoreError> {
    let mut row = Columns(row);
    Ok(PageRecord {
        side,
        id: row.get("id")?,
        draft: PageDraft {
            parent: row.get("parent_id")?,
            name: row.get("caption_save")?,
            caption: row.get("caption")?,
            layout: row.get("page_layout")?,
            icon_color: row.get("icon_color")?,
            icon: row.get("icon_image")?,
            min_rank: row.get("min_rank")?,
            position: row.get("order_num")?,
            is_visible: row.flag("visible")?,
            is_enabled: row.flag("enabled")?,
            is_for_the_club: row.flag("club_only")?,
            mode: row.get("catalog_mode")?,
            is_for_vips: row.flag("vip_only")?,
            headline: row.get("page_headline")?,
            teaser: row.get("page_teaser")?,
            special: row.get("page_special")?,
            first_text: row.get("page_text1")?,
            second_text: row.get("page_text2")?,
            details: row.get("page_text_details")?,
            teaser_text: row.get("page_text_teaser")?,
            room: row.get("room_id")?,
            includes: row.get("includes")?,
        },
    })
}

fn offer(row: Row, side: Side) -> Result<OfferRecord, StoreError> {
    let mut row = Columns(row);
    Ok(OfferRecord {
        side,
        id: row.get("id")?,
        draft: OfferDraft {
            contents: row.get("item_ids")?,
            page: row.get("page_id")?,
            name: row.get("catalog_name")?,
            credits: row.get("cost_credits")?,
            points: row.get("cost_points")?,
            currency: row.get("points_type")?,
            amount: row.get("amount")?,
            edition: row.get("limited_stack")?,
            position: row.get("order_number")?,
            finds: row.get("offer_id")?,
            song: row.get("song_id")?,
            details: row.get("extradata")?,
            is_cheaper_by_the_dozen: row.flag("have_offer")?,
            is_for_the_club: row.flag("club_only")?,
        },
    })
}

fn changes(text: &str) -> Result<Vec<Change>, StoreError> {
    let changes: Result<Option<Vec<Change>>, _> = serde_json::from_str(text);
    let changes = changes.map_err(|error| StoreError::Column {
        column: "changes_json",
        problem: error.to_string(),
    })?;
    Ok(changes.unwrap_or_default())
}

fn group(row: Row) -> Result<Group, StoreError> {
    let mut row = Columns(row);
    let (actor, source): (i32, String) = (row.get("actor_id")?, row.get("source")?);
    let name: Option<String> = row.get("username")?;
    let written: String = row.get("changes_json")?;
    Ok(Group {
        id: row.get("id")?,
        revision: row.get("revision")?,
        actor,
        name: name.unwrap_or_else(|| format!("#{actor}")),
        summary: row.get("summary")?,
        source: Source::named(&source).ok_or_else(|| StoreError::Column {
            column: "source",
            problem: format!("nobody knows `{source}`"),
        })?,
        at: row.get("made_at")?,
        changes: changes(&written)?,
    })
}

/// Something that has to be so in the database is not.
fn amiss(column: &'static str, problem: &str) -> StoreError {
    StoreError::Column {
        column,
        problem: problem.to_owned(),
    }
}

fn switch(is: bool) -> Value {
    if is { "1" } else { "0" }.into()
}

impl<C: Queryable> Desk<'_, C> {
    fn offers_where(
        &mut self,
        side: Side,
        reach: Option<&Reach>,
        holds: bool,
    ) -> Result<Vec<OfferRecord>, StoreError> {
        let mut query = match side {
            Side::Normal => OFFERS,
            Side::Builders => BUILDERS_OFFERS,
        }
        .to_owned();
        let mut values: Vec<Value> = Vec::new();
        if let Some(reach) = reach {
            let mut among = |column: &str, numbers: Option<&BTreeSet<i32>>| {
                let numbers = numbers.filter(|numbers| !numbers.is_empty())?;
                values.extend(numbers.iter().map(|&number| Value::from(number)));
                let places = vec!["?"; numbers.len()].join(", ");
                Some(format!("{column} IN ({places})"))
            };
            let either = [
                among("id", reach.offers.get(&side)),
                among("page_id", reach.pages.get(&side)),
            ];
            let either: Vec<String> = either.into_iter().flatten().collect();
            if either.is_empty() {
                return Ok(Vec::new());
            }
            query.extend([" WHERE ", &either.join(" OR ")]);
        }
        query.extend([" ORDER BY id", locked(holds)]);
        let values = if values.is_empty() {
            Params::Empty
        } else {
            Params::Positional(values)
        };
        let rows: Vec<Row> = self.0.exec(query, values)?;
        rows.into_iter().map(|row| offer(row, side)).collect()
    }
}

impl<C: Queryable> Books for Desk<'_, C> {
    fn state(&mut self, holds: bool) -> Result<State, StoreError> {
        let query = format!(
            "SELECT revision, CAST(ROUND(UNIX_TIMESTAMP(updated_at) * 1000) AS SIGNED) \
             FROM catalog_manager_state WHERE singleton_id = 1{}",
            locked(holds)
        );
        let state: Option<(i64, i64)> = self.0.exec_first(query, ())?;
        let (revision, at) = state.ok_or_else(|| amiss("singleton_id", "there is no shop"))?;
        Ok(State { revision, at })
    }

    fn pages(&mut self, holds: bool) -> Result<Vec<PageRecord>, StoreError> {
        let mut pages = Vec::new();
        for (side, query) in [(Side::Normal, PAGES), (Side::Builders, BUILDERS_PAGES)] {
            let rows: Vec<Row> = self.0.exec(format!("{query}{}", locked(holds)), ())?;
            for row in rows {
                pages.push(page(row, side)?);
            }
        }
        Ok(pages)
    }

    fn offers(
        &mut self,
        reach: Option<&Reach>,
        holds: bool,
    ) -> Result<Vec<OfferRecord>, StoreError> {
        let mut offers = self.offers_where(Side::Normal, reach, holds)?;
        offers.extend(self.offers_where(Side::Builders, reach, holds)?);
        Ok(offers)
    }

    fn sold(&mut self, offer: i32) -> Result<i32, StoreError> {
        let sold = self.0.exec_first(
            "SELECT limited_sells FROM catalog_items WHERE id = ?",
            (offer,),
        )?;
        Ok(sold.unwrap_or(0))
    }

    fn next_number(&mut self, sort: Sort, side: Side) -> Result<i32, StoreError> {
        let kept: Option<i64> = self.0.exec_first(
            "SELECT next_id FROM catalog_id_sequences WHERE entity_type = ? AND catalog_type = ? FOR UPDATE",
            (sort.name(), side.name()),
        )?;
        let kept = kept.ok_or_else(|| amiss("next_id", "nobody keeps count"))?;
        // What came in another way has a number that was never given out.
        let free: Option<i64> = self.0.exec_first(
            format!("SELECT COALESCE(MAX(id), 0) + 1 FROM {}", table(sort, side)),
            (),
        )?;
        let next = kept.max(free.unwrap_or(0));
        self.0.exec_drop(
            "UPDATE catalog_id_sequences SET next_id = ? WHERE entity_type = ? AND catalog_type = ?",
            (next.saturating_add(1), sort.name(), side.name()),
        )?;
        i32::try_from(next).map_err(|_| amiss("next_id", "there are no numbers left"))
    }

    fn keep_page(&mut self, page: &PageRecord) -> Result<(), StoreError> {
        let draft = &page.draft;
        let mut values: Vec<Value> = vec![page.id.into(), draft.parent.into()];
        let is_normal = page.side == Side::Normal;
        if is_normal {
            values.push(draft.name.as_ref().into());
        }
        values.extend([
            Value::from(draft.caption.as_ref()),
            draft.layout.as_ref().into(),
            draft.icon_color.into(),
            draft.icon.into(),
        ]);
        if is_normal {
            values.push(draft.min_rank.into());
        }
        values.extend([
            Value::from(draft.position),
            switch(draft.is_visible),
            switch(draft.is_enabled),
        ]);
        if is_normal {
            values.extend([
                switch(draft.is_for_the_club),
                draft.mode.as_ref().into(),
                switch(draft.is_for_vips),
            ]);
        }
        values.extend(
            [
                &draft.headline,
                &draft.teaser,
                &draft.special,
                &draft.first_text,
                &draft.second_text,
                &draft.details,
                &draft.teaser_text,
            ]
            .map(|text| Value::from(text.as_ref())),
        );
        if is_normal {
            values.extend([Value::from(draft.room), draft.includes.as_ref().into()]);
        }
        let query = if is_normal {
            KEEP_PAGE
        } else {
            KEEP_BUILDERS_PAGE
        };
        Ok(self.0.exec_drop(query, Params::Positional(values))?)
    }

    fn keep_offer(&mut self, offer: &OfferRecord) -> Result<(), StoreError> {
        let draft = &offer.draft;
        let mut values: Vec<Value> = vec![
            offer.id.into(),
            draft.contents.as_ref().into(),
            draft.page.into(),
            draft.name.as_ref().into(),
        ];
        let query = match offer.side {
            Side::Normal => {
                values.extend([
                    Value::from(draft.credits),
                    draft.points.into(),
                    draft.currency.into(),
                    draft.amount.into(),
                    draft.edition.into(),
                    draft.position.into(),
                    draft.finds.into(),
                    draft.song.into(),
                    draft.details.as_ref().into(),
                    switch(draft.is_cheaper_by_the_dozen),
                    switch(draft.is_for_the_club),
                ]);
                KEEP_OFFER
            }
            Side::Builders => {
                values.extend([Value::from(draft.position), draft.details.as_ref().into()]);
                KEEP_BUILDERS_OFFER
            }
        };
        Ok(self.0.exec_drop(query, Params::Positional(values))?)
    }

    fn drop_one(&mut self, sort: Sort, side: Side, number: i32) -> Result<(), StoreError> {
        let query = format!("DELETE FROM {} WHERE id = ?", table(sort, side));
        let gone = self.0.exec_iter(query, (number,))?.affected_rows();
        if gone == 1 {
            return Ok(());
        }
        Err(amiss("id", "it was gone before it was to go"))
    }

    fn count_on(&mut self, from: i64) -> Result<(), Problem> {
        let counted = self.0.exec_iter(
            "UPDATE catalog_manager_state SET revision = revision + 1 WHERE singleton_id = 1 AND revision = ?",
            (from,),
        );
        let counted = counted.map_err(StoreError::from)?.affected_rows();
        if counted == 1 {
            return Ok(());
        }
        Err(Problem::outdated(from))
    }

    fn append(&mut self, mut group: Group) -> Result<Group, StoreError> {
        let written = self.0.exec_iter(
            "INSERT INTO catalog_manager_history (revision, actor_id, summary, source, changes_json) \
             VALUES (?, ?, ?, ?, ?)",
            (
                group.revision,
                group.actor,
                &group.summary,
                group.source.name(),
                json::written(&group.changes),
            ),
        )?;
        let id = id_of(&written);
        drop(written);
        group.id = id.into();
        let at: Option<i64> = self.0.exec_first(
            "SELECT CAST(ROUND(UNIX_TIMESTAMP(created_at) * 1000) AS SIGNED) \
             FROM catalog_manager_history WHERE id = ?",
            (id,),
        )?;
        group.at = at.unwrap_or(0);
        Ok(group)
    }

    fn name_group(
        &mut self,
        group: &Group,
        operation: &str,
        fingerprint: &str,
    ) -> Result<(), StoreError> {
        Ok(self.0.exec_drop(
            "UPDATE catalog_manager_history SET operation_id = ?, request_fingerprint = ? \
             WHERE id = ? AND actor_id = ? AND operation_id IS NULL",
            (operation, fingerprint, group.id, group.actor),
        )?)
    }

    fn past(&mut self, operation: &str, actor: i32) -> Result<Option<Past>, StoreError> {
        let past: Option<(i64, i64, Option<String>)> = self.0.exec_first(
            "SELECT id, revision, request_fingerprint FROM catalog_manager_history \
             WHERE operation_id = ? AND actor_id = ? FOR UPDATE",
            (operation, actor),
        )?;
        Ok(past.map(|(group, revision, fingerprint)| Past {
            group,
            revision,
            fingerprint: fingerprint.unwrap_or_default(),
        }))
    }

    fn group(&mut self, id: i64) -> Result<Option<Group>, StoreError> {
        let query = format!("{GROUPS} WHERE history.id = ?");
        let row: Option<Row> = self.0.exec_first(query, (id,))?;
        row.map(group).transpose()
    }

    fn changed_since(&mut self, revision: i64) -> Result<Vec<Change>, StoreError> {
        let rows: Vec<String> = self.0.exec(
            "SELECT changes_json FROM catalog_manager_history WHERE revision > ? ORDER BY revision",
            (revision,),
        )?;
        let mut all = Vec::new();
        for row in rows {
            all.extend(changes(&row)?);
        }
        Ok(all)
    }

    fn history(&mut self, from: i64, most: i64) -> Result<(i32, Vec<Group>), StoreError> {
        let total: Option<i32> = self
            .0
            .exec_first("SELECT COUNT(*) FROM catalog_manager_history", ())?;
        let query =
            format!("{GROUPS} ORDER BY history.revision DESC, history.id DESC LIMIT ? OFFSET ?");
        let rows: Vec<Row> = self.0.exec(query, (most, from))?;
        let groups: Result<_, _> = rows.into_iter().map(group).collect();
        Ok((total.unwrap_or(0), groups?))
    }

    fn shelved(
        &mut self,
        side: Side,
        offer: i32,
    ) -> Result<Option<(StoredOffer, Edition)>, StoreError> {
        let Some(record) = shop::offer_of(self.0, side.wing(), offer)? else {
            return Ok(None);
        };
        // Nothing is made of what is not sold.
        let is_numbered = side == Side::Normal && record.edition > 0 && record.contents != "0";
        let edition = if is_numbered {
            shop::topped_up(self.0, offer, record.edition)?
        } else {
            Edition::default()
        };
        Ok(Some((record, edition)))
    }

    fn references(&mut self) -> Result<References, StoreError> {
        let articles: Vec<i32> = self.0.exec("SELECT id FROM items_base", ())?;
        let held: Vec<i32> = self
            .0
            .exec("SELECT DISTINCT type FROM users_currency", ())?;
        let set: Vec<Option<String>> = self.0.exec(
            "SELECT `value` FROM emulator_settings WHERE `key` LIKE '%points.type%'",
            (),
        )?;
        let set = set.iter().flatten();
        let set = set.filter_map(|value| trim(value).parse().ok());
        let mut currencies: HashSet<i32> = held.into_iter().chain(set).collect();
        currencies.insert(0);
        let sold: Vec<(i32, i32)> = self.0.exec(
            "SELECT id, limited_sells FROM catalog_items WHERE limited_sells > 0",
            (),
        )?;
        Ok(References {
            articles: articles.into_iter().collect(),
            currencies,
            sold: sold.into_iter().collect::<HashMap<_, _>>(),
        })
    }
}

impl StudioRecords for MySqlStore {
    fn see_to_shop(&self, actor: &Actor, job: &Job) -> Result<Done, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        match carry_out(&mut Desk(&mut work), actor, job) {
            Ok(done) => {
                work.commit()?;
                Ok(done)
            }
            Err(answer) => {
                work.rollback()?;
                Ok(Done {
                    answer,
                    restock: Vec::new(),
                })
            }
        }
    }
}
