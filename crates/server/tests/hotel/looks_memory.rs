//! Looks as they are kept without a database.

use polaris_game::room::profile::Gender;
use polaris_server::looks::Look;
use polaris_server::looks::records::LooksRecords;
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl LooksRecords for Memory {
    fn wear_look(&self, user: i32, figure: &str, gender: Gender) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.looks.insert(
            (user, 0),
            Look {
                slot: 0,
                figure: figure.to_owned(),
                gender,
            },
        );
        Ok(())
    }

    fn looks_kept(&self, user: i32) -> Result<Vec<Look>, StoreError> {
        let tables = self.tables()?;
        let looks = tables.looks.range((user, 1)..(user + 1, 0));
        Ok(looks.map(|(_, look)| look.clone()).collect())
    }

    fn keep_look(&self, user: i32, look: &Look) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.looks.insert((user, look.slot), look.clone());
        Ok(())
    }
}
