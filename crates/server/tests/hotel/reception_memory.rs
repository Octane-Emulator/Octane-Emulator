//! The reception's questions, answered from memory.

use std::collections::HashMap;

use octane_server::reception::care::{Secret, Welcome};
use octane_server::reception::records::{
    Admission, Bar, Barred, Family, Holder, NewPassword, Newcomer, Objection, ReceptionRecords,
    Renaming, Reset, Story, Template, Trait,
};
use octane_server::sample;
use octane_server::store::StoreError;

use crate::memory::Memory;

/// What the reception knows.
#[derive(Debug, Default)]
pub(crate) struct Desk {
    /// Everybody with an account.
    pub(crate) holders: Vec<Holder>,
    /// Bans on users, and on addresses.
    pub(crate) bars: Vec<(Result<i32, String>, Bar)>,
    pub(crate) families: HashMap<String, (i32, Family)>,
    /// The one link everybody has, and until when.
    pub(crate) resets: HashMap<i32, (String, i64)>,
    pub(crate) newcomers: Vec<Newcomer>,
    pub(crate) templates: Vec<Template>,
    pub(crate) news: Vec<Story>,
    /// How often the news was read.
    pub(crate) reads: usize,
    /// What the hotel cannot do without its database.
    pub(crate) is_broken: bool,
}

impl Desk {
    /// Gives somebody an account with this password.
    pub(crate) fn enrol(&mut self, user: i32, password: &str) {
        let hash = bcrypt::hash_with_result(password, 4).unwrap().to_string();
        let holder = Holder {
            user,
            name: format!("user-{user}"),
            password: Secret(hash),
            rank: 1,
            version: 0,
            mail: format!("user-{user}@example.com"),
            renamed_at: 0,
        };
        self.holders.push(holder);
    }

    pub(crate) fn holder(&mut self, user: i32) -> &mut Holder {
        let mut holders = self.holders.iter_mut();
        holders.find(|holder| holder.user == user).unwrap()
    }
}

impl Desk {
    /// Ends all somebody was let in or remembered with.
    fn end(&mut self, user: i32) {
        self.holder(user).version += 1;
        for (_, family) in self.families.values_mut().filter(|(who, _)| *who == user) {
            family.is_over = true;
        }
    }
}

impl Memory {
    fn desk<T>(&self, ask: impl FnOnce(&mut Desk) -> T) -> Result<T, StoreError> {
        let desk = &mut self.tables()?.reception;
        if desk.is_broken {
            return Err(StoreError::Panicked);
        }
        Ok(ask(desk))
    }
}

impl ReceptionRecords for Memory {
    fn holder_named(&self, name: &str) -> Result<Option<Holder>, StoreError> {
        self.desk(|desk| {
            let mut holders = desk.holders.iter();
            holders
                .find(|holder| holder.name.eq_ignore_ascii_case(name))
                .cloned()
        })
    }

    fn holder(&self, user: i32) -> Result<Option<Holder>, StoreError> {
        self.desk(|desk| {
            let mut holders = desk.holders.iter();
            holders.find(|holder| holder.user == user).cloned()
        })
    }

    fn ticket_holder(&self, ticket: &str) -> Result<Option<i32>, StoreError> {
        Ok(self.tables()?.tickets.get(ticket).map(|account| account.id))
    }

    fn bar(&self, who: Barred<'_>, _: i64) -> Result<Option<Bar>, StoreError> {
        let who = match who {
            Barred::User(user) => Ok(user),
            Barred::Address(address) => Err(address.to_owned()),
        };
        self.desk(|desk| {
            let mut bars = desk.bars.iter();
            bars.find(|(whom, _)| *whom == who)
                .map(|(_, bar)| bar.clone())
        })
    }

    fn admit(&self, admission: &Admission) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let user = admission.user;
        tables.tickets.retain(|_, account| account.id != user);
        tables
            .tickets
            .insert(admission.ticket.0.clone(), sample::account(user));
        Ok(())
    }

    fn leave(&self, user: i32) -> Result<(), StoreError> {
        self.tables()?
            .tickets
            .retain(|_, account| account.id != user);
        Ok(())
    }

    fn call_in(&self, user: i32) -> Result<(), StoreError> {
        self.desk(|desk| desk.holder(user).version += 1)
    }

    fn begin_family(
        &self,
        family: &str,
        user: i32,
        _: &str,
        (_, until): (i64, i64),
    ) -> Result<(), StoreError> {
        let first = Family {
            version: 1,
            is_over: false,
            until,
        };
        self.desk(|desk| {
            desk.families.insert(family.to_owned(), (user, first));
        })
    }

    fn family(&self, family: &str, user: i32) -> Result<Option<Family>, StoreError> {
        self.desk(|desk| {
            let (whose, family) = desk.families.get(family)?;
            (*whose == user).then_some(*family)
        })
    }

    fn extend_family(
        &self,
        family: &str,
        version: i32,
        _: &str,
        until: i64,
    ) -> Result<bool, StoreError> {
        self.desk(|desk| {
            let (_, family) = desk.families.get_mut(family).unwrap();
            let is_next = family.version == version && !family.is_over;
            if is_next {
                family.version += 1;
                family.until = until;
            }
            is_next
        })
    }

    fn end_family(&self, family: &str) -> Result<(), StoreError> {
        self.desk(|desk| {
            if let Some((_, family)) = desk.families.get_mut(family) {
                family.is_over = true;
            }
        })
    }

    fn is_taken(&self, what: Trait, value: &str) -> Result<bool, StoreError> {
        self.desk(|desk| {
            desk.holders.iter().any(|holder| match what {
                Trait::Name => holder.name == value,
                Trait::Mail => holder.mail == value,
            })
        })
    }

    fn is_of_another(&self, what: Trait, value: &str, user: i32) -> Result<bool, StoreError> {
        self.desk(|desk| {
            let mut others = desk.holders.iter().filter(|holder| holder.user != user);
            others.any(|holder| match what {
                Trait::Name => holder.name.eq_ignore_ascii_case(value),
                Trait::Mail => holder.mail.eq_ignore_ascii_case(value),
            })
        })
    }

    fn is_forbidden(&self, name: &str) -> Result<bool, StoreError> {
        Ok(name == "admin")
    }

    fn holder_at(&self, mail: &str) -> Result<Option<Holder>, StoreError> {
        self.desk(|desk| {
            let mut holders = desk.holders.iter();
            holders.find(|holder| holder.mail == mail).cloned()
        })
    }

    fn last_reset(&self, user: i32) -> Result<Option<i64>, StoreError> {
        self.desk(|desk| desk.resets.get(&user).map(|(_, until)| *until))
    }

    fn keep_reset(&self, user: i32, token: &str, until: i64, _: &str) -> Result<(), StoreError> {
        self.desk(|desk| {
            desk.resets.insert(user, (token.to_owned(), until));
        })
    }

    fn reset(&self, token: &str) -> Result<Option<Reset>, StoreError> {
        self.desk(|desk| {
            let mut resets = desk.resets.iter();
            let (&user, &(_, until)) = resets.find(|(_, (held, _))| held == token)?;
            Some(Reset { user, until })
        })
    }

    fn renew_password(&self, new: &NewPassword) -> Result<bool, StoreError> {
        self.leave(new.user)?;
        self.desk(|desk| {
            if new.reset.is_some() && desk.resets.remove(&new.user).is_none() {
                return false;
            }
            desk.holder(new.user).password = new.password.clone();
            desk.end(new.user);
            true
        })
    }

    fn set_mail(&self, user: i32, mail: &str) -> Result<(), StoreError> {
        self.desk(|desk| mail.clone_into(&mut desk.holder(user).mail))
    }

    fn rename(
        &self,
        user: i32,
        name: &str,
        now: i64,
        pause: i64,
        _: i32,
    ) -> Result<Renaming, StoreError> {
        self.leave(user)?;
        self.desk(|desk| {
            let holder = desk.holder(user);
            if holder.renamed_at > 0 && holder.renamed_at + pause > now {
                return Renaming::TooSoon;
            }
            name.clone_into(&mut holder.name);
            holder.renamed_at = now;
            desk.end(user);
            Renaming::Done
        })
    }

    fn objection(
        &self,
        newcomer: &Newcomer,
        most: i64,
        is_full: bool,
    ) -> Result<Option<Objection>, StoreError> {
        if self.is_forbidden(&newcomer.name)? {
            return Ok(Some(Objection::Forbidden));
        }
        let joined = self.desk(|desk| desk.newcomers.len())?;
        if is_full || most > 0 && i64::try_from(joined).unwrap() >= most {
            return Ok(Some(Objection::TooMany));
        }
        let name = self.is_taken(Trait::Name, &newcomer.name)?;
        let mail = self.is_taken(Trait::Mail, &newcomer.mail)?;
        Ok((name || mail).then_some(Objection::Taken { name, mail }))
    }

    fn join(&self, newcomer: &Newcomer, _: &Welcome) -> Result<i32, StoreError> {
        const USER: i32 = 70;
        self.desk(|desk| {
            desk.newcomers.push(newcomer.clone());
            let holder = Holder {
                user: USER,
                name: newcomer.name.clone(),
                password: newcomer.password.clone(),
                rank: 1,
                version: 0,
                mail: newcomer.mail.clone(),
                renamed_at: 0,
            };
            desk.holders.push(holder);
            USER
        })
    }

    fn templates(&self) -> Result<Vec<Template>, StoreError> {
        self.desk(|desk| desk.templates.clone())
    }

    fn news(&self, _: i64) -> Result<Vec<Story>, StoreError> {
        self.desk(|desk| {
            desk.reads += 1;
            desk.news.clone()
        })
    }
}
