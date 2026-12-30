//! Pictures on profiles, in the database.

use std::collections::HashSet;

use mysql::TxOpts;

use super::Kind;
use super::records::{Likeness, LikenessRecords, Shown};
use crate::store::{MySqlStore, StoreError};

/// Has somebody show another file.
const fn showing(kind: Kind) -> &'static str {
    match kind {
        Kind::Banner => "UPDATE users SET profile_banner_image = ? WHERE id = ?",
        Kind::Background => "UPDATE users SET profile_background_image = ? WHERE id = ?",
    }
}

type Found = (i32, i32, String, String, i32);

fn likeness((id, user, kind, file, made): Found) -> Option<Likeness> {
    Some(Likeness {
        id,
        user,
        kind: Kind::named(&kind)?,
        file,
        made,
    })
}

impl LikenessRecords for MySqlStore {
    fn shown_likeness(&self, user: i32) -> Result<Shown, StoreError> {
        let shown: Option<(Option<String>, Option<String>, i32)> = self.conn()?.exec_first(
            "SELECT profile_banner_image, profile_background_image, profile_images_blocked \
             FROM users WHERE id = ? LIMIT 1",
            (user,),
        )?;
        let shown = shown.map(|(banner, background, is_barred)| Shown {
            files: [banner, background].map(Option::unwrap_or_default),
            is_barred: is_barred == 1,
        });
        Ok(shown.unwrap_or_default())
    }

    fn show_likeness(&self, user: i32, kind: Kind, file: Option<&str>) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(showing(kind), (file, user))?)
    }

    fn put_up_likeness(&self, likeness: &Likeness) -> Result<(), StoreError> {
        let Likeness {
            user, kind, file, ..
        } = likeness;
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(showing(*kind), (file, user))?;
        work.exec_drop(
            "INSERT INTO users_profile_images (user_id, kind, file_name, created_at) \
             VALUES (?, ?, ?, ?)",
            (user, kind.name(), file, likeness.made),
        )?;
        Ok(work.commit()?)
    }

    fn likenesses(&self, user: i32, kind: Kind) -> Result<Vec<Likeness>, StoreError> {
        let all: Vec<Found> = self.conn()?.exec(
            "SELECT id, user_id, kind, file_name, created_at FROM users_profile_images \
             WHERE user_id = ? AND kind = ? AND removed_at IS NULL \
             ORDER BY created_at DESC, id DESC",
            (user, kind.name()),
        )?;
        Ok(all.into_iter().filter_map(likeness).collect())
    }

    fn likeness(&self, id: i32) -> Result<Option<Likeness>, StoreError> {
        let one: Option<Found> = self.conn()?.exec_first(
            "SELECT id, user_id, kind, file_name, created_at FROM users_profile_images \
             WHERE id = ? AND removed_at IS NULL LIMIT 1",
            (id,),
        )?;
        Ok(one.and_then(likeness))
    }

    fn drop_likeness(&self, file: &str, by: i32, at: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_profile_images SET removed_at = ?, removed_by = ? \
             WHERE file_name = ? AND removed_at IS NULL",
            (at, by, file),
        )?)
    }

    fn bar_likeness(&self, user: i32, is_barred: bool) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET profile_images_blocked = ? WHERE id = ?",
            (i32::from(is_barred), user),
        )?)
    }

    fn keep_mixture(&self, user: i32, written: &str) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET profile_background_style = ? WHERE id = ?",
            (written, user),
        )?)
    }

    fn likeness_files(&self) -> Result<HashSet<String>, StoreError> {
        let mut conn = self.conn()?;
        let all: Vec<String> = conn.exec(
            "SELECT CONVERT(profile_banner_image USING utf8mb4) COLLATE utf8mb4_bin FROM users \
             WHERE profile_banner_image IS NOT NULL \
             UNION SELECT CONVERT(profile_background_image USING utf8mb4) COLLATE utf8mb4_bin FROM users \
             WHERE profile_background_image IS NOT NULL \
             UNION SELECT CONVERT(file_name USING utf8mb4) COLLATE utf8mb4_bin FROM users_profile_images \
             WHERE removed_at IS NULL",
            (),
        )?;
        Ok(all.into_iter().collect())
    }
}
