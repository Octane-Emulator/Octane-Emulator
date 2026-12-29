//! Furniture as staff change it, as it is kept without a database.

use std::sync::Arc;

use polaris_server::furniture::Article;
use polaris_server::refit::records::RefitRecords;
use polaris_server::refit::{Change, Dossier, Note, Piece, Removal, Search};
use polaris_server::store::StoreError;

use crate::memory::Memory;

fn piece(article: &Article) -> Piece {
    let definition = &article.definition;
    Piece {
        id: definition.id,
        sprite: definition.sprite,
        name: definition.name.clone(),
        title: article.title.clone(),
        sort: "s".to_owned(),
        width: definition.width.into(),
        length: definition.length.into(),
        height: definition.height,
        ..Piece::default()
    }
}

impl RefitRecords for Memory {
    fn search_furniture(&self, search: &Search) -> Result<(Vec<Piece>, i32), StoreError> {
        let tables = self.tables()?;
        let is_found = |piece: &Piece| {
            piece.name.contains(&search.text) || search.called.contains(&piece.name)
        };
        let found: Vec<Piece> = tables
            .catalogue
            .iter()
            .map(piece)
            .filter(is_found)
            .collect();
        let total = i32::try_from(found.len()).unwrap();
        Ok((found, total))
    }

    fn piece_with_sprite(&self, sprite: i32) -> Result<Option<i32>, StoreError> {
        let tables = self.tables()?;
        let mut all = tables.catalogue.iter().map(|article| &article.definition);
        Ok(all
            .find(|piece| piece.sprite == sprite)
            .map(|piece| piece.id))
    }

    fn classname(&self, piece: i32) -> Result<Option<String>, StoreError> {
        Ok(self.piece_dossier(piece)?.map(|dossier| dossier.piece.name))
    }

    fn piece_dossier(&self, id: i32) -> Result<Option<Dossier>, StoreError> {
        let tables = self.tables()?;
        let article = tables
            .catalogue
            .iter()
            .find(|article| article.definition.id == id);
        Ok(article.map(|article| Dossier {
            piece: piece(article),
            ..Dossier::default()
        }))
    }

    fn refit_piece(&self, piece: i32, changes: &[Change]) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let mut all = tables.catalogue.iter_mut();
        let Some(article) = all.find(|article| article.definition.id == piece) else {
            return Ok(false);
        };
        // Only that something changes is of any interest here: what does is for the database.
        Arc::make_mut(&mut article.definition).width = u16::try_from(changes.len() + 1).unwrap();
        Ok(true)
    }

    fn remove_piece(&self, piece: i32) -> Result<Removal, StoreError> {
        let mut tables = self.tables()?;
        let copies = tables
            .furniture
            .values()
            .filter(|item| item.article == piece)
            .count();
        if copies > 0 {
            return Ok(Removal::InUse(i32::try_from(copies).unwrap()));
        }
        let before = tables.catalogue.len();
        tables
            .catalogue
            .retain(|article| article.definition.id != piece);
        Ok(if tables.catalogue.len() < before {
            Removal::Gone
        } else {
            Removal::NotFound
        })
    }

    fn entitle_piece(&self, piece: i32, title: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let all = tables.catalogue.iter_mut();
        for article in all.filter(|article| article.definition.id == piece) {
            title.clone_into(&mut article.title);
        }
        Ok(())
    }

    fn note_refit(&self, note: &Note) -> Result<(), StoreError> {
        self.tables()?.refits.push(note.clone());
        Ok(())
    }

    fn piece_added_at(&self, classname: &str) -> Result<Option<i64>, StoreError> {
        let tables = self.tables()?;
        let added = tables.refits.iter().filter(|note| note.action == "create");
        Ok(added
            .filter(|note| note.classname == classname)
            .map(|note| note.at)
            .max())
    }

    fn list_clothing(&self, _found: &[(String, String)]) -> Result<usize, StoreError> {
        Ok(0)
    }
}
