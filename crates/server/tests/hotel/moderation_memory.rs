//! The questions of those who look after the hotel, answered from memory.

use polaris_server::moderation::records::{
    Caution, Deed, Log, ModerationRecords, NewBan, Sanction, Tally,
};
use polaris_server::moderation::{
    Condition, Dossier, Drawer, Line, Manual, Outcome, Portrait, Record, Subject, Ticket, Visit,
};
use polaris_server::store::StoreError;

use crate::memory::Memory;

/// The highest user there is.
const LAST: i32 = 99;

impl Memory {
    fn note(&self, what: String) -> Result<(), StoreError> {
        self.tables()?.watch_book.push(what);
        Ok(())
    }
}

impl ModerationRecords for Memory {
    fn manual(&self) -> Result<Manual, StoreError> {
        Ok(self.tables()?.manual.clone())
    }

    fn open_tickets(&self) -> Result<Vec<Ticket>, StoreError> {
        let tables = self.tables()?;
        let open = tables.calls.iter();
        Ok(open
            .filter(|call| call.condition != Condition::Closed)
            .cloned()
            .collect())
    }

    fn file_ticket(&self, ticket: &Ticket) -> Result<i32, StoreError> {
        let mut tables = self.tables()?;
        let id = i32::try_from(tables.calls.len()).unwrap() + 1;
        tables.calls.push(Ticket {
            id,
            ..ticket.clone()
        });
        Ok(id)
    }

    fn set_ticket(&self, ticket: &Ticket) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let known = tables.calls.iter_mut().find(|known| known.id == ticket.id);
        *known.unwrap() = ticket.clone();
        Ok(())
    }

    fn subject(&self, user: i32) -> Result<Option<Subject>, StoreError> {
        let rank = self.tables()?.ranks_of.get(&user).copied();
        Ok((1..=LAST).contains(&user).then(|| Subject {
            user,
            name: format!("user-{user}"),
            rank: rank.unwrap_or(1),
            address: "127.0.0.1".to_owned(),
            machine: String::new(),
        }))
    }

    fn subject_called(&self, name: &str) -> Result<Option<Subject>, StoreError> {
        let user = name
            .strip_prefix("user-")
            .and_then(|user| user.parse().ok());
        user.map_or(Ok(None), |user| self.subject(user))
    }

    fn portrait(&self, name: &str, _: i64) -> Result<Option<Portrait>, StoreError> {
        let whom = self.subject_called(name)?;
        Ok(whom.map(|whom| Portrait {
            user: whom.user,
            name: whom.name,
            rank: whom.rank,
            motto: "<hi>".to_owned(),
            money: vec![(5, 10)],
            names: vec![(0, "before".to_owned())],
            ..Portrait::default()
        }))
    }

    fn lift_bans(
        &self,
        name: &str,
        (staff, rank): (i32, i32),
        remark: &str,
        _: i64,
    ) -> Result<bool, StoreError> {
        self.note(format!("{name} {remark} by {staff} of {rank}"))?;
        Ok(name == "user-3")
    }

    fn dossier(&self, user: i32, now: i64) -> Result<Option<Dossier>, StoreError> {
        let whom = self.subject(user)?;
        Ok(whom.map(|whom| Dossier {
            user,
            name: whom.name,
            joined: now - 600,
            last_here: now - 120,
            mail: "somebody@example.com".to_owned(),
            rank: whom.rank,
            ..Dossier::default()
        }))
    }

    fn records_on(&self, _: i32, _: Drawer) -> Result<(i32, Vec<Record>), StoreError> {
        Ok((2, vec![Record::default()]))
    }

    fn room_log(&self, _: i32) -> Result<Vec<Line>, StoreError> {
        Ok(self.tables()?.said.clone())
    }

    fn log_around(&self, log: Log, _: i64) -> Result<Vec<Line>, StoreError> {
        self.note(format!("looks into {log:?}"))?;
        Ok(self.tables()?.said.clone())
    }

    fn visits_of(&self, _: i32) -> Result<Vec<Visit>, StoreError> {
        Ok(vec![Visit::default()])
    }

    fn said_on_visits(&self, _: i32) -> Result<Vec<Visit>, StoreError> {
        Ok(vec![Visit {
            lines: self.tables()?.said.clone(),
            ..Visit::default()
        }])
    }

    fn sanctions_on(&self, user: i32) -> Result<Vec<Sanction>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.sanctions.iter().filter(|(whom, _)| *whom == user);
        Ok(theirs.map(|(_, sanction)| sanction.clone()).collect())
    }

    fn sanction(&self, user: i32, sanction: &Sanction) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let id = i32::try_from(tables.sanctions.len()).unwrap() + 1;
        let sanction = Sanction {
            id,
            ..sanction.clone()
        };
        tables.sanctions.push((user, sanction));
        Ok(())
    }

    fn set_sanction(&self, sanction: &Sanction) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let mut all = tables.sanctions.iter_mut();
        all.find(|(_, known)| known.id == sanction.id).unwrap().1 = sanction.clone();
        Ok(())
    }

    fn count_up(&self, user: i32, what: Tally) -> Result<(), StoreError> {
        self.note(format!("{user}: one more of {what:?}"))
    }

    fn caution(&self, caution: &Caution, _: i64) -> Result<(), StoreError> {
        self.note(format!(
            "{} by {}: {} for {} hours, {}",
            caution.user,
            caution.staff,
            caution.penalty.name(),
            caution.hours,
            caution.reason
        ))
    }

    fn mute_absent(&self, user: i32, seconds: i32, _: i64) -> Result<(), StoreError> {
        self.note(format!("{user} muted for {seconds}"))
    }

    fn lock_trading(&self, user: i32, reason: &str, until: i64) -> Result<(), StoreError> {
        let level = self.sanctions_on(user)?.last().map_or(0, |last| last.level);
        self.sanction(
            user,
            &Sanction {
                level,
                reason: reason.to_owned(),
                trade_locked_until: until,
                ..Sanction::default()
            },
        )
    }

    fn banish(&self, ban: &NewBan) -> Result<(), StoreError> {
        self.note(format!(
            "{} banned by {} by {} for {}, {}",
            ban.whom.user,
            ban.reach.name(),
            ban.staff,
            ban.until - ban.at,
            ban.reason
        ))
    }

    fn move_window(&self, user: i32, place: [i32; 4]) -> Result<(), StoreError> {
        self.note(format!("{user} has a window at {place:?}"))
    }

    fn calls_of(&self, user: i32) -> Result<Vec<Outcome>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.calls.iter().filter(|call| call.sender.0 == user);
        Ok(theirs
            .map(|call| Outcome {
                id: call.id,
                made: call.made,
                text: call.text.clone(),
                topic: call.topic,
                reported: call.reported.1.clone(),
                closed: (call.condition == Condition::Closed).then_some(call.closed),
                appeal: call.appeal.number(),
                is_acted_on: call.is_acted_on,
                ..Outcome::default()
            })
            .collect())
    }

    fn appeal(&self, user: i32, number: i32, _: i64) -> Result<Option<Ticket>, StoreError> {
        let calls = self.calls_of(user)?;
        let mut may = calls
            .iter()
            .filter(|call| call.id == number && call.may_be_appealed());
        if may.next().is_none() {
            return Ok(None);
        }
        let mut tables = self.tables()?;
        let mut calls = tables.calls.iter_mut();
        Ok(calls.find(|call| call.id == number).map(|call| {
            call.reopen();
            call.clone()
        }))
    }

    fn enter(&self, deed: &Deed) -> Result<(), StoreError> {
        self.note(format!("{} {}: {}", deed.staff.1, deed.action, deed.detail))
    }
}
