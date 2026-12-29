//! Rankings, from the database.

use std::sync::Arc;

use super::Person;
use super::records::{Collector, StandingRecords, Worthy};
use crate::store::{MySqlStore, StoreError};

/// The same as the emulator asks. How rare a badge is goes by how many people have it.
const COLLECTORS: &str = "SELECT u.id, u.username, u.look, COUNT(DISTINCT ub.badge_code), \
         COUNT(DISTINCT CASE WHEN c.owners > 50 THEN ub.badge_code END), \
         COUNT(DISTINCT CASE WHEN c.owners BETWEEN 11 AND 50 THEN ub.badge_code END), \
         COUNT(DISTINCT CASE WHEN c.owners BETWEEN 7 AND 10 THEN ub.badge_code END), \
         COUNT(DISTINCT CASE WHEN c.owners BETWEEN 4 AND 6 THEN ub.badge_code END), \
         COUNT(DISTINCT CASE WHEN c.owners BETWEEN 2 AND 3 THEN ub.badge_code END), \
         COUNT(DISTINCT CASE WHEN c.owners = 1 THEN ub.badge_code END) \
     FROM users_badges ub \
     INNER JOIN users u ON u.id = ub.user_id \
     INNER JOIN (SELECT badge_code, COUNT(DISTINCT user_id) AS owners \
                 FROM users_badges GROUP BY badge_code) c ON c.badge_code = ub.badge_code \
     GROUP BY u.id, u.username, u.look";

type Collected = (i32, String, String, i32, i32, i32, i32, i32, i32, i32);

const fn person(user: i32, name: String, look: String) -> Person {
    Person { user, name, look }
}

impl StandingRecords for MySqlStore {
    fn owners_of_badges(&self) -> Result<Vec<(String, i32)>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT badge_code, COUNT(DISTINCT user_id) AS owners \
             FROM users_badges GROUP BY badge_code ORDER BY owners, badge_code",
            (),
        )?)
    }

    fn collectors(&self) -> Result<Vec<Collector>, StoreError> {
        let all: Vec<Collected> = self.conn()?.exec(COLLECTORS, ())?;
        let all = all.into_iter().map(
            |(user, name, look, badges, common, rare, epic, mythical, legendary, unique)| {
                Collector {
                    person: Arc::new(person(user, name, look)),
                    badges,
                    by_rarity: [common, rare, epic, mythical, legendary, unique],
                }
            },
        );
        Ok(all.collect())
    }

    fn achievers(&self) -> Result<Vec<Worthy>, StoreError> {
        let all: Vec<(i32, String, String, i32)> = self.conn()?.exec(
            "SELECT u.id, u.username, u.look, us.achievement_score \
             FROM users u INNER JOIN users_settings us ON us.user_id = u.id \
             WHERE us.achievement_score > 0",
            (),
        )?;
        let worthy = |(user, name, look, score)| Worthy {
            person: Arc::new(person(user, name, look)),
            score,
        };
        Ok(all.into_iter().map(worthy).collect())
    }

    fn person(&self, user: i32) -> Result<Option<Person>, StoreError> {
        let found: Option<(i32, String, String)> = self.conn()?.exec_first(
            "SELECT id, username, look FROM users WHERE id = ? LIMIT 1",
            (user,),
        )?;
        Ok(found.map(|(user, name, look)| person(user, name, look)))
    }
}
