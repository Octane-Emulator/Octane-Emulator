//! Calendars, as they are kept without a database.

use polaris_server::calendar::records::{CalendarRecords, Found, Opening};
use polaris_server::calendar::{Campaign, Opened};
use polaris_server::club::Joined;
use polaris_server::pet::Fauna;
use polaris_server::purse::Verdict;
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::store::{Store as _, StoreError};

use crate::memory::Memory;

/// All of them, and the doors people have opened, with who and of which.
#[derive(Debug, Default)]
pub(crate) struct Calendars {
    pub(crate) campaigns: Vec<Campaign>,
    pub(crate) opened: Vec<(i32, i32, Opened)>,
}

impl CalendarRecords for Memory {
    fn campaigns(&self) -> Result<Vec<Campaign>, StoreError> {
        Ok(self.tables()?.calendars.campaigns.clone())
    }

    fn opened_doors(&self, user: i32, campaign: i32) -> Result<Vec<Opened>, StoreError> {
        let tables = self.tables()?;
        let opened = tables.calendars.opened.iter();
        let opened = opened.filter(|(who, of, _)| (*who, *of) == (user, campaign));
        Ok(opened.map(|(_, _, door)| *door).collect())
    }

    fn open_door(&self, opening: &Opening, fauna: &Fauna) -> Result<Option<Found>, StoreError> {
        let (user, campaign, day) = (opening.user, opening.campaign, opening.door.day);
        let doors = self.opened_doors(user, campaign)?;
        if doors.iter().any(|door| door.day == day) {
            return Ok(None);
        }
        let mut tables = self.tables()?;
        let opened = &mut tables.calendars.opened;
        opened.push((user, campaign, opening.door));
        drop(tables);
        let receipt = self.hand_goods(user, &opening.goods, fauna, opening.now)?;
        let mut receipt = receipt.unwrap_or_default();
        if let Verdict::Done(lines) = self.book(&opening.pay)? {
            let paid = opening.pay.iter().zip(lines);
            let paid = paid.map(|(pay, line)| (pay.currency, pay.amount, line));
            receipt.paid.extend(paid);
        }
        let club = match &opening.club {
            Some(joining) => match self.join_club(joining)? {
                Joined::Done {
                    membership, is_new, ..
                } => Some((membership, is_new)),
                Joined::TooPoor => None,
            },
            None => None,
        };
        Ok(Some((receipt, club)))
    }
}
