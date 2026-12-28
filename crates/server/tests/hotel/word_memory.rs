//! The words that are filtered as they are kept without a database.

use polaris_server::chat::records::WordRecords;
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl WordRecords for Memory {
    fn ban_word(&self, room: i32, word: &str, is_banned: bool) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let words = tables.banned_words.entry(room).or_default();
        words.retain(|other| other != word);
        if is_banned {
            words.push(word.to_owned());
        }
        Ok(())
    }

    fn mask_word(&self, user: i32, word: &str, is_masked: bool) -> Result<(), StoreError> {
        let what = if is_masked { "masks" } else { "minds no more" };
        self.tables()?.book.push(format!("{user} {what} {word}"));
        Ok(())
    }

    fn pick_room(&self, room: i32, is_picked: bool) -> Result<(), StoreError> {
        if let Some(room) = self.tables()?.rooms.get_mut(&room) {
            room.is_staff_pick = is_picked;
        }
        Ok(())
    }
}
