//! Who has named whom, as it is kept without a database.

use polaris_server::mention::Mention;
use polaris_server::mention::records::{MentionRecords, Told};
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl MentionRecords for Memory {
    fn name_people(&self, told: &Told) -> Result<Vec<(i32, i32)>, StoreError> {
        let mut tables = self.tables()?;
        let absent = tables.absent.clone();
        let found = absent.iter().filter(|(_, name)| told.absent.contains(name));
        let everybody = told
            .present
            .iter()
            .copied()
            .chain(found.map(|found| found.0));
        let mut written = Vec::new();
        for user in everybody.take(told.most) {
            let id = i32::try_from(tables.mentions.len()).unwrap() + 1;
            let mention = Mention {
                id,
                ..told.mention.clone()
            };
            tables.mentions.push((user, mention));
            written.push((user, id));
        }
        Ok(written)
    }

    fn mentions(&self, user: i32, before: i32, count: i32) -> Result<Vec<Mention>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.mentions.iter().rev();
        let theirs = theirs
            .filter(|(whom, mention)| *whom == user && (before <= 0 || mention.id < before))
            .take(usize::try_from(count).unwrap() + 1);
        Ok(theirs.map(|(_, mention)| mention.clone()).collect())
    }

    fn clear_mentions(&self, user: i32, before: i64) -> Result<(), StoreError> {
        self.tables()?.mentions.retain(|(whom, mention)| {
            *whom != user || !mention.is_read || i64::from(mention.at) >= before
        });
        Ok(())
    }

    fn read_mentions(&self, user: i32, which: Option<i32>) -> Result<(), StoreError> {
        for (whom, mention) in &mut self.tables()?.mentions {
            if *whom == user && which.is_none_or(|which| which == mention.id) {
                mention.is_read = true;
            }
        }
        Ok(())
    }

    fn drop_mention(&self, user: i32, which: i32) -> Result<(), StoreError> {
        self.tables()?
            .mentions
            .retain(|(whom, mention)| *whom != user || mention.id != which);
        Ok(())
    }

    fn hear_mentions(&self, user: i32, names: bool, crowds: bool) -> Result<(), StoreError> {
        let entry = format!("{user} hears names: {names}, crowds: {crowds}");
        self.tables()?.book.push(entry);
        Ok(())
    }
}
