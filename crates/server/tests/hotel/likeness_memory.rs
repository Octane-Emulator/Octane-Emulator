//! Pictures on profiles, kept without a database.

use std::collections::{BTreeMap, HashSet};

use polaris_server::likeness::Kind;
use polaris_server::likeness::records::{Likeness, LikenessRecords, Shown};
use polaris_server::store::StoreError;

use crate::memory::Memory;

/// What there is of them.
#[derive(Debug, Default)]
pub(crate) struct Wall {
    pub(crate) all: Vec<Likeness>,
    pub(crate) shown: BTreeMap<i32, Shown>,
    pub(crate) mixtures: BTreeMap<i32, String>,
    /// Those that are gone, and who saw to that.
    pub(crate) gone: Vec<(String, i32)>,
}

impl Wall {
    fn show(&mut self, user: i32, kind: Kind, file: Option<&str>) {
        let [banner, background] = &mut self.shown.entry(user).or_default().files;
        let shown = match kind {
            Kind::Banner => banner,
            Kind::Background => background,
        };
        file.unwrap_or_default().clone_into(shown);
    }
}

impl LikenessRecords for Memory {
    fn shown_likeness(&self, user: i32) -> Result<Shown, StoreError> {
        let tables = self.tables()?;
        Ok(tables.wall.shown.get(&user).cloned().unwrap_or_default())
    }

    fn show_likeness(&self, user: i32, kind: Kind, file: Option<&str>) -> Result<(), StoreError> {
        self.tables()?.wall.show(user, kind, file);
        Ok(())
    }

    fn put_up_likeness(&self, likeness: &Likeness) -> Result<(), StoreError> {
        let wall = &mut self.tables()?.wall;
        wall.show(likeness.user, likeness.kind, Some(&likeness.file));
        let id = wall.all.iter().map(|one| one.id).max().unwrap_or(0) + 1;
        wall.all.push(Likeness {
            id,
            ..likeness.clone()
        });
        Ok(())
    }

    fn likenesses(&self, user: i32, kind: Kind) -> Result<Vec<Likeness>, StoreError> {
        let mut own = self.tables()?.wall.all.clone();
        own.retain(|one| (one.user, one.kind) == (user, kind));
        own.reverse();
        Ok(own)
    }

    fn likeness(&self, id: i32) -> Result<Option<Likeness>, StoreError> {
        let tables = self.tables()?;
        let mut all = tables.wall.all.iter();
        Ok(all.find(|one| one.id == id).cloned())
    }

    fn drop_likeness(&self, file: &str, by: i32, _: i32) -> Result<(), StoreError> {
        let wall = &mut self.tables()?.wall;
        wall.all.retain(|one| one.file != file);
        wall.gone.push((file.to_owned(), by));
        Ok(())
    }

    fn bar_likeness(&self, user: i32, is_barred: bool) -> Result<(), StoreError> {
        let wall = &mut self.tables()?.wall;
        wall.shown.entry(user).or_default().is_barred = is_barred;
        Ok(())
    }

    fn keep_mixture(&self, user: i32, written: &str) -> Result<(), StoreError> {
        let wall = &mut self.tables()?.wall;
        wall.mixtures.insert(user, written.to_owned());
        Ok(())
    }

    fn likeness_files(&self) -> Result<HashSet<String>, StoreError> {
        let tables = self.tables()?;
        Ok(tables.wall.all.iter().map(|one| one.file.clone()).collect())
    }
}
