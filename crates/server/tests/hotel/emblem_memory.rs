//! Badges that people draw and who has the most, kept without a database.

use std::collections::BTreeSet;
use std::sync::Arc;

use octane_server::emblem::records::{Drawn, EmblemRecords};
use octane_server::emblem::{Emblem, Terms};
use octane_server::purse::{Booking, Verdict};
use octane_server::standing::records::{Collector, StandingRecords, Worthy};
use octane_server::standing::{Person, RARITIES, rarity};
use octane_server::store::{Store as _, StoreError};

use crate::memory::{Memory, Tables};

impl EmblemRecords for Memory {
    fn emblem_terms(&self) -> Result<Option<Terms>, StoreError> {
        Ok(self.tables()?.emblem_terms.clone())
    }

    fn emblem_texts(&self) -> Result<Vec<(String, String, String)>, StoreError> {
        let tables = self.tables()?;
        let all = tables.emblems.iter().cloned();
        Ok(all.map(|one| (one.code, one.name, one.text)).collect())
    }

    fn emblems(&self, user: i32) -> Result<Vec<Emblem>, StoreError> {
        let mut own = self.tables()?.emblems.clone();
        own.retain(|emblem| emblem.user == user);
        Ok(own)
    }

    fn emblem(&self, code: &str) -> Result<Option<Emblem>, StoreError> {
        let found = {
            let tables = self.tables()?;
            let mut all = tables.emblems.iter();
            all.find(|emblem| emblem.code == code).cloned()
        };
        // A database takes a moment as well, in which somebody else can come in between.
        std::thread::sleep(std::time::Duration::from_millis(20));
        Ok(found)
    }

    fn draw_emblem(&self, emblem: &Emblem, price: Option<&Booking>) -> Result<Drawn, StoreError> {
        let paid = match price {
            None => None,
            Some(price) => match self.book(std::slice::from_ref(price))? {
                Verdict::Done(lines) => lines.into_iter().next(),
                Verdict::Refused(_) => return Ok(Drawn::TooPoor),
            },
        };
        let mut tables = self.tables()?;
        let id = i32::try_from(tables.emblems.len()).unwrap() + 1;
        tables.emblems.push(Emblem {
            id,
            ..emblem.clone()
        });
        tables.badges.push((emblem.user, emblem.code.clone()));
        Ok(Drawn::Done(paid))
    }

    fn redraw_emblem(&self, emblem: &Emblem, before: &str) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        for one in &mut tables.emblems {
            if one.id == emblem.id {
                *one = emblem.clone();
            }
        }
        for (user, code) in &mut tables.badges {
            if *user == emblem.user && code == before {
                code.clone_from(&emblem.code);
            }
        }
        Ok(())
    }

    fn drop_emblem(&self, emblem: &Emblem) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.emblems.retain(|one| one.id != emblem.id);
        let badge = (emblem.user, emblem.code.clone());
        tables.badges.retain(|one| *one != badge);
        Ok(())
    }
}

fn owners(tables: &Tables) -> Vec<(String, i32)> {
    let codes: BTreeSet<&String> = tables.badges.iter().map(|(_, code)| code).collect();
    let owners = |code: &String| {
        let owners = tables.badges.iter().filter(|(_, other)| other == code);
        (code.clone(), owners.count().try_into().unwrap())
    };
    let mut all: Vec<(String, i32)> = codes.into_iter().map(owners).collect();
    all.sort_by_key(|(_, owners)| *owners);
    all
}

/// Somebody, who may be in and have used their ticket.
fn person(user: i32) -> Person {
    Person {
        user,
        name: format!("user-{user}"),
        look: String::new(),
    }
}

impl StandingRecords for Memory {
    fn owners_of_badges(&self) -> Result<Vec<(String, i32)>, StoreError> {
        Ok(owners(&*self.tables()?))
    }

    fn collectors(&self) -> Result<Vec<Collector>, StoreError> {
        let tables = self.tables()?;
        let owners = owners(&tables);
        let users: BTreeSet<i32> = tables.badges.iter().map(|(user, _)| *user).collect();
        let collector = |user: i32| {
            let own = owners
                .iter()
                .filter(|(code, _)| tables.badges.contains(&(user, code.clone())));
            let count = |name: &str| {
                let own = own.clone().filter(|(_, owners)| rarity(*owners) == name);
                own.count().try_into().unwrap()
            };
            Collector {
                person: Arc::new(person(user)),
                badges: own.clone().count().try_into().unwrap(),
                by_rarity: RARITIES.map(count),
            }
        };
        Ok(users.into_iter().map(collector).collect())
    }

    fn achievers(&self) -> Result<Vec<Worthy>, StoreError> {
        let tables = self.tables()?;
        let worthy = tables.tickets.values().filter_map(|account| {
            (account.achievement_score > 0).then_some(Worthy {
                person: Arc::new(person(account.id)),
                score: account.achievement_score,
            })
        });
        Ok(worthy.collect())
    }

    fn person(&self, user: i32) -> Result<Option<Person>, StoreError> {
        Ok(Some(person(user)))
    }
}
