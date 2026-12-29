//! The songs people have made, as they are kept without a database.

use polaris_server::composer::Refusal;
use polaris_server::composer::records::{ComposerRecords, Composing};
use polaris_server::music::Song;
use polaris_server::sample;
use polaris_server::shop::Receipt;
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl ComposerRecords for Memory {
    fn own_songs(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        let own = &self.tables()?.own_songs;
        let own = own.iter().filter(|(who, _)| *who == user);
        Ok(own.map(|(_, song)| *song).collect())
    }

    fn compose(&self, wish: &Composing) -> Result<Result<(Song, Receipt), Refusal>, StoreError> {
        let own = self.own_songs(wish.user)?.len();
        if i32::try_from(own).unwrap() >= wish.most {
            return Ok(Err(Refusal::Enough));
        }
        let mut tables = self.tables()?;
        let mut receipt = Receipt::default();
        if let Some(price) = &wish.price {
            let verdict = tables.book_money(std::slice::from_ref(price));
            let Some(line) = verdict.first() else {
                return Ok(Err(Refusal::TooPoor));
            };
            receipt.paid = vec![(price.currency, price.amount, line)];
        }
        let song = Song {
            id: 50,
            code: "usr_50".to_owned(),
            name: wish.name.clone(),
            author: wish.author.clone(),
            notes: "1:0,1:".to_owned(),
            lasts: 2,
        };
        tables.own_songs.push((wish.user, 50));
        if let Some(disc) = wish.disc {
            let mut item = sample::stored(500, wish.user);
            item.article = disc;
            item.place.room = 0;
            item.state = format!("{}\n2\n{}\n50", wish.signed, wish.name);
            tables.furniture.insert(500, item.clone());
            receipt.furniture.push(item);
        }
        Ok(Ok((song, receipt)))
    }

    fn rework(&self, user: i32, song: &Song, _: i64) -> Result<bool, StoreError> {
        Ok(self.own_songs(user)?.contains(&song.id))
    }

    fn give_up_song(&self, user: i32, song: i32) -> Result<bool, StoreError> {
        let is_theirs = self.own_songs(user)?.contains(&song);
        self.tables()?.own_songs.retain(|&own| own != (user, song));
        Ok(is_theirs)
    }
}
