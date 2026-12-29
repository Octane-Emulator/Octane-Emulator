//! The questions about chests, answered from memory.

use std::time::Duration;

use polaris_game::ItemId;
use polaris_server::chest::ledger::{Details, Line, Overview, Query, put_together};
use polaris_server::chest::records::ChestRecords;
use polaris_server::chest::{
    Emptied, Emptying, Enlarging, Filling, Notice, Page, Payment, Settlement, StoredChest,
    StoredPiece,
};
use polaris_server::purse::Verdict;
use polaris_server::sample;
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};

/// What there is of chests besides what is in them, which is with the furniture they are.
#[derive(Debug, Default)]
pub(crate) struct Chests {
    /// What went in and came out.
    pub(crate) lines: Vec<Line>,
    /// What is kept for whom.
    pub(crate) notices: Vec<(i32, Notice)>,
    /// Who may not trade.
    pub(crate) kept_from_trading: Vec<i32>,
    /// How long it takes to have everything change hands.
    pub(crate) slow_to_settle: Duration,
    /// How often one was written down.
    pub(crate) times_kept: usize,
    /// The chests that have been used up, and by whom.
    pub(crate) released: Vec<(i32, ItemId)>,
}

impl Tables {
    /// A chest, which is there from now on.
    pub(crate) fn chest(&mut self, chest: ItemId) -> &mut StoredChest {
        let item = self.furniture.get_mut(&chest.get()).expect("a chest");
        item.chest.get_or_insert_with(StoredChest::default)
    }
}

impl ChestRecords for Memory {
    fn keep_chest(&self, page: &Page) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.chests.times_kept += 1;
        tables.chest(page.chest).settings.clone_from(&page.settings);
        Ok(())
    }

    fn fill_chest(&self, filling: &Filling) -> Result<Vec<i32>, StoreError> {
        let mut tables = self.tables()?;
        let mut there = filling.items.clone();
        there.retain(|id| {
            let item = tables.furniture.get(id);
            item.is_some_and(|item| item.owner == filling.user && item.place.room == 0)
        });
        if filling.coins > 0 && there.len() != filling.items.len() {
            return Ok(Vec::new());
        }
        for id in &there {
            let item = tables.furniture.remove(id).expect("it is there");
            if filling.coins == 0 {
                let piece = StoredPiece {
                    id: item.id,
                    batch: filling.batch,
                    article: item.article,
                    state: item.state,
                    limited: item.limited,
                };
                tables.chest(filling.page.chest).furniture.push(piece);
            }
        }
        tables.chest(filling.page.chest).coins += filling.coins;
        Ok(there)
    }

    fn empty_chests(&self, emptying: &Emptying) -> Result<Option<Emptied>, StoreError> {
        let mut tables = self.tables()?;
        let mut emptied = Emptied::default();
        for part in &emptying.parts {
            let chest = tables.chest(part.chest);
            let has = |id| chest.furniture.iter().any(|piece| piece.id == id);
            if chest.coins < part.coins || !part.items.iter().all(|&id| has(id)) {
                return Ok(None);
            }
            chest.coins -= part.coins;
            for id in &part.items {
                let chest = tables.chest(part.chest);
                let place = chest.furniture.iter().position(|piece| piece.id == *id);
                let piece = chest.furniture.remove(place.expect("it is there"));
                let mut item = sample::stored(piece.id, emptying.user);
                (item.article, item.state) = (piece.article, piece.state);
                item.limited = piece.limited;
                tables.furniture.insert(piece.id, item.clone());
                emptied.items.push(item);
            }
        }
        match &emptying.payment {
            None => {}
            Some(Payment::AtOnce(booking)) => {
                match tables.book_money(std::slice::from_ref(booking)) {
                    Verdict::Done(lines) => emptied.line = lines.first().copied(),
                    Verdict::Refused(_) => return Ok(None),
                }
            }
            Some(Payment::InWindow(row, coins)) => {
                tables
                    .earnings
                    .wired
                    .push((emptying.user, row.key(), *coins));
                emptied.waits = Some(*row);
            }
        }
        Ok(Some(emptied))
    }

    fn settle_deal(&self, settlement: &Settlement) -> Result<Option<Vec<Emptied>>, StoreError> {
        let slow = self.tables()?.chests.slow_to_settle;
        std::thread::sleep(slow);
        let before = self.tables()?.furniture.clone();
        for filling in &settlement.fillings {
            if self.fill_chest(filling)?.len() != filling.items.len() {
                self.tables()?.furniture = before;
                return Ok(None);
            }
        }
        let mut settled = Vec::new();
        for emptying in &settlement.emptyings {
            let Some(emptied) = self.empty_chests(emptying)? else {
                self.tables()?.furniture = before;
                return Ok(None);
            };
            settled.push(emptied);
        }
        Ok(Some(settled))
    }

    fn may_all_trade(&self, users: &[i32], _: bool, _: i64) -> Result<bool, StoreError> {
        let kept_from_it = &self.tables()?.chests.kept_from_trading;
        Ok(!users.iter().any(|user| kept_from_it.contains(user)))
    }

    fn enlarge_chest(&self, enlarging: &Enlarging) -> Result<Verdict, StoreError> {
        let mut tables = self.tables()?;
        let page = &enlarging.page;
        if tables.chest(page.chest).level != enlarging.before {
            return Ok(Verdict::Refused(enlarging.bookings.len()));
        }
        let verdict = tables.book_money(&enlarging.bookings);
        if matches!(verdict, Verdict::Done(_)) {
            let chest = tables.chest(page.chest);
            chest.level = page.level;
            chest.settings.clone_from(&page.settings);
        }
        Ok(verdict)
    }

    fn release_chests(
        &self,
        user: i32,
        chests: &[ItemId],
    ) -> Result<Vec<(i32, Emptied)>, StoreError> {
        let released = chests.iter().map(|&chest| (user, chest));
        self.tables()?.chests.released.extend(released);
        Ok(Vec::new())
    }

    fn clear_lost_chests(&self) -> Result<(), StoreError> {
        Ok(())
    }

    fn log_chests(&self, lines: &[Line]) -> Result<(), StoreError> {
        self.tables()?.chests.lines.extend_from_slice(lines);
        Ok(())
    }

    fn chest_log(&self, query: &Query) -> Result<Overview, StoreError> {
        let tables = self.tables()?;
        let lines = (1..).zip(&tables.chests.lines);
        let lines = lines.filter(|(_, line)| {
            line.room == query.room
                && query.about.is_none_or(|about| about == line.keeps)
                && (query.chest.get() <= 0 || line.chest == query.chest)
        });
        let deeds = lines.filter_map(|(id, line)| {
            let details = put_together(&[(id, line.clone())])?;
            Some(details.summary)
        });
        let mut deeds: Vec<_> = deeds.collect();
        deeds.reverse();
        Ok(Overview {
            total: deeds.len().try_into().unwrap(),
            number: 1,
            size: query.size,
            deeds,
        })
    }

    fn chest_details(&self, room: i32, id: i32) -> Result<Option<Details>, StoreError> {
        let tables = self.tables()?;
        let line = usize::try_from(id - 1).ok();
        let line = line.and_then(|index| tables.chests.lines.get(index));
        let line = line.filter(|line| line.room == room);
        Ok(line.and_then(|line| put_together(&[(id, line.clone())])))
    }

    fn leave_notice(&self, owner: i32, notice: &Notice, _: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.chests.notices.push((owner, notice.clone()));
        Ok(())
    }

    fn take_notices(&self, owner: i32) -> Result<Vec<Notice>, StoreError> {
        let mut tables = self.tables()?;
        let notices = std::mem::take(&mut tables.chests.notices);
        let (theirs, others) = notices.into_iter().partition(|(whose, _)| *whose == owner);
        tables.chests.notices = others;
        let theirs: Vec<(i32, Notice)> = theirs;
        Ok(theirs.into_iter().map(|(_, notice)| notice).collect())
    }
}
